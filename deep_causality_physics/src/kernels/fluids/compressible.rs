/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Compressible-flow thermodynamic kernels.
//!
//! Includes ideal-gas speed of sound, specific and total enthalpy, isentropic
//! stagnation (total) pressure / temperature, and the local entropy-production
//! rate for a Newtonian fluid with heat conduction.
//!
//! Conventions: SI units throughout. `γ` is the ratio of specific heats
//! (dimensionless); `R_specific` is the specific gas constant (J/(kg·K));
//! `c_p` is the specific heat at constant pressure (J/(kg·K)).
//!
//! A kernel that returns a plain value has no error channel: non-finite input or an overflow gives a
//! non-finite result.

use crate::PhysicsError;
use crate::Speed;
use crate::Temperature;
use crate::kernels::fluids::dimensionless::ensure_finite;
use crate::kernels::fluids::turbulence::require_positive;
use crate::{Pressure, SpecificEnthalpy, Velocity3, VelocityGradient, ViscousStress};
use alloc::format;
use deep_causality_algebra::RealField;
use deep_causality_linear::{dot_n, double_dot_3x3};
use deep_causality_num::FromPrimitive;

/// Ideal-gas speed of sound `a = √(γ · R_s · T)`.
///
/// Errors unless `γ`, `R_s` and `T` are positive and the result is finite.
///
/// # References
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (29b).
pub fn speed_of_sound_ideal_gas_kernel<R>(
    gamma: R,
    r_specific: R,
    temperature: &Temperature<R>,
) -> Result<Speed<R>, PhysicsError>
where
    R: RealField,
{
    let arg = gamma * r_specific * temperature.value();
    if gamma <= R::zero() || arg <= R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "speed_of_sound_ideal_gas_kernel: γ·R_s·T must be positive".into(),
        ));
    }
    Speed::new(arg.sqrt())
}

/// Specific enthalpy `h = c_p · T` (J/kg) for an ideal gas with constant `c_p`.
///
/// # References
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eqs. (19b) and (20).
pub fn specific_enthalpy_kernel<R>(cp: R, temperature: &Temperature<R>) -> SpecificEnthalpy<R>
where
    R: RealField,
{
    SpecificEnthalpy::new_unchecked(cp * temperature.value())
}

/// Total (stagnation) enthalpy `h_0 = h + 0.5 · ‖u‖²` (J/kg).
///
/// # References
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (32a).
pub fn total_enthalpy_kernel<R>(
    h: &SpecificEnthalpy<R>,
    u: &Velocity3<R>,
) -> Result<SpecificEnthalpy<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let u_raw = u.value();
    let speed_sq = u_raw[0] * u_raw[0] + u_raw[1] * u_raw[1] + u_raw[2] * u_raw[2];
    SpecificEnthalpy::new(h.value() + half * speed_sq)
}

/// Isentropic stagnation pressure
/// `p_0 = p · (1 + (γ−1)/2 · M²)^(γ/(γ−1))`.
///
/// Errors unless `M` is finite and `≥ 0` and `γ` is finite and `> 1` (the
/// exponent diverges at `γ = 1`), or when [`Pressure::new`] rejects the result.
///
/// # References
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (44).
pub fn total_pressure_isentropic_kernel<R>(
    p: &Pressure<R>,
    mach: R,
    gamma: R,
) -> Result<Pressure<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let factor = isentropic_stagnation_factor(mach, gamma, "total_pressure_isentropic_kernel")?;
    let exponent = gamma / (gamma - R::one());
    Pressure::new(p.value() * factor.powf(exponent))
}

/// Isentropic stagnation temperature
/// `T_0 = T · (1 + (γ−1)/2 · M²)`.
///
/// Errors unless `M` is finite and `≥ 0` and `γ` is finite and `> 1`, or when
/// [`Temperature::new`] rejects the result.
///
/// # References
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (43).
pub fn total_temperature_isentropic_kernel<R>(
    t: &Temperature<R>,
    mach: R,
    gamma: R,
) -> Result<Temperature<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let factor = isentropic_stagnation_factor(mach, gamma, "total_temperature_isentropic_kernel")?;
    Temperature::new(t.value() * factor)
}

/// Shared guard + stagnation factor `1 + (γ−1)/2 · M²` for the isentropic
/// kernels. Inclusion-style checks (`!(x >= lo && ...)`) reject NaN.
fn isentropic_stagnation_factor<R>(mach: R, gamma: R, ctx: &str) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    if !(mach >= R::zero() && mach.is_finite()) {
        return Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{ctx}: Mach number must be finite and >= 0"
        )));
    }
    if !(gamma > R::one() && gamma.is_finite()) {
        return Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{ctx}: γ must be finite and > 1"
        )));
    }
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    ensure_finite(R::one() + (gamma - R::one()) * half * mach * mach, ctx)
}

/// Isentropic stagnation-to-static pressure ratio
/// `p₀/p = (1 + (γ−1)/2 · M²)^(γ/(γ−1))`.
///
/// Dimensionless; valid for a calorically perfect gas along an isentrope.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] unless `M` is finite and `≥ 0`
/// and `γ` is finite and `> 1` (NaN inputs are rejected), or if the result
/// is not finite.
///
/// # References
/// * Anderson, "Modern Compressible Flow: With Historical Perspective,"
///   McGraw-Hill — isentropic flow relations (Ch. 3).
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (44).
pub fn isentropic_pressure_ratio_kernel<R>(mach: R, gamma: R) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let factor = isentropic_stagnation_factor(mach, gamma, "isentropic_pressure_ratio_kernel")?;
    ensure_finite(
        factor.powf(gamma / (gamma - R::one())),
        "isentropic_pressure_ratio_kernel",
    )
}

/// Isentropic stagnation-to-static temperature ratio
/// `T₀/T = 1 + (γ−1)/2 · M²`.
///
/// Dimensionless; valid for a calorically perfect gas (adiabatic — no
/// isentropy needed for the temperature ratio itself).
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] unless `M` is finite and `≥ 0`
/// and `γ` is finite and `> 1` (NaN inputs are rejected), or if the result
/// is not finite.
///
/// # References
/// * Anderson, "Modern Compressible Flow: With Historical Perspective,"
///   McGraw-Hill — isentropic flow relations (Ch. 3).
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (43).
pub fn isentropic_temperature_ratio_kernel<R>(mach: R, gamma: R) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    isentropic_stagnation_factor(mach, gamma, "isentropic_temperature_ratio_kernel")
}

/// Isentropic stagnation-to-static density ratio
/// `ρ₀/ρ = (1 + (γ−1)/2 · M²)^(1/(γ−1))`.
///
/// Dimensionless; valid for a calorically perfect gas along an isentrope.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] unless `M` is finite and `≥ 0`
/// and `γ` is finite and `> 1` (NaN inputs are rejected), or if the result
/// is not finite.
///
/// # References
/// * Anderson, "Modern Compressible Flow: With Historical Perspective,"
///   McGraw-Hill — isentropic flow relations (Ch. 3).
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (45).
pub fn isentropic_density_ratio_kernel<R>(mach: R, gamma: R) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let factor = isentropic_stagnation_factor(mach, gamma, "isentropic_density_ratio_kernel")?;
    ensure_finite(
        factor.powf(R::one() / (gamma - R::one())),
        "isentropic_density_ratio_kernel",
    )
}

/// Area–Mach relation for quasi-one-dimensional isentropic duct flow:
/// `A/A* = (1/M) · [ 2/(γ+1) · (1 + (γ−1)/2 · M²) ]^((γ+1)/(2(γ−1)))`,
/// where `A*` is the sonic-throat area.
///
/// Dimensionless. `A/A* = 1` exactly at `M = 1`; the relation is
/// double-valued in `M` for `A/A* > 1` (one subsonic, one supersonic branch).
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] unless `M` is finite and `> 0`
/// (the relation divides by `M`, and `A/A*` diverges at rest) and `γ` is
/// finite and `> 1` (NaN inputs are rejected), or if the result is not finite.
///
/// # References
/// * Anderson, "Modern Compressible Flow: With Historical Perspective,"
///   McGraw-Hill — area–Mach relation, quasi-one-dimensional flow (Ch. 5).
/// * Ames Research Staff, "Equations, Tables, and Charts for Compressible Flow," NACA Report 1135
///   (1953), Eq. (80).
pub fn area_mach_ratio_kernel<R>(mach: R, gamma: R) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    if !(mach > R::zero() && mach.is_finite()) {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "area_mach_ratio_kernel: Mach number must be finite and > 0".into(),
        ));
    }
    let factor = isentropic_stagnation_factor(mach, gamma, "area_mach_ratio_kernel")?;
    let two = R::from_f64(2.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(2.0) failed".into()))?;
    let gp1 = gamma + R::one();
    let exponent = gp1 / (two * (gamma - R::one()));
    ensure_finite(
        (two / gp1 * factor).powf(exponent) / mach,
        "area_mach_ratio_kernel",
    )
}

/// Local entropy-production rate density (W/(m³·K)) for a Newtonian fluid:
/// `σ = Φ/T + κ · ‖∇T‖² / T²`
/// where `Φ = τ : ∇u` is viscous dissipation and `κ` is thermal conductivity.
///
/// For a Newtonian fluid both terms are non-negative (Clausius–Duhem
/// inequality). Errors unless `T` and `T²` are finite and positive, `κ` is finite and `≥ 0`,
/// and the result is finite.
///
/// The `tau` argument is typed as [`ViscousStress<R>`], so the full Cauchy
/// stress `−p I + τ` cannot be passed here without an explicit conversion.
///
/// # References
/// * Landau, L. D., & Lifshitz, E. M., "Fluid Mechanics," 2nd ed., Pergamon (1987), Sec. 49.
pub fn entropy_production_rate_kernel<R>(
    temperature: &Temperature<R>,
    tau: &ViscousStress<R>,
    grad_u: &VelocityGradient<R>,
    thermal_conductivity: R,
    grad_temperature: &[R; 3],
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let t = require_positive(
        temperature.value(),
        "entropy_production_rate_kernel: temperature",
    )?;
    let t_sq = require_positive(t * t, "entropy_production_rate_kernel: temperature²")?;
    // Fourier's law fixes the sign of κ ≥ 0 for any physically realisable
    // material; a negative thermal conductivity would have heat flowing
    // from cold to hot and would let the kernel return σ < 0.
    if !thermal_conductivity.is_finite() || thermal_conductivity < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "entropy_production_rate_kernel: thermal_conductivity must be finite and ≥ 0".into(),
        ));
    }

    // Φ = τ : ∇u
    let phi = double_dot_3x3(tau.value(), grad_u.value());

    let grad_t_norm_sq = dot_n(grad_temperature, grad_temperature);

    let rate = phi / t + thermal_conductivity * grad_t_norm_sq / t_sq;
    if !rate.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "entropy_production_rate_kernel: result must be finite".into(),
        ));
    }
    Ok(rate)
}
