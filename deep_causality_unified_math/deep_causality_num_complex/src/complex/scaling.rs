/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Range-safe norms shared by the complex, quaternion and octonion types.
//!
//! A sum of squares overflows once a component passes the square root of the largest finite value,
//! and it loses its digits once a component falls below the square root of the smallest normal one.
//! A norm, an inverse or a quotient can be representable in both cases. The kernels below square
//! directly while the sum stays in a safe range, and divide by the largest component first when it
//! does not.

use crate::RealField;

/// `true` if `sum_of_squares` and its reciprocal carry full precision.
///
/// The range is `[ε⁴, ε⁻⁴]`, which lies inside the normal range of every scalar of this workspace.
/// It is false for zero, for an infinity and for a `NaN`.
#[inline]
pub(crate) fn is_safe_square<T: RealField>(sum_of_squares: T) -> bool {
    let eps_sqr = T::epsilon() * T::epsilon();
    let low = eps_sqr * eps_sqr;
    sum_of_squares >= low && sum_of_squares <= T::one() / low
}

/// The largest absolute value among `components`, or `NaN` if one of them is a `NaN`.
#[inline]
pub(crate) fn max_abs<T: RealField, const N: usize>(components: [T; N]) -> T {
    components.into_iter().fold(T::zero(), |acc, c| {
        let a = c.abs();
        if a.is_nan() || a > acc { a } else { acc }
    })
}

/// The Euclidean norm of `components`.
#[inline]
pub(crate) fn euclidean_norm<T: RealField, const N: usize>(components: [T; N]) -> T {
    let direct = sum_of_squares(components);
    if is_safe_square(direct) {
        return direct.sqrt();
    }
    let max = max_abs(components);
    if max.is_zero() || !max.is_finite() {
        return max;
    }
    max * sum_of_squares(components.map(|c| c / max)).sqrt()
}

#[inline]
fn sum_of_squares<T: RealField, const N: usize>(components: [T; N]) -> T {
    components.into_iter().fold(T::zero(), |acc, c| acc + c * c)
}
