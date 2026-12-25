/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use alloc::string::ToString;
use deep_causality_algebra::RealField;
use deep_causality_num_complex::Complex;

/// Refuses values of which one is NaN or infinite.
///
/// A result too small for the scalar type is zero, the nearest value the type holds, and passes.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] with `message`.
pub(crate) fn require_finite<R>(values: &[R], message: &str) -> Result<(), PhysicsError>
where
    R: RealField,
{
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(PhysicsError::NumericalInstability(message.to_string()))
    }
}

/// [`require_finite`] for complex values: both parts of each value must be finite.
pub(crate) fn require_finite_complex<R>(
    values: &[Complex<R>],
    message: &str,
) -> Result<(), PhysicsError>
where
    R: RealField,
{
    values
        .iter()
        .try_for_each(|z| require_finite(&[z.re, z.im], message))
}
