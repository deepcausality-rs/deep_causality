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

use crate::{DivisionAlgebra, RealField};
use core::ops::{Div, Mul};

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

/// `components` divided by `norm`, their Euclidean norm.
///
/// A norm can overflow where every component is finite. A quarter of up to sixteen finite
/// components has a finite norm and the same direction.
#[inline]
pub(crate) fn direction<T: RealField, const N: usize>(components: [T; N], norm: T) -> [T; N] {
    if !norm.is_infinite() {
        return components.map(|c| c / norm);
    }
    let four = four();
    let quarter = components.map(|c| c / four);
    let norm = euclidean_norm(quarter);
    quarter.map(|c| c / norm)
}

/// The reciprocal of a conjugate with an infinite component, which is zero. Each zero carries the
/// sign of its component.
#[inline]
pub(crate) fn reciprocal_of_infinite<T: RealField>(component: T) -> T {
    if component.is_infinite() {
        T::one() / component
    } else {
        component * T::zero()
    }
}

/// The right quotient `lhs · rhs⁻¹` in an algebra with a multiplicative norm.
///
/// Both operands are scaled when `|rhs|²` leaves the safe range, so the inverse of a very large or
/// very small divisor stays in range. The product is formed again from operands of unit size if a
/// component is not finite: a term or a scaled dividend can overflow where the quotient does not.
#[inline]
pub(crate) fn quotient<T, A, const N: usize>(lhs: A, rhs: A, components: impl Fn(&A) -> [T; N]) -> A
where
    T: RealField,
    A: DivisionAlgebra<T> + Copy + Mul<Output = A> + Mul<T, Output = A> + Div<T, Output = A>,
{
    let direct = if is_safe_square(rhs.norm_sqr()) {
        lhs * rhs.inverse()
    } else {
        let max = max_abs(components(&rhs));
        (lhs / max) * (rhs / max).inverse()
    };
    if components(&direct).into_iter().all(|c| c.is_finite()) {
        return direct;
    }
    let lhs_max = max_abs(components(&lhs));
    if !lhs_max.is_finite() {
        return direct;
    }
    let rhs_max = max_abs(components(&rhs));
    let unit = (lhs / lhs_max) * (rhs / rhs_max).inverse();
    let scale = lhs_max / rhs_max;
    if scale.is_finite() {
        return unit * scale;
    }
    // No component of `unit` exceeds four, so the product with `lhs_max` stays in range.
    let four = four();
    unit / four * lhs_max / rhs_max * four
}

#[inline]
pub(crate) fn four<T: RealField>() -> T {
    let two = T::one() + T::one();
    two + two
}

#[inline]
fn sum_of_squares<T: RealField, const N: usize>(components: [T; N]) -> T {
    components.into_iter().fold(T::zero(), |acc, c| acc + c * c)
}
