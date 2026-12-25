/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::PhysicsError;
use crate::kernels::relativity::gravity::row_major;
use deep_causality_algebra::Field;
use deep_causality_linear::{determinant_3x3, determinant_4x4, inverse_4x4};
use deep_causality_tensor::CausalTensor;

/// A metric counts as singular when its determinant is below this fraction of the product of the
/// largest entry of each row, or of 8 units of rounding of the scalar type if that is larger. The
/// ratio of a diagonal metric is 1 in any units.
const SINGULAR_RATIO: f64 = 1e-12;

/// The spacing of the scalar type above one, or that of `f64` if the scalar type is finer.
fn unit_of_rounding<T>() -> f64
where
    T: Field + Copy + Into<f64>,
{
    let one = T::one();
    let two = one + one;
    let mut unit = one;
    while (one + unit / two).into() != 1.0 {
        unit /= two;
    }
    unit.into()
}

/// The 4×4 metric block of a single-point tensor of shape `[4, c]` or `[1, 4, c]` with `c ≥ 4`.
/// Columns from 4 on are the padding of the connection slot.
///
/// # Errors
/// [`PhysicsError::DimensionMismatch`] for any other shape.
pub(crate) fn metric_block<T>(t: &CausalTensor<T>) -> Result<[[T; 4]; 4], PhysicsError>
where
    T: Copy,
{
    let cols = match *t.shape() {
        [4, cols] | [1, 4, cols] if cols >= 4 => cols,
        _ => {
            return Err(PhysicsError::DimensionMismatch(format!(
                "Metric of one point must have shape [4, c] or [1, 4, c] with c >= 4, got {:?}",
                t.shape()
            )));
        }
    };
    let data = row_major(t);
    Ok(core::array::from_fn(|r| {
        core::array::from_fn(|c| data[r * cols + c])
    }))
}

/// The inverse metric of a single point, in row-major order.
///
/// # Errors
/// [`PhysicsError::DimensionMismatch`] as [`metric_block`];
/// [`PhysicsError::NumericalInstability`] if the metric is singular or not finite.
pub(crate) fn invert_4x4<T>(t: &CausalTensor<T>) -> Result<[T; 16], PhysicsError>
where
    T: Field + Copy + PartialEq + Into<f64>,
{
    let block = metric_block(t)?;
    let entries = block.map(|row| row.map(Into::into));
    check_regular(determinant_4x4(&entries), &entries, unit_of_rounding::<T>())?;

    let inv = inverse_4x4(&block)?;
    Ok(core::array::from_fn(|i| inv[i / 4][i % 4]))
}

/// Refuses a spatial metric that is singular or not finite.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`]
pub(crate) fn check_spatial_metric<T>(m: &[[T; 3]; 3]) -> Result<(), PhysicsError>
where
    T: Field + Copy + Into<f64>,
{
    let entries = m.map(|row| row.map(Into::into));
    check_regular(determinant_3x3(&entries), &entries, unit_of_rounding::<T>())
}

/// Refuses a matrix whose determinant is negligible against its entries, or not finite.
fn check_regular<const N: usize>(
    determinant: f64,
    entries: &[[f64; N]; N],
    rounding: f64,
) -> Result<(), PhysicsError> {
    let scale: f64 = entries
        .iter()
        .map(|row| row.iter().fold(0.0f64, |max, x| max.max(x.abs())))
        .product();
    if determinant.is_finite() && determinant.abs() > SINGULAR_RATIO.max(8.0 * rounding) * scale {
        Ok(())
    } else {
        Err(PhysicsError::NumericalInstability(
            "Metric determinant is near zero (singular) or not finite".into(),
        ))
    }
}
