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
use core::cmp::Ordering;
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
/// very small divisor stays in range. A component that is not finite is formed again, because a term
/// or a scaled dividend can overflow where the component does not. A component of the divisor far
/// below the largest one contributes separately, because its share of the inverse can underflow
/// where its share of the quotient does not.
#[inline]
pub(crate) fn quotient<T, A, const N: usize>(
    lhs: A,
    rhs: A,
    components: impl Fn(&A) -> [T; N],
    from_components: impl Fn([T; N]) -> A,
) -> A
where
    T: RealField,
    A: DivisionAlgebra<T> + Copy + Mul<Output = A> + Mul<T, Output = A> + Div<T, Output = A>,
{
    let (dividend, inverse) = if is_safe_square(rhs.norm_sqr()) {
        (lhs, rhs.inverse())
    } else {
        let max = max_abs(components(&rhs));
        (lhs / max, (rhs / max).inverse())
    };
    let shares = components(&inverse);
    let divisor = components(&rhs);
    let has_small_share = shares
        .into_iter()
        .zip(divisor)
        .fold(false, |any, (share, b)| any | is_share_small(share, b));
    let is_finite = |x: &A| components(x).into_iter().all(|c| c.is_finite());
    let direct = if has_small_share && is_finite(&lhs) && is_finite(&rhs) {
        let large = core::array::from_fn(|i| {
            if is_share_small(shares[i], divisor[i]) {
                T::zero()
            } else {
                shares[i]
            }
        });
        let rest = small_shares(lhs, rhs, shares, &components, &from_components);
        dividend * from_components(large) + from_components(rest)
    } else {
        dividend * inverse
    };
    if is_finite(&direct) {
        return direct;
    }
    recover_finite_components(direct, lhs, rhs, components, from_components)
}

/// `true` if `share`, the component of an inverse that `component` of the divisor gives, is so small
/// that it can have lost digits to underflow.
///
/// The bound `ε⁴` lies above the smallest normal value of every scalar of this workspace.
#[inline]
fn is_share_small<T: RealField>(share: T, component: T) -> bool {
    let eps_sqr = T::epsilon() * T::epsilon();
    share.abs() < eps_sqr * eps_sqr && !component.is_zero()
}

/// The part of `lhs · rhs⁻¹` that comes from the components of `rhs` with a small share of the
/// inverse, as given by `is_share_small`, for finite operands.
///
/// The quotient is linear in the conjugate of the divisor, so each component `b` contributes
/// `(lhs · ē) · b / |rhs|²` with its unit `e`. The product with `ē` only permutes the components of
/// `lhs` and changes signs.
#[cold]
fn small_shares<T, A, const N: usize>(
    lhs: A,
    rhs: A,
    shares: [T; N],
    components: impl Fn(&A) -> [T; N],
    from_components: impl Fn([T; N]) -> A,
) -> [T; N]
where
    T: RealField,
    A: DivisionAlgebra<T> + Copy + Mul<Output = A> + Div<T, Output = A>,
{
    let divisor = components(&rhs);
    let max = max_abs(divisor);
    let mut sum = [T::zero(); N];
    let inverse_norm_sqr = T::one() / (rhs / max).norm_sqr();
    let [r, s] = reciprocal_factors(max);
    for (unit, &b) in divisor.iter().enumerate() {
        if !is_share_small(shares[unit], b) {
            continue;
        }
        let basis: [T; N] = core::array::from_fn(|i| if i == unit { T::one() } else { T::zero() });
        let permuted = components(&(lhs * from_components(basis).conjugate()));
        for (total, a) in sum.iter_mut().zip(permuted) {
            *total += balanced_product([a, b, r, s, r, s, inverse_norm_sqr]);
        }
    }
    sum
}

/// Two factors with the product `1/x` that are in range for every positive finite `x`, where `1/x`
/// itself can overflow or be subnormal.
fn reciprocal_factors<T: RealField>(x: T) -> [T; 2] {
    let epsilon = T::epsilon();
    let inverse = T::one() / epsilon;
    if x < T::one() {
        [epsilon / x, inverse]
    } else {
        [inverse / x, epsilon]
    }
}

/// The product of `factors`, in an order in which it leaves the range only if the result does.
///
/// A partial product of at least one takes the smallest factor left, and one below one the largest.
fn balanced_product<T: RealField, const N: usize>(mut factors: [T; N]) -> T {
    factors.sort_unstable_by(|a, b| a.abs().partial_cmp(&b.abs()).unwrap_or(Ordering::Equal));
    let mut rest = factors.into_iter();
    let mut product = T::one();
    while let Some(factor) = if product.abs() < T::one() {
        rest.next_back()
    } else {
        rest.next()
    } {
        product *= factor;
    }
    product
}

/// `direct`, a quotient of `lhs` by `rhs`, with every component that is not finite formed from
/// terms in range.
#[cold]
fn recover_finite_components<T, A, const N: usize>(
    direct: A,
    lhs: A,
    rhs: A,
    components: impl Fn(&A) -> [T; N],
    from_components: impl Fn([T; N]) -> A,
) -> A
where
    T: RealField,
    A: DivisionAlgebra<T> + Copy + Mul<Output = A> + Div<T, Output = A>,
{
    let dividend = components(&lhs);
    if !max_abs(dividend).is_finite() {
        return direct;
    }
    let max = max_abs(components(&rhs));
    let inverse = (rhs / max).inverse();
    // The quotient is linear in the dividend. A component that overflows on the division by `max`
    // is divided after the product with the inverse, and every other one before it.
    let overflows = |c: T| (c / max).is_infinite();
    let large = dividend.map(|c| if overflows(c) { c } else { T::zero() });
    let small = dividend.map(|c| if overflows(c) { T::zero() } else { c });

    // The partial sums can overflow where the sum does not. At a quarter of the size they do not,
    // but a subnormal component loses two digits there, so the full size goes first.
    let mut result = components(&direct);
    for shrink in [T::one(), four()] {
        let large = components(&(from_components(large) / shrink * inverse / max));
        let small = components(&(from_components(small) / max / shrink * inverse));
        for (i, c) in result.iter_mut().enumerate() {
            if !c.is_finite() {
                *c = (large[i] + small[i]) * shrink;
            }
        }
    }
    from_components(result)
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
