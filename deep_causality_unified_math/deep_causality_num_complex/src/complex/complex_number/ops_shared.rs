/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::complex::scaling::{is_safe_square, max_abs};
use crate::{Complex, RealField};

impl<T: RealField> Complex<T> {
    /// Computes the squared norm (magnitude squared) of the complex number.
    #[inline]
    pub(crate) fn _norm_sqr_impl(&self) -> T {
        self.re * self.re + self.im * self.im
    }
    /// Computes the complex conjugate of the complex number.
    #[inline]
    pub(crate) fn _conjugate_impl(&self) -> Self {
        Self::new(self.re, -self.im)
    }

    /// Computes the multiplicative inverse of an element.
    ///
    /// Zero has no inverse and gives `NaN` in both components.
    #[inline]
    pub(crate) fn _inverse_impl(&self) -> Self {
        let norm_sqr = self._norm_sqr_impl();
        if is_safe_square(norm_sqr) {
            return self._conjugate_impl() * norm_sqr.inverse();
        }
        // Dividing by the largest component keeps |z|² representable. For zero it is 0/0.
        let max = max_abs([self.re, self.im]);
        let unit = *self / max;
        unit._conjugate_impl() * unit._norm_sqr_impl().inverse() / max
    }

    /// Divides by `rhs`, scaling both operands when `|rhs|²` leaves the safe range.
    #[inline]
    pub(crate) fn _div_impl(self, rhs: Self) -> Self {
        if is_safe_square(rhs._norm_sqr_impl()) {
            return self * rhs._inverse_impl();
        }
        let max = max_abs([rhs.re, rhs.im]);
        (self / max) * (rhs / max)._inverse_impl()
    }

    /// The principal arc cosine of a number in the open upper half plane.
    ///
    /// W. Kahan, "Branch Cuts for Complex Elementary Functions, or Much Ado About Nothing's Sign
    /// Bit", in *The State of the Art in Numerical Analysis* (1987), procedure `CACOS`.
    #[inline]
    pub(crate) fn _acos_impl(self) -> Self {
        let sqrt_minus = Self::new(T::one() - self.re, -self.im).sqrt();
        let sqrt_plus = Self::new(T::one() + self.re, self.im).sqrt();
        let two = T::one() + T::one();
        Self::new(
            two * sqrt_minus.re.atan2(sqrt_plus.re),
            asinh(sqrt_plus.re * sqrt_minus.im - sqrt_plus.im * sqrt_minus.re),
        )
    }
}

/// `true` for every negative number and for `-0`.
#[inline]
pub(crate) fn has_negative_sign<T: RealField>(x: T) -> bool {
    x < T::zero() || (x.is_zero() && T::one() / x < T::zero())
}

/// `ln(1 + x)` for `x ≥ 0`, without losing the digits of a small `x`.
///
/// D. Goldberg, "What Every Computer Scientist Should Know About Floating-Point Arithmetic",
/// *ACM Computing Surveys* 23(1), 1991, theorem 4.
#[inline]
pub(crate) fn ln_1p<T: RealField>(x: T) -> T {
    let u = T::one() + x;
    let d = u - T::one();
    if d.is_zero() { x } else { x * u.ln() / d }
}

/// The inverse hyperbolic sine, odd in `x` and accurate for small and for large `|x|`.
#[inline]
fn asinh<T: RealField>(x: T) -> T {
    let a = x.abs();
    let one = T::one();
    let r = if a > one {
        let inv = one / a;
        a.ln() + ln_1p((one + inv * inv).sqrt())
    } else {
        let sqr = a * a;
        ln_1p(a + sqr / (one + (one + sqr).sqrt()))
    };
    if x < T::zero() { -r } else { r }
}
