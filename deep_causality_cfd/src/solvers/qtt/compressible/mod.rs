/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B compressible shock-capturing QTT solver family. Stage 2 provides the 1-D conservative Euler
//! flux (ideal gas + global Lax–Friedrichs, i.e. Rusanov with a global wave-speed estimate), gated by
//! the Sod exact-Riemann solution; later stages add the body-fitted coordinate coupling, IMEX time
//! integration, and shock fitting.

mod euler_1d;
mod fitting;
mod forcing;
mod imex;
mod marcher_2d;
mod marcher_3d;
mod marcher_3d_fitted;

pub use euler_1d::{CompressibleEuler1d, EulerState, ideal_gas_pressure};
pub use fitting::{
    FittedNormalShock, Park2tClosure, PostShockState, RAMC_II_ALLOWANCE_DECADES,
    RAMC_II_ANCHOR_ALTITUDE_M, RAMC_II_NE_ANCHOR, REDUCED_MASS_AMU, StagnationOutcome,
    reduced_mass_amu,
};
pub use forcing::ForcingRegion;
pub use imex::{AcousticImex1d, conservation_round, positivity_floor};
pub use marcher_2d::{CompressibleMarcher2d, EulerState2d, EulerStateTt2d, ideal_gas_pressure_2d};
pub use marcher_3d::{CompressibleMarcher3d, EulerState3d, EulerStateTt3d};
pub use marcher_3d_fitted::CompressibleMarcher3dFitted;

use crate::CfdScalar;
use deep_causality_physics::PhysicsError;

/// Reject a non-hyperbolic pressure before it enters the flux.
///
/// The ideal-gas EOS is hyperbolic only for `p > 0`; a state with `E < ½ρ|u|²` yields `p ≤ 0`, at
/// which the acoustic wave speed `c = √(γp/ρ)` has no real value and the Lax–Friedrichs flux computed
/// from `p` is not an approximation to the equations being solved. All four marchers
/// (`euler_1d`, `marcher_2d`, `marcher_3d`, `marcher_3d_fitted`) share this check and its diagnostic
/// through [`cell_primitives`].
/// The check is a comparison, so it acts identically at every supported precision.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] naming the pressure value and the offending cell index.
pub(crate) fn require_positive_pressure<R: CfdScalar>(
    p: R,
    cell: usize,
) -> Result<(), PhysicsError> {
    if p <= R::zero() || !p.is_finite() {
        return Err(PhysicsError::PhysicalInvariantBroken(alloc::format!(
            "compressible flux: pressure must stay positive (ideal-gas EOS is not hyperbolic at \
             p <= 0), got p = {p:?} at cell {cell}"
        )));
    }
    Ok(())
}

/// Reject a non-positive or non-finite density before it divides the momentum.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] naming the density value and the offending cell index.
pub(crate) fn require_positive_density<R: CfdScalar>(
    rho: R,
    cell: usize,
) -> Result<(), PhysicsError> {
    if rho <= R::zero() || !rho.is_finite() {
        return Err(PhysicsError::PhysicalInvariantBroken(alloc::format!(
            "compressible flux: density must stay positive, got rho = {rho:?} at cell {cell}"
        )));
    }
    Ok(())
}

/// The velocity, the ideal-gas pressure and the wave speed `max_d |u_d| + c` of one cell, from its
/// conservative state `(ρ, ρu, ρE)` in `D` dimensions.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] if the density or the pressure is not finite and positive;
/// [`PhysicsError::NumericalInstability`] if the wave speed is not finite and positive, or the momentum or
/// energy flux overflows.
pub(crate) fn cell_primitives<R: CfdScalar, const D: usize>(
    rho: R,
    mom: [R; D],
    energy: R,
    gamma: R,
    cell: usize,
) -> Result<([R; D], R, R), PhysicsError> {
    require_positive_density(rho, cell)?;
    let half = R::from_f64(0.5).unwrap_or_else(R::one);
    let mom2 = mom.iter().fold(R::zero(), |a, &m| a + m * m);
    let p = (gamma - R::one()) * (energy - half * mom2 / rho);
    require_positive_pressure(p, cell)?;
    let vel = mom.map(|m| m / rho);
    let v_max = vel
        .iter()
        .fold(R::zero(), |a, v| if v.abs() > a { v.abs() } else { a });
    let speed = v_max + (gamma * p / rho).sqrt();
    // The two products bound every momentum and energy flux component.
    if speed <= R::zero()
        || !speed.is_finite()
        || !(mom2 / rho + p).is_finite()
        || !((energy + p) * speed).is_finite()
    {
        return Err(PhysicsError::NumericalInstability(alloc::format!(
            "compressible flux: wave speed {speed:?} or flux out of range at cell {cell} (rho = {rho:?}, \
             p = {p:?})"
        )));
    }
    Ok((vel, p, speed))
}

/// Check every cell of a dense conservative state with [`cell_primitives`], without building the fluxes.
///
/// # Errors
/// Those of [`cell_primitives`], for the first offending cell.
pub(crate) fn require_physical_state<R: CfdScalar, const D: usize>(
    rho: &[R],
    mom: [&[R]; D],
    energy: &[R],
    gamma: R,
) -> Result<(), PhysicsError> {
    for (cell, (&r, &e)) in rho.iter().zip(energy).enumerate() {
        cell_primitives(r, mom.map(|m| m[cell]), e, gamma, cell)?;
    }
    Ok(())
}

/// Refuse a ratio of specific heats that is not finite and greater than 1.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`] naming the value.
pub(crate) fn require_gamma<R: CfdScalar>(gamma: R) -> Result<(), PhysicsError> {
    if !gamma.is_finite() || gamma <= R::one() {
        return Err(PhysicsError::PhysicalInvariantBroken(alloc::format!(
            "ratio of specific heats gamma must be finite and > 1, got {gamma:?}"
        )));
    }
    Ok(())
}

/// Validate the parameters the three IMEX marchers share.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] if `s_ref` is not finite and positive;
/// [`PhysicsError::PhysicalInvariantBroken`] if `gamma` is not finite and greater than 1, or `dt` is not
/// finite and positive.
pub(crate) fn require_marcher_parameters<R: CfdScalar>(
    gamma: R,
    dt: R,
    s_ref: R,
) -> Result<(), PhysicsError> {
    if !s_ref.is_finite() || s_ref <= R::zero() {
        return Err(PhysicsError::NumericalInstability(alloc::format!(
            "compressible marcher: reference wave speed s_ref must be finite and positive, got {s_ref:?}"
        )));
    }
    require_gamma(gamma)?;
    if !dt.is_finite() || dt <= R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(alloc::format!(
            "compressible marcher: time step dt must be finite and positive, got {dt:?}"
        )));
    }
    Ok(())
}
