/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};
use deep_causality_algebra::ConjugateScalar;
use deep_causality_num::{Float106, FromPrimitive, One, Zero};

fn assert_conjugate_scalar<T: ConjugateScalar>() {}

#[test]
fn test_real_families_are_conjugate_scalars() {
    // The real fields all satisfy the one bridge bound. `Dual` and `Complex` are covered by the
    // conjugate-scalar tests in their own crates.
    assert_conjugate_scalar::<f32>();
    assert_conjugate_scalar::<f64>();
    assert_conjugate_scalar::<Float106>();
}

#[test]
fn test_real_semantics() {
    // Conjugation is the identity and the modulus is `x²`.
    assert_eq!(ConjugateScalar::conjugate(&-3.0f64), -3.0);
    assert_eq!((-3.0f64).modulus_squared(), 9.0);
    // The modulus drops the sign that the real part keeps.
    assert_eq!((-3.0f64).modulus(), 3.0);
    assert_eq!((-3.0f64).real_part(), -3.0);
    assert_eq!(<f64 as ConjugateScalar>::from_real(-2.5), -2.5);
}

/// The real override does not go through the square, which overflows at one end of the range and
/// underflows at the other.
#[test]
fn test_real_modulus_survives_where_its_square_does_not() {
    assert_eq!(ConjugateScalar::modulus(&-1e308_f64), 1e308);
    assert!(ConjugateScalar::modulus_squared(&-1e308_f64).is_infinite());
    assert_eq!(ConjugateScalar::modulus(&-1e-200_f64), 1e-200);
    assert_eq!(ConjugateScalar::modulus_squared(&-1e-200_f64), 0.0);
}

/// Nothing passes through `f64`: 2^-60 is below the last bit of `1.0_f64` and survives in the low
/// half.
#[test]
fn test_float106_keeps_its_low_half() {
    let tiny = f64::powi(2.0, -60);
    let x = Float106::from_raw(-1.0, -tiny);
    assert_eq!(ConjugateScalar::conjugate(&x), x);
    assert_eq!(ConjugateScalar::real_part(&x), x);
    assert_eq!(<Float106 as ConjugateScalar>::from_real(x), x);
    assert_eq!(ConjugateScalar::modulus(&x), Float106::from_raw(1.0, tiny));
    // (1 + t)² = 1 + 2t + t², where t² = 2^-120 lies below the 106-bit significand.
    assert_eq!(
        ConjugateScalar::modulus_squared(&x),
        Float106::from_raw(1.0, 2.0 * tiny)
    );
}

// -----------------------------------------------------------------------------
// The default `modulus`, on a scalar that does not override it.
// -----------------------------------------------------------------------------

/// A minimal complex scalar: the smallest carrier whose conjugation is not the identity.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Cplx {
    re: f64,
    im: f64,
}

const fn c(re: f64, im: f64) -> Cplx {
    Cplx { re, im }
}

impl Add for Cplx {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        c(self.re + r.re, self.im + r.im)
    }
}
impl Sub for Cplx {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        c(self.re - r.re, self.im - r.im)
    }
}
impl Mul for Cplx {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        c(
            self.re * r.re - self.im * r.im,
            self.re * r.im + self.im * r.re,
        )
    }
}
impl Div for Cplx {
    type Output = Self;
    fn div(self, r: Self) -> Self {
        let n = r.re * r.re + r.im * r.im;
        let p = self * c(r.re, -r.im);
        c(p.re / n, p.im / n)
    }
}
impl Neg for Cplx {
    type Output = Self;
    fn neg(self) -> Self {
        c(-self.re, -self.im)
    }
}
impl AddAssign for Cplx {
    fn add_assign(&mut self, r: Self) {
        *self = *self + r;
    }
}
impl SubAssign for Cplx {
    fn sub_assign(&mut self, r: Self) {
        *self = *self - r;
    }
}
impl MulAssign for Cplx {
    fn mul_assign(&mut self, r: Self) {
        *self = *self * r;
    }
}
impl Zero for Cplx {
    fn zero() -> Self {
        c(0.0, 0.0)
    }
    fn is_zero(&self) -> bool {
        *self == Self::zero()
    }
}
impl One for Cplx {
    fn one() -> Self {
        c(1.0, 0.0)
    }
    fn is_one(&self) -> bool {
        *self == Self::one()
    }
}
/// Every conversion lands on the real axis, by the conversion `f64` already has.
macro_rules! from_primitive_via_f64 {
    ($($name:ident: $t:ty),* $(,)?) => {
        impl FromPrimitive for Cplx {
            $(fn $name(n: $t) -> Option<Self> {
                <f64 as FromPrimitive>::$name(n).map(Self::from_real)
            })*
        }
    };
}
from_primitive_via_f64!(
    from_i8: i8, from_i16: i16, from_i32: i32, from_i64: i64, from_i128: i128, from_isize: isize,
    from_u8: u8, from_u16: u16, from_u32: u32, from_u64: u64, from_u128: u128, from_usize: usize,
    from_f32: f32, from_f64: f64,
);
impl ConjugateScalar for Cplx {
    type Real = f64;
    fn conjugate(&self) -> Self {
        c(self.re, -self.im)
    }
    fn modulus_squared(&self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    fn real_part(&self) -> f64 {
        self.re
    }
    fn from_real(re: f64) -> Self {
        c(re, 0.0)
    }
}

#[test]
fn test_default_modulus_is_the_root_of_the_squared_modulus() {
    // Pythagorean triples: the root is exact.
    assert_eq!(c(3.0, -4.0).modulus(), 5.0);
    assert_eq!(c(-5.0, 12.0).modulus(), 13.0);
}

#[test]
fn test_a_kernel_bounded_on_the_trait_needs_the_conjugate() {
    // ⟨x, y⟩ = Σ conj(x)·y. Without the conjugate ⟨x, x⟩ is not the squared norm, which is what
    // a real carrier cannot show.
    fn inner<T: ConjugateScalar>(x: &[T], y: &[T]) -> T {
        x.iter()
            .zip(y)
            .fold(T::zero(), |acc, (a, b)| acc + a.conjugate() * *b)
    }
    let x = [c(1.0, 2.0), c(0.0, -3.0)];
    let y = [c(4.0, -1.0), c(2.0, 5.0)];
    // |1 + 2i|² + |3i|² = 14.
    assert_eq!(inner(&x, &x), Cplx::from_real(14.0));
    // Conjugate symmetry: ⟨y, x⟩ = conj ⟨x, y⟩, with (1 − 2i)(4 − i) + 3i(2 + 5i) = −13 − 3i.
    assert_eq!(inner(&x, &y), c(-13.0, -3.0));
    assert_eq!(inner(&y, &x), inner(&x, &y).conjugate());
    // The same kernel on a real carrier.
    assert_eq!(inner(&[1.0_f64, -2.0], &[3.0, 5.0]), -7.0);
}
