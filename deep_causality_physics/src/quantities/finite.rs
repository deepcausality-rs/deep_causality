/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use alloc::format;
use deep_causality_algebra::RealField;

/// Refuses a value that is NaN or infinite. `name` is the quantity named in the error.
///
/// # Errors
/// [`PhysicsError::PhysicalInvariantBroken`].
pub(crate) fn require_finite_quantity<R>(val: R, name: &str) -> Result<(), PhysicsError>
where
    R: RealField,
{
    if val.is_finite() {
        Ok(())
    } else {
        Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{name} must be finite"
        )))
    }
}
