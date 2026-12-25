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
/// (`euler_1d`, `marcher_2d`, `marcher_3d`, `marcher_3d_fitted`) share this check and its diagnostic.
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
    if !gamma.is_finite() || gamma <= R::one() {
        return Err(PhysicsError::PhysicalInvariantBroken(alloc::format!(
            "compressible marcher: ratio of specific heats gamma must be finite and > 1, got {gamma:?}"
        )));
    }
    if !dt.is_finite() || dt <= R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(alloc::format!(
            "compressible marcher: time step dt must be finite and positive, got {dt:?}"
        )));
    }
    Ok(())
}
