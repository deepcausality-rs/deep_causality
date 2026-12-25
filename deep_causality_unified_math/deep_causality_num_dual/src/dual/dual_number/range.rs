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
