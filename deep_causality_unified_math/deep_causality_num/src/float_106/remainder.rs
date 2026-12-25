/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The remainder of two `Float106` values of any size.
//!
//! `a − n·b` is exact for an integer `n`: every term is a whole multiple of the smallest positive
//! `f64`, so no rounding error of a product falls below the range. The reduction keeps the exact
//! value as an expansion, a sum of `f64` terms that do not overlap (Shewchuk, "Adaptive Precision
//! Floating-Point Arithmetic and Fast Robust Geometric Predicates", Discrete & Computational
//! Geometry 18, 1997), and rounds once, at the end.

use crate::Float;
use crate::float_106::{Float106, two_prod, two_sum};

/// `2⁶⁰⁰`
const STEP: f64 = f64::from_bits((1023 + 600) << 52);
/// `2¹⁰²³`
const LARGE: f64 = f64::from_bits((1023 + 1023) << 52);

/// The remainder `a − ⌊a/b⌋·b` for finite `a ≥ b > 0`.
#[inline]
pub(super) fn remainder(a: Float106, b: Float106) -> Float106 {
    match remainder_by_one_quotient(a, b) {
        Some(r) => r,
        None => remainder_by_expansion(a, b),
    }
}

/// The remainder from a quotient that fits one `f64`, or `None` where the error bound does not show
/// that the result carries all digits and lies in `[0, b)`.
#[inline]
fn remainder_by_one_quotient(a: Float106, b: Float106) -> Option<Float106> {
    /// `2⁵³`
    const INTEGERS_ONLY: f64 = (1u64 << 53) as f64;
    /// `2⁻⁵⁰`
    const CANCELLED: f64 = f64::from_bits((1023 - 50) << 52);
    const BELOW_ONE: f64 = 1.0 - 4.0 * f64::EPSILON;

    let q = a.hi / b.hi;
    if q >= INTEGERS_ONLY || a.hi >= LARGE {
        return None;
    }
    let n = Float::trunc(q);
    let (p1, e1) = two_prod(n, b.hi);
    let (p2, e2) = two_prod(n, b.lo);
    // `p1` is within a factor of two of `a.hi`, so the difference is exact.
    let (s1, t1) = two_sum(a.lo, -e1);
    let (s2, t2) = two_sum(s1, -p2);
    let (hi, lo) = two_sum(a.hi - p1, s2);
    // Below 2⁻¹⁰⁴ a, so its rounding error is below 2⁻¹⁵⁷ a. It is zero where the rest is exact.
    let tail = t1 + t2 - e2;
    let is_exact = t1 == 0.0 && t2 == 0.0 && e2 == 0.0;
    let has_all_digits = hi >= a.hi * CANCELLED || (is_exact && hi >= 0.0);
    if n >= 1.0 && has_all_digits && hi < b.hi * BELOW_ONE {
        Some(Float106::new(hi, lo + tail))
    } else {
        None
    }
}

/// The remainder by long division, about fifty bits of the quotient at a time.
#[cold]
fn remainder_by_expansion(a: Float106, b: Float106) -> Float106 {
    let mut r = Expansion::new(a);
    loop {
        // A multiple of `b` by a power of two, where the quotient by `b` itself overflows.
        let mut divisor = b;
        let mut q = r.leading() / divisor.hi;
        while q.is_infinite() {
            divisor = Float106::from_raw(divisor.hi * STEP, divisor.lo * STEP);
            q = r.leading() / divisor.hi;
        }
        // Half the quotient keeps the product in range in the last binade.
        let is_large = r.leading().abs() >= LARGE && q.abs() >= 2.0;
        let n = Float::trunc(if is_large { q * 0.5 } else { q });
        if n == 0.0 {
            break;
        }
        r.subtract_multiple(n, divisor);
    }
    // The quotients are rounded, so `r` lies within a rounding error of `(−b, b)`.
    while r.leading() >= 0.0 {
        r.subtract_multiple(1.0, b);
    }
    while r.leading() < 0.0 {
        r.subtract_multiple(-1.0, b);
    }
    r.round()
}

/// An exact sum of `f64` terms that do not overlap, in order of increasing size and without zeros.
struct Expansion {
    terms: [f64; Expansion::CAPACITY],
    len: usize,
}

impl Expansion {
    /// Compressed terms lie at least 53 bits apart, so 40 of them span the 2098 bits of the `f64`
    /// range. Subtracting a multiple adds four before the next compression.
    const CAPACITY: usize = 48;

    fn new(x: Float106) -> Self {
        let mut expansion = Self {
            terms: [0.0; Self::CAPACITY],
            len: 0,
        };
        expansion.add(x.lo);
        expansion.add(x.hi);
        expansion
    }

    /// The largest term. After a compression it is the value rounded to about one ulp, and it always
    /// has the sign of the value.
    fn leading(&self) -> f64 {
        if self.len == 0 {
            0.0
        } else {
            self.terms[self.len - 1]
        }
    }

    /// Adds `x` exactly.
    fn add(&mut self, x: f64) {
        let mut carry = x;
        let mut len = 0;
        for i in 0..self.len {
            let (sum, error) = two_sum(carry, self.terms[i]);
            if error != 0.0 {
                self.terms[len] = error;
                len += 1;
            }
            carry = sum;
        }
        if carry != 0.0 {
            self.terms[len] = carry;
            len += 1;
        }
        self.len = len;
    }

    /// Subtracts `n · x` exactly, for an integer `n` with a product in range.
    fn subtract_multiple(&mut self, n: f64, x: Float106) {
        let (p1, e1) = two_prod(n, x.hi);
        let (p2, e2) = two_prod(n, x.lo);
        for term in [p1, e1, p2, e2] {
            self.add(-term);
        }
        self.compress();
    }

    /// Moves the value into as few terms as possible.
    fn compress(&mut self) {
        let Some(last) = self.len.checked_sub(1) else {
            return;
        };
        let mut bottom = last;
        let mut carry = self.terms[last];
        for i in (0..last).rev() {
            let (sum, error) = two_sum(carry, self.terms[i]);
            if error == 0.0 {
                carry = sum;
            } else {
                self.terms[bottom] = sum;
                bottom -= 1;
                carry = error;
            }
        }
        let mut len = 0;
        for i in bottom + 1..=last {
            let (sum, error) = two_sum(self.terms[i], carry);
            if error != 0.0 {
                self.terms[len] = error;
                len += 1;
            }
            carry = sum;
        }
        self.terms[len] = carry;
        self.len = len + 1;
    }

    /// The value, rounded to a `Float106`.
    fn round(&self) -> Float106 {
        let term = |back: usize| match self.len.checked_sub(back) {
            Some(i) => self.terms[i],
            None => 0.0,
        };
        Float106::new(term(1), term(2) + term(3))
    }
}
