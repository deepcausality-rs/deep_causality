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
use std::ops::{Div, Mul, Neg};

/// Multiplies `values` by the power of two that brings the largest magnitude into `[1, 2)`, and
/// returns the exponent of that power.
///
/// Values that are all zero, and values among which one is infinite, stay as they are. A value
/// below the smallest normal number in the new unit rounds.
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
        *value = scale(*value, exponent);
    }
    exponent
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
    fn test_normalize_leaves_values_without_a_finite_nonzero_size() {
        for original in [[0.0, 0.0], [1.0, f64::INFINITY], [f64::NEG_INFINITY, 1.0]] {
            let mut values = original;
            assert_eq!(normalize(&mut values), 0);
            assert_eq!(values, original);
        }
    }
}
