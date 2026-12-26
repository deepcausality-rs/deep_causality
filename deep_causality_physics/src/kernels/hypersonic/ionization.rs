/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Ionization kernels: the Saha equilibrium ionization fraction, the Tier-A
//! Park-2T ionization surrogate (the LER relaxation target), and the
//! electron-density reconstruction.

use crate::constants::{
    BOLTZMANN_CONSTANT, ELECTRON_MASS, ELEMENTARY_CHARGE, NO_GROUND_TERM_WEIGHT,
    NO_ION_GROUND_TERM_WEIGHT, NO_IONIZATION_ENERGY_EV, PLANCK_CONSTANT,
};
use crate::{ElectronDensity, IonizationFraction, PhysicsError, Temperature};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// Saha-equilibrium ionization fraction `α = n_e / n_tot` for a singly-ionized
/// gas, from
///
/// $$ \frac{n_e n_i}{n_n} = g\,\Big(\frac{2\pi m_e k_B T}{h^2}\Big)^{3/2}
///    \exp\!\Big(-\frac{E_{ion}}{k_B T}\Big) \equiv K(T) $$
///
/// With `n_e = n_i = α n_tot` and `n_n = (1-α) n_tot`, this gives
/// `α²/(1-α) = K/n_tot`, solved as `α = 2s/(s + √(s² + 4))`, `s = √(K/n_tot)`.
/// Saha is the *full* ionization equilibrium — pathway-independent — so it
/// already accounts for electron-impact-produced electrons, not only the
/// associative channel.
///
/// # Arguments
/// * `temperature` — temperature `T` (K).
/// * `total_number_density` — total heavy-particle number density `n_tot` (m⁻³).
/// * `ionization_energy_ev` — ionization energy `E_ion` (eV).
/// * `partition_ratio` — statistical-weight factor `g = 2 g_i / g_n`.
///
/// # Errors
/// * [`PhysicsError::Singularity`] unless the temperature is positive and the number density is
///   finite and positive.
/// * [`PhysicsError::PhysicalInvariantBroken`] unless the ionization energy and the partition
///   ratio are finite and positive.
///
/// # References
/// * Saha, M. N., "Ionization in the Solar Chromosphere," Philosophical Magazine 40(238),
///   472–488 (1920).
/// * Vincenti & Kruger, "Introduction to Physical Gas Dynamics," Wiley (1965), Ch. V (ionization
///   equilibrium).
/// * Gupta, Yos, Thompson & Lee, NASA RP-1232 (1990), eq. 5b
///   (`papers/gupta_1990_nasa_rp1232.pdf`): the translational partition function
///   `(2π·m·k_B·T/h²)^(3/2)`.
pub fn saha_ionization_fraction_kernel<R>(
    temperature: Temperature<R>,
    total_number_density: R,
    ionization_energy_ev: R,
    partition_ratio: R,
) -> Result<IonizationFraction<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let t = temperature.value();
    if t <= R::zero() {
        return Err(PhysicsError::Singularity(
            "Temperature must be positive for the Saha equation".into(),
        ));
    }
    if !total_number_density.is_finite() || total_number_density <= R::zero() {
        return Err(PhysicsError::Singularity(
            "Total number density must be positive and finite".into(),
        ));
    }
    if !ionization_energy_ev.is_finite()
        || ionization_energy_ev <= R::zero()
        || !partition_ratio.is_finite()
        || partition_ratio <= R::zero()
    {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Ionization energy and partition ratio must be positive and finite".into(),
        ));
    }

    let me_ = R::from_f64(ELECTRON_MASS).ok_or_else(|| {
        PhysicsError::NumericalInstability("R::from_f64(ELECTRON_MASS) failed".into())
    })?;
    let kb = R::from_f64(BOLTZMANN_CONSTANT).ok_or_else(|| {
        PhysicsError::NumericalInstability("R::from_f64(BOLTZMANN_CONSTANT) failed".into())
    })?;
    let h = R::from_f64(PLANCK_CONSTANT).ok_or_else(|| {
        PhysicsError::NumericalInstability("R::from_f64(PLANCK_CONSTANT) failed".into())
    })?;
    let e_charge = R::from_f64(ELEMENTARY_CHARGE).ok_or_else(|| {
        PhysicsError::NumericalInstability("R::from_f64(ELEMENTARY_CHARGE) failed".into())
    })?;
    let two = R::from_f64(2.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(2.0) failed".into()))?;
    let four = R::from_f64(4.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(4.0) failed".into()))?;
    let three_halves = R::from_f64(1.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(1.5) failed".into()))?;

    let two_pi = two * R::pi();
    let e_ion_j = ionization_energy_ev * e_charge;
    // `h²` and `m_e·k_B` lie below the smallest f32, so each factor is divided by `h` first.
    let thermal_db = (two_pi * (me_ / h) * (kb / h) * t).powf(three_halves);
    // s = √x with x = K/n_tot. The square root is taken inside the exponential, so `s` stays in the
    // range of f32 where `x` does not.
    let s = (partition_ratio * thermal_db / total_number_density).sqrt()
        * (-(e_ion_j / (two * kb * t))).exp();
    // The positive root of α² + s²α − s² = 0, in the form without cancellation.
    IonizationFraction::new(two * s / (s + (s * s + four).sqrt()))
}

/// Tier-A Park-2T ionization surrogate: the **relaxation target** `α_eq(T, n)`
/// that the LER `IonizationStage` relaxes toward. It is the Saha equilibrium for
/// the dominant NO ionization channel (`E_ion ≈ 9.26 eV`); being the full
/// equilibrium it carries electron-impact electrons as well as NO⁺. The gap
/// between the carried `α` and this target is the nonequilibrium lag.
///
/// # Arguments
/// * `temperature` — temperature `T` (K).
/// * `total_number_density` — total heavy-particle number density `n_tot` (m⁻³).
///
/// # Statistical weight
/// `g = 2·g_i/g_n = 0.5`, from the ground terms NO⁺ X¹Σ⁺ ([`NO_ION_GROUND_TERM_WEIGHT`] = 1) and
/// NO X²Π ([`NO_GROUND_TERM_WEIGHT`] = 4). The rotational and vibrational partition functions of
/// NO⁺ and NO are taken as equal. As rigid rotors and harmonic oscillators their ratio is 0.75 at
/// 3000 K and 0.70 at 12000 K, so the equilibrium constant is high by a factor of 1.3 to 1.4. The
/// constant fitted in RP-1232 (Table III, reaction 15) is lower than the one here by a factor of
/// 1.4 to 1.9 over the same range. At weak ionization `α` carries the square root of these factors.
///
/// # Errors
/// As [`saha_ionization_fraction_kernel`].
///
/// # References
/// * The Saha equation: see [`saha_ionization_fraction_kernel`].
/// * Huber & Herzberg, "Molecular Spectra and Molecular Structure IV. Constants of Diatomic
///   Molecules," Van Nostrand Reinhold (1979), tabulated in the NIST Chemistry WebBook: the ground
///   terms and the rotational and vibrational constants of NO and NO⁺.
/// * Gupta, Yos, Thompson & Lee, NASA RP-1232 (1990), Table III, reaction 15
///   (`papers/gupta_1990_nasa_rp1232.pdf`): the equilibrium constant of NO + M ⇌ NO⁺ + e⁻ + M.
/// * Park, J. Thermophys. Heat Transfer 7(3):385 (1993) and Aiken, Carter & Boyd, "Review of
///   nonequilibrium plasma kinetics in hypersonic flows," Plasma Sources Sci. Technol. 34,
///   123001 (2025): the ionization channels of high-temperature air.
pub fn park2t_ionization_surrogate_kernel<R>(
    temperature: Temperature<R>,
    total_number_density: R,
) -> Result<IonizationFraction<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let e_ion = R::from_f64(NO_IONIZATION_ENERGY_EV).ok_or_else(|| {
        PhysicsError::NumericalInstability("R::from_f64(NO_IONIZATION_ENERGY_EV) failed".into())
    })?;
    // g = 2·g_i/g_n; the factor 2 is the spin weight of the free electron.
    let g =
        R::from_f64(2.0 * NO_ION_GROUND_TERM_WEIGHT / NO_GROUND_TERM_WEIGHT).ok_or_else(|| {
            PhysicsError::NumericalInstability("R::from_f64(2·g_i/g_n) failed".into())
        })?;
    saha_ionization_fraction_kernel(temperature, total_number_density, e_ion, g)
}

/// Electron density `n_e = α · n_tot` from an ionization fraction.
///
/// # Arguments
/// * `alpha` — ionization fraction `α`.
/// * `total_number_density` — total heavy-particle number density `n_tot` (m⁻³).
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] if the number density is negative or not finite.
///
/// # References
/// * Vincenti & Kruger, "Introduction to Physical Gas Dynamics," Wiley (1965), Ch. V (degree of
///   ionization).
pub fn electron_density_kernel<R>(
    alpha: IonizationFraction<R>,
    total_number_density: R,
) -> Result<ElectronDensity<R>, PhysicsError>
where
    R: RealField,
{
    if !total_number_density.is_finite() || total_number_density < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Total number density cannot be negative or non-finite".into(),
        ));
    }
    ElectronDensity::new(alpha.value() * total_number_density)
}
