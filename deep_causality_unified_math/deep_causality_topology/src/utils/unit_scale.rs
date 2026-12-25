/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Changes of the unit of length by a power of two.
//!
//! Products of lengths leave the range of a floating-point type long before the lengths do. A
//! power of two changes the exponents only, so results that are ratios of lengths come out bit for
//! bit the same in the new unit.

use deep_causality_num::{One, Zero};
use std::ops::{Div, Mul, Neg, Sub};

/// Multiplies `values` by the power of two that brings the largest magnitude into `[1, 2)`, and
/// returns the exponent of that power.
///
/// Values that are all zero, and values among which one is infinite, stay as they are. A value
/// below the smallest normal number in the new unit rounds, but not to zero.
pub(crate) fn normalize<T>(values: &mut [T]) -> i32
where
    T: Copy + PartialOrd + Zero + One + Neg<Output = T> + Mul<Output = T> + Div<Output = T>,
{
    let (zero, one) = (T::zero(), T::one());
    let two = one + one;
    let mut largest = values.iter().fold(zero, |largest, &value| {
        let size = if value < zero { -value } else { value };
        if size > largest { size } else { largest }
    });
    if largest == zero || largest / two == largest {
        return 0;
    }
    // One step at a time: the power itself is not a finite number for the smallest lengths.
    let mut exponent = 0;
    while largest < one {
        largest = largest * two;
        exponent += 1;
    }
    while largest >= two {
        largest = largest / two;
        exponent -= 1;
    }
    for value in values {
        *value = if exponent < 0 {
            (exponent..0).fold(*value, |v, _| {
                let half = v / two;
                if half == zero { v } else { half }
            })
        } else {
            scale(*value, exponent)
        };
    }
    exponent
}

/// [`normalize`] for the coordinates of points in `dim` dimensions, stored point by point, with the
/// size of the cloud as the measure instead of its distance from the origin.
///
/// An axis on which the points are closer to each other than to the origin is measured from its
/// point next to the origin. These subtractions are exact in arithmetic that rounds to nearest
/// (Sterbenz), so every difference of two coordinates comes out as before, in the new unit.
pub(crate) fn normalize_points<T>(coords: &mut [T], dim: usize) -> i32
where
    T: Copy
        + PartialOrd
        + Zero
        + One
        + Neg<Output = T>
        + Sub<Output = T>
        + Mul<Output = T>
        + Div<Output = T>,
{
    let zero = T::zero();
    let two = T::one() + T::one();
    for axis in 0..dim {
        let Some(&first) = coords.get(axis) else {
            break;
        };
        let (low, high) =
            coords
                .iter()
                .skip(axis)
                .step_by(dim)
                .fold((first, first), |(low, high), &x| {
                    (
                        if x < low { x } else { low },
                        if x > high { x } else { high },
                    )
                });
        let origin = if low > zero && high / two <= low {
            low
        } else if high < zero && low / two >= high {
            high
        } else {
            continue;
        };
        for x in coords.iter_mut().skip(axis).step_by(dim) {
            *x = *x - origin;
        }
    }
    normalize(coords)
}

/// `value · 2^exponent`.
pub(crate) fn scale<T>(value: T, exponent: i32) -> T
where
    T: Copy + One + Mul<Output = T> + Div<Output = T> + std::ops::Add<Output = T>,
{
    let two = T::one() + T::one();
    (0..exponent.unsigned_abs()).fold(value, |v, _| if exponent > 0 { v * two } else { v / two })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_brings_the_largest_magnitude_into_one_to_two() {
        for largest in [5e-324, 1e-300, 0.75, 1.0, 1.999, 2.0, 1e300, f64::MAX] {
            let original = [0.5 * largest, -largest, 0.0];
            let mut values = original;
            let exponent = normalize(&mut values);
            assert!((1.0..2.0).contains(&-values[1]), "{largest:e}: {values:?}");
            assert_eq!(scale(values[1], -exponent), original[1]);
        }
    }

    #[test]
    fn test_normalize_keeps_a_nonzero_value_apart_from_zero() {
        let mut values = [1e308, 1e-20, -1e-20, 0.0];
        assert_eq!(normalize(&mut values), -1023);
        assert_eq!(values[1..], [5e-324, -5e-324, 0.0]);
    }

    /// The first axis is offset in either direction, the second straddles the origin and the third
    /// reaches from near the origin to one.
    #[test]
    fn test_normalize_points_measures_the_extent_and_keeps_the_differences() {
        for offset in [1e300, -1e300] {
            let mut points = [offset, -0.5, 0.25, offset, 0.75, 1.0];
            assert_eq!(normalize_points(&mut points, 3), 0);
            assert_eq!(points, [0.0, -0.5, 0.25, 0.0, 0.75, 1.0]);
        }
        for sign in [1.0, -1.0] {
            // The far point is exactly twice as far from the origin, and then a little farther.
            let mut points = [sign * 6.0, sign * 3.0, sign * 4.0];
            assert_eq!(normalize_points(&mut points, 1), -1);
            assert_eq!(points, [sign * 1.5, 0.0, sign * 0.5]);
            let mut points = [sign * 6.5, sign * 3.0];
            assert_eq!(normalize_points(&mut points, 1), -2);
            assert_eq!(points, [sign * 1.625, sign * 0.75]);
        }
        assert_eq!(normalize_points::<f64>(&mut [], 2), 0);
    }

    #[test]
    fn test_normalize_leaves_values_without_a_finite_nonzero_size() {
        for original in [[0.0, 0.0], [1.0, f64::INFINITY], [f64::NEG_INFINITY, 1.0]] {
            let mut values = original;
            assert_eq!(normalize(&mut values), 0);
            assert_eq!(values, original);
        }
    }
}
