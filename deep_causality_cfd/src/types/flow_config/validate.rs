/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The checks the configuration builders share. Each refusal names the setting and its value.

use crate::CfdScalar;
use crate::coordinate::lattice_is_addressable;
use crate::types::flow_config::MarchStop;
use alloc::format;
use deep_causality_physics::PhysicsError;

/// Refuse a value that is not finite.
pub(crate) fn finite<R: CfdScalar>(what: &str, x: R) -> Result<(), PhysicsError> {
    if x.is_finite() {
        Ok(())
    } else {
        Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{what} must be finite, got {x:?}"
        )))
    }
}

/// Refuse a value that is not finite and positive.
pub(crate) fn positive<R: CfdScalar>(what: &str, x: R) -> Result<(), PhysicsError> {
    if x.is_finite() && x > R::zero() {
        Ok(())
    } else {
        Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{what} must be finite and positive, got {x:?}"
        )))
    }
}

/// Refuse a force reference `½ U² L` that is not finite and positive: every force coefficient divides
/// by it.
pub(crate) fn force_reference<R: CfdScalar>(
    what: &str,
    u_ref: R,
    length: R,
) -> Result<(), PhysicsError> {
    let half = R::from_f64(0.5).expect("0.5 lifts into every real field");
    positive(what, half * u_ref * u_ref * length)
}

/// Refuse a steady-state tolerance that is NaN, infinite or negative.
pub(crate) fn march_stop<R: CfdScalar>(stop: &MarchStop<R>) -> Result<(), PhysicsError> {
    match stop {
        MarchStop::Steady { tol, .. } if !tol.is_finite() || *tol < R::zero() => {
            Err(PhysicsError::PhysicalInvariantBroken(format!(
                "the steady-state tolerance must be finite and non-negative, got {tol:?}"
            )))
        }
        _ => Ok(()),
    }
}

/// The extents `[2^lx, 2^ly]` of a tensor-train grid.
///
/// # Errors
/// [`PhysicsError::DimensionMismatch`] when a field on the grid exceeds the address space.
pub(crate) fn grid_extents<R>(lx: usize, ly: usize) -> Result<[usize; 2], PhysicsError> {
    if !lattice_is_addressable::<R>(&[lx, ly]) {
        return Err(PhysicsError::DimensionMismatch(format!(
            "a 2^{lx} x 2^{ly} grid exceeds the address space"
        )));
    }
    Ok([1usize << lx, 1usize << ly])
}
