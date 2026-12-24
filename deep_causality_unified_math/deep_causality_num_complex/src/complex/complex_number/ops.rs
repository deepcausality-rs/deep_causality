/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::complex::complex_number::ops_shared::{has_negative_sign, ln_1p};
use crate::complex::scaling::{euclidean_norm, four, is_safe_square, max_abs};
use crate::{Complex, One, RealField, Zero};

impl<T: RealField> Complex<T> {
    /// Computes the norm (magnitude or absolute value) of the complex number.
    ///
    /// The result is finite and non-zero whenever `|z|` is representable, also where `|z|²` is not.
    #[inline]
    pub fn norm(&self) -> T {
        euclidean_norm([self.re, self.im])
    }

    /// Computes the argument (phase angle) of the complex number in radians.
    #[inline]
    pub fn arg(&self) -> T {
        self.im.atan2(self.re)
    }

    /// Raises to an integer power.
    ///
    /// `z.powi(0)` is one for every `z`. A negative power of zero is `NaN`.
    #[inline]
    pub fn powi(&self, n: i32) -> Self {
        // Inverting the base keeps a small result representable where `z^|n|` overflows.
        let mut base = if n < 0 { self._inverse_impl() } else { *self };
        let mut res = Self::one();
        let mut n_abs = n.unsigned_abs();

        while n_abs > 0 {
            if n_abs % 2 == 1 {
                res *= base;
            }
            base = base * base;
            n_abs /= 2;
        }
        res
    }

    /// Raises a to a real (scalar) power.
    #[inline]
    pub fn powf(&self, n: T) -> Self {
        // (r * (cos(t) + i*sin(t)))^n = r^n * (cos(n*t) + i*sin(n*t))
        let r_pow_n = self.norm().powf(n);
        let n_theta = self.arg() * n;
        Self::new(r_pow_n * n_theta.cos(), r_pow_n * n_theta.sin())
    }

    /// Raises to a complex power.
    ///
    /// `z.powc(0)` is one for every `z`.
    #[inline]
    pub fn powc(&self, n: Self) -> Self {
        if n.is_zero() {
            return Self::one();
        }
        // z^w = exp(w * ln(z))
        (n * self.ln()).exp()
    }

    /// Computes the principal square root of a complex number.
    ///
    /// The branch cut is the negative real axis. The sign of the imaginary part selects the side,
    /// the sign of a zero included, so `conj(z).sqrt() == conj(z.sqrt())` for every `z`. Infinite
    /// components follow `csqrt` in C99, annex G.6.4.2.
    #[inline]
    pub fn sqrt(self) -> Self {
        if self.is_zero() {
            return Self::new(T::zero(), self.im);
        }
        if is_safe_square(self._norm_sqr_impl()) {
            return self.sqrt_in_safe_range();
        }
        if self.im.is_infinite() {
            return Self::new(self.im.abs(), self.im);
        }
        if self.re.is_infinite() {
            // ±0 for a finite imaginary part, NaN for NaN.
            let small = self.im / self.re.abs();
            if self.re > T::zero() {
                return Self::new(self.re, small);
            }
            let large = if has_negative_sign(self.im) {
                self.re
            } else {
                -self.re
            };
            return Self::new(small.abs(), large);
        }
        let max = max_abs([self.re, self.im]);
        (self / max).sqrt_in_safe_range() * max.sqrt()
    }

    /// The square root for a `|z|²` that neither overflows nor underflows.
    ///
    /// The larger component of the root comes from a sum of non-negative terms and the smaller one
    /// from `2 · re(w) · im(w) = im(z)`, so neither is a difference of nearly equal numbers.
    #[inline]
    fn sqrt_in_safe_range(self) -> Self {
        let two = T::one() + T::one();
        let large = ((self.norm() + self.re.abs()) / two).sqrt();
        let small = self.im.abs() / (two * large);
        let (re, im) = if self.re < T::zero() {
            (small, large)
        } else {
            (large, small)
        };
        Self::new(re, if has_negative_sign(self.im) { -im } else { im })
    }

    /// Computes `e^(self)`, where `e` is the base of the natural logarithm.
    #[inline]
    pub fn exp(self) -> Self {
        // e^(a + bi) = e^a * (cos(b) + i * sin(b))
        let exp_re = self.re.exp();
        let grow = |t: T| growth_product(exp_re, self.re, T::one(), t);
        Self::new(grow(self.im.cos()), grow(self.im.sin()))
    }

    /// Computes the natural logarithm of a complex number.
    #[inline]
    pub fn ln(self) -> Self {
        // ln(z) = ln(|z|) + i * arg(z)
        let (a, b) = (self.re.abs(), self.im.abs());
        let (max, min) = if a > b { (a, b) } else { (b, a) };
        let ratio = min / max;
        let ln_norm = if ratio.is_finite() {
            // Keeps the digits that |z| itself rounds away near one, and cannot overflow.
            let half = T::one() / (T::one() + T::one());
            max.ln() + ln_1p(ratio * ratio) * half
        } else {
            self.norm().ln()
        };
        Self::new(ln_norm, self.arg())
    }

    /// Computes the sine of a complex number.
    #[inline]
    pub fn sin(self) -> Self {
        Self::new(
            cosh_product(self.im, self.re.sin()),
            sinh_product(self.im, self.re.cos()),
        )
    }

    /// Computes the cosine of a complex number.
    #[inline]
    pub fn cos(self) -> Self {
        Self::new(
            cosh_product(self.im, self.re.cos()),
            sinh_product(self.im, -self.re.sin()),
        )
    }

    /// Computes the tangent of a complex number.
    #[inline]
    pub fn tan(self) -> Self {
        // tan(z) = -i * tanh(i * z)
        let t = Self::new(-self.im, self.re).tanh();
        Self::new(t.im, -t.re)
    }

    /// Computes the hyperbolic sine of a complex number.
    #[inline]
    pub fn sinh(self) -> Self {
        Self::new(
            sinh_product(self.re, self.im.cos()),
            cosh_product(self.re, self.im.sin()),
        )
    }

    /// Computes the hyperbolic cosine of a complex number.
    #[inline]
    pub fn cosh(self) -> Self {
        Self::new(
            cosh_product(self.re, self.im.cos()),
            sinh_product(self.re, self.im.sin()),
        )
    }

    /// Computes the hyperbolic tangent of a complex number.
    #[inline]
    pub fn tanh(self) -> Self {
        // sinh(a + bi) / cosh(a + bi) with numerator and denominator divided by cosh²(a):
        //   (tanh(a) + i sin(b) cos(b) sech²(a)) / (tanh²(a) + cos²(b) sech²(a))
        // Every term stays bounded, and the denominator is a sum of squares.
        let tanh = self.re.tanh();
        let sech = T::one() / self.re.cosh();
        let (sin, cos) = (self.im.sin(), self.im.cos());
        let cos_sech = cos * sech;
        let denominator = tanh * tanh + cos_sech * cos_sech;
        Self::new(tanh / denominator, sin * sech * cos_sech / denominator)
    }
}

/// `cosh(x) * t`.
#[inline]
fn cosh_product<T: RealField>(x: T, t: T) -> T {
    let half = T::one() / (T::one() + T::one());
    growth_product(x.cosh(), x, half, t)
}

/// `sinh(x) * t`.
#[inline]
fn sinh_product<T: RealField>(x: T, t: T) -> T {
    let half = T::one() / (T::one() + T::one());
    let weight = if x < T::zero() { -half } else { half };
    growth_product(x.sinh(), x, weight, t)
}

/// `growth * t`, where `growth` equals `weight * e^|x|` once it overflows.
///
/// A trigonometric factor can pull the product back into range, and an exact zero annihilates it.
#[inline]
fn growth_product<T: RealField>(growth: T, x: T, weight: T, t: T) -> T {
    if !growth.is_infinite() {
        return growth * t;
    }
    if t.is_zero() {
        return weight * t;
    }
    let root = (x.abs() / (T::one() + T::one())).exp();
    if root.is_infinite() {
        // A subnormal `t` offsets an exponent whose half overflows as well.
        let root = (x.abs() / four()).exp();
        return t * root * weight * root * root * root;
    }
    root * weight * t * root
}
