/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::Real;
use core::cmp::Ordering;
use core::ops::Div;

/// `true` if the value of `x` is zero, whatever slopes a nested dual carries beside it.
///
/// Rounding to an integer drops every slope, and rounding up leaves no other value at zero.
#[inline]
pub(super) fn is_value_zero<T: Real>(x: T) -> bool {
    x.abs().ceil().is_zero()
}

/// `true` for a size in `[ε², ε⁻²]`, which lies well inside the range of every scalar.
#[inline]
pub(super) fn is_ordinary<T: Real>(x: T) -> bool {
    let low = T::epsilon() * T::epsilon();
    let size = x.abs();
    size > low && size * low < T::one()
}

/// `true` for an infinity, for zero and for a value too small to carry all digits of the type.
///
/// The slopes of a nested dual do not count.
#[inline]
pub(super) fn is_out_of_range<T: Real>(x: T) -> bool {
    !is_ordinary(x) && absorbs_epsilon(x)
}

/// One part in `1/ε` moves every value that carries all digits of the type to a neighbour.
#[cold]
fn absorbs_epsilon<T: Real>(x: T) -> bool {
    x.is_infinite() || is_value_zero(x + x * T::epsilon() - x)
}

/// Two factors with the product `1/x` that are in range for every finite `x` except zero, where
/// `1/x` itself can overflow or be subnormal.
pub(super) fn reciprocal_factors<T: Real + Div<Output = T>>(x: T) -> [T; 2] {
    let epsilon = T::epsilon();
    let inverse = T::one() / epsilon;
    if x.abs() < T::one() {
        [epsilon / x, inverse]
    } else {
        [inverse / x, epsilon]
    }
}

/// The product of `factors`, in an order in which it leaves the range only if the result does.
///
/// A partial product of at least one takes the smallest factor left, and one below one the largest.
pub(super) fn balanced_product<T: Real, const N: usize>(mut factors: [T; N]) -> T {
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

/// `true` if no channel of `x`, the slopes of a nested dual included, is infinite or `NaN`.
#[inline]
pub(super) fn is_finite_in_every_channel<T: Real>(x: T) -> bool {
    (x * T::zero()).is_zero()
}

/// `true` if a channel of `x`, the slopes of a nested dual included, is `NaN`.
fn has_nan<T: Real>(x: T) -> bool {
    let is_equal = |other: T| x == other;
    !is_equal(x)
}

/// `rescued`, a slope from products in range, or the slope `plain` of the direct formula.
///
/// The slope of a nested dual has slopes of its own, and those of a partial product can leave the
/// range where the result does not. `plain` replaces a `rescued` slope that is not finite in such a
/// channel, if both have the same value to `16 ε` and `plain` is finite in every channel or infinite
/// where `rescued` is `NaN`, or if both have the same infinite value.
#[cold]
pub(super) fn first_in_range<T: Real>(rescued: T, plain: T) -> T {
    if is_finite_in_every_channel(rescued) {
        return rescued;
    }
    let is_plain_usable = if rescued.is_infinite() {
        plain.is_infinite() && (plain < T::zero()) == (rescued < T::zero())
    } else {
        let two = T::one() + T::one();
        let tolerance = two * two * two * two * T::epsilon();
        let is_better = is_finite_in_every_channel(plain) || (has_nan(rescued) && !has_nan(plain));
        is_better && (plain - rescued).abs() <= tolerance * rescued.abs()
    };
    if is_plain_usable { plain } else { rescued }
}

/// `first + second` for two products that can leave the range where their sum does not.
///
/// `first(k)` and `second(k)` give the products multiplied by `k`, and `ratio` is `second / first`.
/// A sum above the range is infinite, with its sign.
#[cold]
pub(super) fn sum_in_range<T: Real + Div<Output = T>>(
    first: impl Fn(T) -> T,
    second: impl Fn(T) -> T,
    ratio: impl FnOnce() -> T,
) -> T {
    let one = T::one();
    let (a, b) = (first(one), second(one));
    let sum = a + b;
    if is_finite_in_every_channel(sum) || is_value_zero(a) || is_value_zero(b) {
        return sum;
    }
    // The larger product times one plus the ratio of the smaller one to it. Two infinite seeds have no
    // ratio.
    let ratio = ratio();
    let is_second_larger = ratio.abs() > one;
    let larger = |k: T| {
        if is_second_larger {
            second(k)
        } else {
            first(k)
        }
    };
    let rest = one + if is_second_larger { one / ratio } else { ratio };
    let rescued = larger(rest);
    let is_value_lost = sum.is_nan() || (sum.is_infinite() && !rescued.is_infinite());
    if is_finite_in_every_channel(rescued) || (is_value_lost && !rescued.is_nan()) {
        rescued
    } else {
        sum
    }
}
