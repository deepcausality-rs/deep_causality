/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use super::range::{
    balanced_product, first_in_range, is_finite_in_every_channel, is_ordinary, is_out_of_range,
    is_value_zero, reciprocal_factors, sum_in_range,
};
use crate::{Dual, Real};
use core::iter::{Product, Sum};
use core::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

// Sum
impl<T: Real> Sum for Dual<T> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new(T::zero(), T::zero()), |acc, x| acc + x)
    }
}

// Product
impl<T: Real> Product for Dual<T> {
    fn product<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new(T::one(), T::zero()), |acc, x| acc * x)
    }
}

// Add: (a+bε) + (c+dε) = (a+c) + (b+d)ε
impl<T: Real> Add for Dual<T> {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.re + rhs.re, self.du + rhs.du)
    }
}

impl<T: Real> AddAssign for Dual<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.re += rhs.re;
        self.du += rhs.du;
    }
}

// Sub: (a+bε) − (c+dε) = (a−c) + (b−d)ε
impl<T: Real> Sub for Dual<T> {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.re - rhs.re, self.du - rhs.du)
    }
}

impl<T: Real> SubAssign for Dual<T> {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.re -= rhs.re;
        self.du -= rhs.du;
    }
}

// Mul (product/chain rule): (a+bε)(c+dε) = ac + (ad+bc)ε
/// The slope is the plain sum `a·d + b·c`. It is not finite where one of the two products is above
/// the range of `T`, and `NaN` where both are with opposite signs.
impl<T: Real> Mul for Dual<T> {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(self.re * rhs.re, self.re * rhs.du + self.du * rhs.re)
    }
}

impl<T: Real> MulAssign for Dual<T> {
    #[inline]
    fn mul_assign(&mut self, rhs: Self) {
        let du = self.re * rhs.du + self.du * rhs.re;
        self.re *= rhs.re;
        self.du = du;
    }
}

// Negation: −(a+bε) = −a + (−b)ε
impl<T: Real> Neg for Dual<T> {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.re, -self.du)
    }
}

// Division (quotient rule): (a+bε)/(c+dε) = q + ((b − q·d)/c)ε with q = a/c, for invertible `c`.
// Dividing by `c` twice instead of by `c²` keeps the ε channel finite where `c²` would overflow
// or underflow. `slope_out_of_range` takes over where `q`, `q·d` or the numerator does.
//
// `Dual` deliberately implements `Div` but **not** `DivAssign`: a dual has no total
// multiplicative inverse (`ε` is a zero divisor), so it must not be lifted to
// `InvMonoid`/`Field` by their blanket impls (which require `Div` *and* `DivAssign`).
// `Div` is only well-defined when the real part of the divisor is invertible.
/// The slope of finite operands with `c ≠ 0` is infinite only where it is above the range of `T`.
/// In a nested dual this holds for the first derivatives. A second derivative can also be infinite or
/// `NaN` where a partial derivative of an intermediate product is above the range.
impl<T: Real + Div<Output = T>> Div for Dual<T> {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Self) -> Self {
        let q = self.re / rhs.re;
        let product = q * rhs.du;
        let slope = (self.du - product) / rhs.re;
        let is_exact = !is_out_of_range(q)
            && (is_ordinary(product) || is_value_zero(rhs.du) || !is_out_of_range(product))
            && is_finite_in_every_channel(slope);
        if is_exact || is_value_zero(self.re) || is_value_zero(rhs.re) {
            return Self::new(q, slope);
        }
        Self::new(q, first_in_range(slope_out_of_range(self, rhs), slope))
    }
}

/// `b/c − a·d/c²`, the slope of `(a+bε)/(c+dε)`, from products that leave the range only where a
/// term of the slope does.
#[cold]
fn slope_out_of_range<T: Real + Div<Output = T>>(lhs: Dual<T>, rhs: Dual<T>) -> T {
    let [r, s] = reciprocal_factors(rhs.re);
    let by_divisor = |k: T| -balanced_product([lhs.re, rhs.du, r, s, r, s, k]);
    let slope = lhs.du / rhs.re + by_divisor(T::one());
    if is_finite_in_every_channel(slope) {
        return slope;
    }
    // The numerator at half its size keeps every digit of `b` where the two terms cancel.
    let two = T::one() + T::one();
    let half = lhs.du / two - balanced_product([lhs.re, rhs.du, r, s, T::one() / two]);
    let slope = half / rhs.re * two;
    if is_finite_in_every_channel(slope) {
        return slope;
    }
    sum_in_range(
        |k| balanced_product([lhs.du, r, s, k]),
        by_divisor,
        || {
            let [rb, sb] = reciprocal_factors(lhs.du);
            -balanced_product([lhs.re, rhs.du, r, s, rb, sb])
        },
    )
}

// Scalar multiplication by `T` (the `Module<T>` action): (a+bε)·s = (a·s) + (b·s)ε
impl<T: Real> Mul<T> for Dual<T> {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: T) -> Self {
        Self::new(self.re * rhs, self.du * rhs)
    }
}

impl<T: Real> MulAssign<T> for Dual<T> {
    #[inline]
    fn mul_assign(&mut self, rhs: T) {
        self.re *= rhs;
        self.du *= rhs;
    }
}
