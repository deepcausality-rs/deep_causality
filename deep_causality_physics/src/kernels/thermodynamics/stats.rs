/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::BOLTZMANN_CONSTANT;
#[cfg(feature = "topology")]
use crate::kernels::em::fields::require_codifferential;
use crate::kernels::fluids::dimensionless::{ensure_finite, ensure_nonzero};
use crate::{AmountOfSubstance, Energy, PhysicsError, Pressure, Probability, Temperature, Volume};
use alloc::format;
#[cfg(feature = "topology")]
use core::fmt::Debug;
use core::iter::Sum;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::CausalTensor;
#[cfg(feature = "topology")]
use deep_causality_topology::SimplicialManifold;

/// Rate of change of a temperature field under the heat equation
/// $\frac{\partial u}{\partial t} = -\alpha \Delta u$.
///
/// $\Delta = \delta d$ is the Hodge Laplacian on 0-forms, which is positive semidefinite:
/// $\Delta = -\nabla^2$ on flat space.
///
/// # Arguments
/// * `temp_manifold` - Manifold containing the temperature 0-form field $u$ (on vertices).
/// * `diffusivity` - Thermal diffusivity $\alpha$.
///
/// # Returns
/// * `Ok(CausalTensor<R>)` - Rate of change $\frac{du}{dt}$, one entry per vertex.
///
/// # Errors
/// * [`PhysicsError::PhysicalInvariantBroken`] if the diffusivity is negative or not finite, or
///   the rate of change is not finite.
/// * [`PhysicsError::CalculationError`] if a complex with edges carries no metric or no boundary
///   operator.
///
/// # References
/// * Carslaw, H. S., & Jaeger, J. C., "Conduction of Heat in Solids," 2nd ed., Oxford University
///   Press (1959).
#[cfg(feature = "topology")]
pub fn heat_diffusion_kernel<R>(
    temp_manifold: &SimplicialManifold<R, R>,
    diffusivity: R,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq + Debug,
{
    if !diffusivity.is_finite() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Diffusivity must be finite".into(),
        ));
    }
    if diffusivity < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Negative diffusivity violates second law of thermodynamics".into(),
        ));
    }

    if temp_manifold.complex().skeletons().len() > 1 {
        require_codifferential(temp_manifold, 1, "Heat diffusion")?;
    }
    let laplacian = temp_manifold.laplacian(0);

    let diff_tensor = laplacian * (-diffusivity);

    if !diff_tensor.as_slice().iter().all(|rate| rate.is_finite()) {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "heat_diffusion_kernel: result is not finite".into(),
        ));
    }
    Ok(diff_tensor)
}

/// Calculates the Ideal Gas Constant $R$ from state variables: $R = \frac{PV}{nT}$.
///
/// # Arguments
/// * `pressure` - Pressure $P$.
/// * `volume` - Volume $V$.
/// * `moles` - Amount of substance $n$.
/// * `temp` - Temperature $T$.
///
/// # Returns
/// * `Ok(R)` - Calculated gas constant $R$ (J/(mol·K)).
///
/// # Errors
/// * [`PhysicsError::Singularity`] if the amount or the temperature is zero.
/// * [`PhysicsError::PhysicalInvariantBroken`] if $nT$ is zero or not finite, or the result is not
///   finite.
///
/// # References
/// * Moran, M. J., & Shapiro, H. N., "Fundamentals of Engineering Thermodynamics," 4th ed., Wiley
///   (2000).
pub fn ideal_gas_law_kernel<R>(
    pressure: Pressure<R>,
    volume: Volume<R>,
    moles: AmountOfSubstance<R>,
    temp: Temperature<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel,
{
    let p = pressure.value();
    let v = volume.value();
    let n = moles.value();
    let t = temp.value();

    if n == R::zero() || t == R::zero() {
        return Err(PhysicsError::Singularity(
            "Zero moles or zero temp in ideal gas calculation".into(),
        ));
    }

    let n_t = ensure_nonzero(n * t, "ideal_gas_law_kernel: n · T")?;
    ensure_finite((p * v) / n_t, "ideal_gas_law_kernel")
}

/// Calculates Carnot Efficiency: $\eta = 1 - \frac{T_C}{T_H}$.
///
/// # Arguments
/// * `temp_hot` - Hot reservoir temperature $T_H$.
/// * `temp_cold` - Cold reservoir temperature $T_C$.
///
/// # Returns
/// * `Ok(R)` - Efficiency $\eta$.
///
/// # Errors
/// * [`PhysicsError::ZeroKelvinViolation`] if $T_H \le 0$ or $T_C < 0$.
/// * [`PhysicsError::PhysicalInvariantBroken`] if $T_C \ge T_H$ or a temperature is not finite.
///
/// # References
/// * Fermi, E., "Thermodynamics," Dover (1956).
pub fn carnot_efficiency_kernel<R>(
    temp_hot: Temperature<R>,
    temp_cold: Temperature<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel,
{
    let th = ensure_finite(temp_hot.value(), "carnot_efficiency_kernel: T_H")?;
    let tc = ensure_finite(temp_cold.value(), "carnot_efficiency_kernel: T_C")?;

    if th <= R::zero() || tc < R::zero() {
        return Err(PhysicsError::ZeroKelvinViolation());
    }

    if tc >= th {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Cold reservoir >= Hot reservoir".into(),
        ));
    }

    let eff = R::one() - (tc / th);
    Ok(eff)
}

/// $\beta = 1/k_BT$, or an error if the temperature is zero or not finite, or $\beta$ overflows.
fn inverse_temperature<R>(temp: Temperature<R>, ctx: &str) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let t = ensure_finite(temp.value(), ctx)?;
    if t == R::zero() {
        return Err(PhysicsError::ZeroKelvinViolation());
    }
    let k = R::from_f64(BOLTZMANN_CONSTANT).ok_or_else(|| {
        PhysicsError::NumericalInstability("R::from_f64(BOLTZMANN_CONSTANT) failed".into())
    })?;
    let beta = R::one() / (k * t);
    if !beta.is_finite() {
        return Err(PhysicsError::NumericalInstability(format!(
            "{ctx}: 1/(k_B·T) is not finite"
        )));
    }
    Ok(beta)
}

/// Calculates the unnormalized Boltzmann factor: $e^{-E/k_BT}$.
///
/// The energy is measured from the ground state, so $E \ge 0$ and the factor lies in $[0, 1]$.
///
/// # Arguments
/// * `energy` - Energy state $E$.
/// * `temp` - Temperature $T$.
///
/// # Returns
/// * `Ok(Probability<R>)` - Boltzmann factor.
///
/// # Errors
/// * [`PhysicsError::ZeroKelvinViolation`] if the temperature is zero.
/// * [`PhysicsError::PhysicalInvariantBroken`] if the energy or the temperature is not finite.
/// * [`PhysicsError::NumericalInstability`] if $1/k_BT$ overflows.
/// * The error of [`Probability::new`] if a negative energy gives a factor above one.
///
/// # References
/// * Landau, L. D., & Lifshitz, E. M., "Statistical Physics, Part 1," 3rd ed., Pergamon (1980),
///   Sec. 28.
pub fn boltzmann_factor_kernel<R>(
    energy: Energy<R>,
    temp: Temperature<R>,
) -> Result<Probability<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive,
{
    let beta = inverse_temperature(temp, "boltzmann_factor_kernel: temperature")?;
    let e = ensure_finite(energy.value(), "boltzmann_factor_kernel: energy")?;
    let factor = (-beta * e).exp();

    Probability::<R>::new(factor)
}

/// Shannon entropy in bits, without renormalizing the probabilities.
/// Rejects empty input, negative probabilities and non-finite entries.
///
/// # References
/// * Shannon, C. E., "A Mathematical Theory of Communication," Bell Syst. Tech. J. 27 (1948).
pub fn shannon_entropy_bits_kernel<R>(probs: &CausalTensor<R>) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive + MaybeParallel + Sum,
{
    let config = deep_causality_stats::EntropyConfig {
        base: deep_causality_stats::LogBase::Bits,
        zero_policy: deep_causality_stats::ZeroPolicy::SkipZero,
        normalisation: deep_causality_stats::Normalisation::None,
    };
    deep_causality_stats::entropy(probs.as_slice(), &config).map_err(PhysicsError::from)
}

/// Calculates Heat Capacity: $C = \frac{dE}{dT}$.
///
/// # Arguments
/// * `diff_energy` - Change in energy $dE$.
/// * `diff_temp` - Change in temperature $dT$. [`Temperature`] holds no negative value, so a cooling
///   step is entered as its magnitude together with the magnitude of the released energy.
///
/// # Returns
/// * `Ok(R)` - Heat capacity (J/K).
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] if the temperature change is zero, or if it or the
/// result is not finite.
///
/// # References
/// * Landau, L. D., & Lifshitz, E. M., "Statistical Physics, Part 1," 3rd ed., Pergamon (1980).
pub fn heat_capacity_kernel<R>(
    diff_energy: Energy<R>,
    diff_temp: Temperature<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel,
{
    if diff_temp.value() == R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Zero temperature difference in heat capacity".into(),
        ));
    }

    let de = diff_energy.value();
    let dt = ensure_nonzero(diff_temp.value(), "heat_capacity_kernel: dT")?;

    ensure_finite(de / dt, "heat_capacity_kernel")
}

/// Calculates Partition Function: $Z = \sum e^{-E_i / k_B T}$.
///
/// # Arguments
/// * `energies` - List of energy states (Tensor).
/// * `temp` - Temperature $T$.
///
/// # Returns
/// * `Ok(R)` - Partition function $Z > 0$.
///
/// # Errors
/// * [`PhysicsError::ZeroKelvinViolation`] if the temperature is zero.
/// * [`PhysicsError::PhysicalInvariantBroken`] if an energy or the temperature is not finite.
/// * [`PhysicsError::NumericalInstability`] if $1/k_BT$ overflows, or $Z$ is not a
///   finite positive number: an empty list of energies, or a sum that overflows or underflows the
///   scalar type.
///
/// # References
/// * Landau, L. D., & Lifshitz, E. M., "Statistical Physics, Part 1," 3rd ed., Pergamon (1980).
pub fn partition_function_kernel<R>(
    energies: &CausalTensor<R>,
    temp: Temperature<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Sum,
{
    let beta = inverse_temperature(temp, "partition_function_kernel: temperature")?;
    if !energies.as_slice().iter().all(|e| e.is_finite()) {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "partition_function_kernel: energies must be finite".into(),
        ));
    }
    let z: R = energies.as_slice().iter().map(|&e| (-beta * e).exp()).sum();

    if !z.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite partition function value".into(),
        ));
    }
    if z <= R::zero() {
        return Err(PhysicsError::NumericalInstability(
            "Partition function is zero: no energies, or every Boltzmann factor underflows".into(),
        ));
    }

    Ok(z)
}
