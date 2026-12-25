/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::PhysicsError;
use crate::utils::row_major::row_major;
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
/// [`PhysicsError::NumericalInstability`] if the metric is singular or not finite, or its inverse
/// overflows.
pub(crate) fn invert_4x4<T>(t: &CausalTensor<T>) -> Result<[T; 16], PhysicsError>
where
    T: Field + Copy + PartialEq + Into<f64>,
{
    let (scaled, pivots) = scaled_rows(&metric_block(t)?, determinant_4x4)?;
    let inverse = inverse_4x4(&scaled)?;
    unscaled_inverse(&inverse, &pivots).map(|inv| core::array::from_fn(|i| inv[i / 4][i % 4]))
}

/// The inverse of a spatial metric.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] if the metric is singular or not finite, or its inverse
/// overflows.
pub(crate) fn invert_spatial_metric<T>(m: &[[T; 3]; 3]) -> Result<[[T; 3]; 3], PhysicsError>
where
    T: Field + Copy + Into<f64>,
{
    let (g, pivots) = scaled_rows(m, determinant_3x3)?;
    let det = determinant_3x3(&g);
    // The transposed cofactors; the cyclic indices carry the sign. `inverse_3x3` of
    // `deep_causality_linear` needs `PartialEq`, which the scalar of `AdmOps` does not have.
    let inverse = core::array::from_fn(|i| {
        core::array::from_fn(|j| {
            let (r, s) = ((j + 1) % 3, (j + 2) % 3);
            let (p, q) = ((i + 1) % 3, (i + 2) % 3);
            (g[r][p] * g[s][q] - g[r][q] * g[s][p]) / det
        })
    });
    unscaled_inverse(&inverse, &pivots)
}

/// Refuses a spatial metric that is singular or not finite.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`]
pub(crate) fn check_spatial_metric<T>(m: &[[T; 3]; 3]) -> Result<(), PhysicsError>
where
    T: Field + Copy + Into<f64>,
{
    scaled_rows(m, determinant_3x3).map(|_| ())
}

/// A matrix of scaled rows and the pivots its rows were divided by.
type ScaledRows<T, const N: usize> = ([[T; N]; N], [T; N]);

/// Divides each row of a metric by its pivot, the entry of largest magnitude. The determinant of the
/// result is at most `N!`, while the determinant of a metric in metres overflows `f32` from about
/// `r = 4e9 m`.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] if the metric is singular or not finite.
fn scaled_rows<T, const N: usize>(
    m: &[[T; N]; N],
    determinant: impl Fn(&[[f64; N]; N]) -> f64,
) -> Result<ScaledRows<T, N>, PhysicsError>
where
    T: Field + Copy + Into<f64>,
{
    let magnitude = |x: T| -> f64 { x.into().abs() };
    let pivots = m.map(|row| {
        row.into_iter().fold(row[0], |max, x| {
            if magnitude(x) > magnitude(max) {
                x
            } else {
                max
            }
        })
    });
    let entries: [[f64; N]; N] =
        core::array::from_fn(|i| m[i].map(|x| x.into() / pivots[i].into()));
    // A zero row or an entry that is not finite makes the ratio NaN, which fails the comparison.
    let ratio = determinant(&entries).abs();
    if ratio > SINGULAR_RATIO.max(8.0 * unit_of_rounding::<T>()) {
        let scaled = core::array::from_fn(|i| m[i].map(|x| x / pivots[i]));
        Ok((scaled, pivots))
    } else {
        Err(PhysicsError::NumericalInstability(
            "Metric determinant is near zero (singular) or not finite".into(),
        ))
    }
}

/// The inverse of a matrix, from the inverse of its scaled rows and the pivots.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] if an entry is not finite.
fn unscaled_inverse<T, const N: usize>(
    inverse: &[[T; N]; N],
    pivots: &[T; N],
) -> Result<[[T; N]; N], PhysicsError>
where
    T: Field + Copy + Into<f64>,
{
    let result: [[T; N]; N] =
        core::array::from_fn(|i| core::array::from_fn(|j| inverse[i][j] / pivots[j]));
    if result.iter().flatten().all(|&x| x.into().is_finite()) {
        Ok(result)
    } else {
        Err(PhysicsError::NumericalInstability(
            "Inverse metric is not finite".into(),
        ))
    }
}
