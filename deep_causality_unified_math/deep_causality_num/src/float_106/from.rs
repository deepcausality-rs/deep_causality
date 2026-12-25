/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::Float106;

/// The single `f64` constructor: the low component is zero.
///
/// This is the one infallible way to build a `Float106` from an `f64` value. There is no inherent
/// `from_f64`, which would shadow `FromPrimitive::from_f64`.
impl From<f64> for Float106 {
    #[inline]
    fn from(x: f64) -> Self {
        Self { hi: x, lo: 0.0 }
    }
}

impl From<f32> for Float106 {
    #[inline]
    fn from(x: f32) -> Self {
        Self::from(x as f64)
    }
}

impl From<i8> for Float106 {
    #[inline]
    fn from(x: i8) -> Self {
        Self::from(x as f64)
    }
}

impl From<i32> for Float106 {
    #[inline]
    fn from(x: i32) -> Self {
        Self::from(x as f64)
    }
}

/// Exact for every `i64`: the bits past 2⁵³ go to the low word.
impl From<i64> for Float106 {
    #[inline]
    fn from(x: i64) -> Self {
        Self::from_i128_exact(x as i128)
    }
}

impl From<u32> for Float106 {
    #[inline]
    fn from(x: u32) -> Self {
        Self::from(x as f64)
    }
}

/// Exact for every `u64`: the bits past 2⁵³ go to the low word.
impl From<u64> for Float106 {
    #[inline]
    fn from(x: u64) -> Self {
        Self::from_u128_exact(x as u128)
    }
}

impl From<Float106> for f64 {
    #[inline]
    fn from(x: Float106) -> Self {
        x.hi
    }
}

/// Rounds the whole value to the nearest `f32`.
///
/// The high word alone can sit exactly half way between two `f32` values, where the low word says
/// which of them is nearer. Replacing an even last bit of the high word by the odd neighbour on the
/// low word's side carries that through the narrowing (rounding to odd).
impl From<Float106> for f32 {
    #[inline]
    fn from(x: Float106) -> Self {
        let bits = x.hi.to_bits();
        let odd = if x.lo == 0.0 || !x.hi.is_finite() || bits & 1 == 1 {
            x.hi
        } else if (x.lo > 0.0) == (x.hi > 0.0) {
            f64::from_bits(bits + 1)
        } else {
            f64::from_bits(bits - 1)
        };
        odd as f32
    }
}
