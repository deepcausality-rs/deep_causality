/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The checks the configuration builders share. Each refusal names the setting and its value.

use crate::CfdScalar;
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
/// [`PhysicsError::DimensionMismatch`] when the cell count does not fit a `usize`.
pub(crate) fn grid_extents(lx: usize, ly: usize) -> Result<[usize; 2], PhysicsError> {
    if lx.saturating_add(ly) >= usize::BITS as usize {
        return Err(PhysicsError::DimensionMismatch(format!(
            "a 2^{lx} x 2^{ly} grid exceeds the addressable cell count"
        )));
    }
    Ok([1usize << lx, 1usize << ly])
}
