/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Dimensionless number kernels for fluid mechanics.
//!
//! Each kernel computes one canonical dimensionless number from SI inputs.
//! Every kernel returns `PhysicsError::PhysicalInvariantBroken` when a divisor
//! is zero or not finite, and when the result is not finite.
//!
//! Identities maintained across the surface:
//! - `Pe = Re · Pr`
//! - `Ra = Gr · Pr`
//! - `Le = α / D = Sc / Pr`
//!
//! # References
//! * White, F. M., "Fluid Mechanics," 5th ed., McGraw-Hill (2003) (Re, M, Fr, We, Sr).
//! * White, F. M., "Viscous Fluid Flow," 3rd ed., McGraw-Hill (2006) (Pr, Ec, Le).
//! * Incropera, F. P., & DeWitt, D. P., "Fundamentals of Heat and Mass Transfer," 6th ed., Wiley
//!   (2007) (Pe, Ra, Gr, Sc, Nu).
//! * Turner, J. S., "Buoyancy Effects in Fluids," Cambridge University Press (1973) (Ri).
//! * Karniadakis, G., Beskok, A., & Aluru, N., "Microflows and Nanoflows," Springer (2005) (Kn).
//! * Brennen, C. E., "Fundamentals of Multiphase Flow," Cambridge University Press (2005) (St).
//! * Clift, R., Grace, J. R., & Weber, M. E., "Bubbles, Drops, and Particles," Academic Press (1978)
//!   (Bo, Ca).

use crate::PhysicsError;
use crate::{Density, KinematicViscosity, Viscosity};
use crate::{Length, Speed};
use alloc::format;
use deep_causality_algebra::RealField;

#[inline]
pub(crate) fn ensure_nonzero<R: RealField>(val: R, ctx: &str) -> Result<R, PhysicsError> {
    if val == R::zero() {
        Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{}: divisor is zero",
            ctx
        )))
    } else if !val.is_finite() {
        Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{}: divisor is not finite",
            ctx
        )))
    } else {
        Ok(val)
    }
}

/// `val`, or an error if it is NaN or infinite.
#[inline]
pub(crate) fn ensure_finite<R: RealField>(val: R, ctx: &str) -> Result<R, PhysicsError> {
    if val.is_finite() {
        Ok(val)
    } else {
        Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{}: result is not finite",
            ctx
        )))
    }
}

/// Reynolds number `Re = u · L / ν`. Ratio of inertial to viscous forces.
pub fn reynolds_number_kernel<R>(
    u: &Speed<R>,
    length: &Length<R>,
    nu: &KinematicViscosity<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let v = ensure_nonzero(nu.value(), "reynolds_number_kernel")?;
    ensure_finite(u.value() * length.value() / v, "reynolds_number_kernel")
}

/// Mach number `M = u / a`. Flow speed in units of the local sound speed.
pub fn mach_number_kernel<R>(u: &Speed<R>, sound_speed: &Speed<R>) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let a = ensure_nonzero(sound_speed.value(), "mach_number_kernel")?;
    ensure_finite(u.value() / a, "mach_number_kernel")
}

/// Froude number `Fr = u / √(g · L)`. Inertial to gravitational forces.
pub fn froude_number_kernel<R>(
    u: &Speed<R>,
    gravity: R,
    length: &Length<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let g_l = gravity * length.value();
    if !g_l.is_finite() || g_l <= R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "froude_number_kernel: gravity · length must be positive and finite".into(),
        ));
    }
    ensure_finite(u.value() / g_l.sqrt(), "froude_number_kernel")
}

/// Weber number `We = ρ · u² · L / σ`. Inertial to surface-tension forces.
pub fn weber_number_kernel<R>(
    rho: &Density<R>,
    u: &Speed<R>,
    length: &Length<R>,
    surface_tension: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let sigma = ensure_nonzero(surface_tension, "weber_number_kernel")?;
    let u_val = u.value();
    ensure_finite(
        rho.value() * u_val * u_val * length.value() / sigma,
        "weber_number_kernel",
    )
}

/// Prandtl number `Pr = ν / α`. Momentum diffusivity to thermal diffusivity.
pub fn prandtl_number_kernel<R>(
    nu: &KinematicViscosity<R>,
    thermal_diffusivity: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let alpha = ensure_nonzero(thermal_diffusivity, "prandtl_number_kernel")?;
    ensure_finite(nu.value() / alpha, "prandtl_number_kernel")
}

/// Peclet number (thermal) `Pe = u · L / α`. Convective to diffusive heat transport.
///
/// Identity: `Pe = Re · Pr`.
pub fn peclet_number_kernel<R>(
    u: &Speed<R>,
    length: &Length<R>,
    thermal_diffusivity: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let alpha = ensure_nonzero(thermal_diffusivity, "peclet_number_kernel")?;
    ensure_finite(u.value() * length.value() / alpha, "peclet_number_kernel")
}

/// Strouhal number `Sr = f · L / u`. Oscillation frequency to flow.
pub fn strouhal_number_kernel<R>(
    frequency: R,
    length: &Length<R>,
    u: &Speed<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let u_val = ensure_nonzero(u.value(), "strouhal_number_kernel")?;
    ensure_finite(frequency * length.value() / u_val, "strouhal_number_kernel")
}

/// Knudsen number `Kn = λ / L`. Mean free path to characteristic length.
pub fn knudsen_number_kernel<R>(mean_free_path: R, length: &Length<R>) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let l = ensure_nonzero(length.value(), "knudsen_number_kernel")?;
    ensure_finite(mean_free_path / l, "knudsen_number_kernel")
}

/// Richardson number `Ri = g · β · ΔT · L / u²`. Buoyancy to shear forces.
pub fn richardson_number_kernel<R>(
    gravity: R,
    expansion_coefficient: R,
    delta_temperature: R,
    length: &Length<R>,
    u: &Speed<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let u_val = u.value();
    let u_sq = ensure_nonzero(u_val * u_val, "richardson_number_kernel: u²")?;
    ensure_finite(
        gravity * expansion_coefficient * delta_temperature * length.value() / u_sq,
        "richardson_number_kernel",
    )
}

/// Rayleigh number `Ra = g · β · ΔT · L³ / (ν · α)`. Drives free convection.
///
/// Identity: `Ra = Gr · Pr`.
pub fn rayleigh_number_kernel<R>(
    gravity: R,
    expansion_coefficient: R,
    delta_temperature: R,
    length: &Length<R>,
    nu: &KinematicViscosity<R>,
    thermal_diffusivity: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let nu_alpha = ensure_nonzero(
        nu.value() * thermal_diffusivity,
        "rayleigh_number_kernel: ν · α",
    )?;
    let l = length.value();
    ensure_finite(
        gravity * expansion_coefficient * delta_temperature * l * l * l / nu_alpha,
        "rayleigh_number_kernel",
    )
}

/// Grashof number `Gr = g · β · ΔT · L³ / ν²`. Buoyancy to viscous forces.
pub fn grashof_number_kernel<R>(
    gravity: R,
    expansion_coefficient: R,
    delta_temperature: R,
    length: &Length<R>,
    nu: &KinematicViscosity<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let v = nu.value();
    let nu_sq = ensure_nonzero(v * v, "grashof_number_kernel: ν²")?;
    let l = length.value();
    ensure_finite(
        gravity * expansion_coefficient * delta_temperature * l * l * l / nu_sq,
        "grashof_number_kernel",
    )
}

/// Eckert number `Ec = u² / (c_p · ΔT)`. Kinetic energy to enthalpy difference.
pub fn eckert_number_kernel<R>(
    u: &Speed<R>,
    specific_heat: R,
    delta_temperature: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let denom = ensure_nonzero(
        specific_heat * delta_temperature,
        "eckert_number_kernel: c_p · ΔT",
    )?;
    let u_val = u.value();
    ensure_finite(u_val * u_val / denom, "eckert_number_kernel")
}

/// Schmidt number `Sc = ν / D`. Momentum diffusivity to mass diffusivity.
pub fn schmidt_number_kernel<R>(
    nu: &KinematicViscosity<R>,
    mass_diffusivity: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let d = ensure_nonzero(mass_diffusivity, "schmidt_number_kernel")?;
    ensure_finite(nu.value() / d, "schmidt_number_kernel")
}

/// Lewis number `Le = α / D`. Thermal to mass diffusivity.
///
/// Identity: `Le = Sc / Pr`.
pub fn lewis_number_kernel<R>(
    thermal_diffusivity: R,
    mass_diffusivity: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let d = ensure_nonzero(mass_diffusivity, "lewis_number_kernel")?;
    ensure_finite(thermal_diffusivity / d, "lewis_number_kernel")
}

/// Particle Stokes number `St = τ_p · u / L`.
///
/// Ratio of particle response time to flow time scale. `St ≫ 1`: particle
/// trajectories decouple from flow; `St ≪ 1`: particles follow streamlines.
pub fn particle_stokes_number_kernel<R>(
    particle_relaxation_time: R,
    u: &Speed<R>,
    length: &Length<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let l = ensure_nonzero(length.value(), "particle_stokes_number_kernel")?;
    ensure_finite(
        particle_relaxation_time * u.value() / l,
        "particle_stokes_number_kernel",
    )
}

/// Capillary number `Ca = μ · u / σ`. Viscous to surface-tension forces.
pub fn capillary_number_kernel<R>(
    mu: &Viscosity<R>,
    u: &Speed<R>,
    surface_tension: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let sigma = ensure_nonzero(surface_tension, "capillary_number_kernel")?;
    ensure_finite(mu.value() * u.value() / sigma, "capillary_number_kernel")
}

/// Bond (Eötvös) number `Bo = ρ · g · L² / σ`. Gravity to surface tension.
///
/// For two fluids of comparable density `rho` is the density difference.
pub fn bond_number_kernel<R>(
    rho: &Density<R>,
    gravity: R,
    length: &Length<R>,
    surface_tension: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let sigma = ensure_nonzero(surface_tension, "bond_number_kernel")?;
    let l = length.value();
    ensure_finite(rho.value() * gravity * l * l / sigma, "bond_number_kernel")
}

/// Nusselt number `Nu = h · L / k`. Convective to conductive heat transfer.
pub fn nusselt_number_kernel<R>(
    heat_transfer_coefficient: R,
    length: &Length<R>,
    thermal_conductivity: R,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let k = ensure_nonzero(thermal_conductivity, "nusselt_number_kernel")?;
    ensure_finite(
        heat_transfer_coefficient * length.value() / k,
        "nusselt_number_kernel",
    )
}
