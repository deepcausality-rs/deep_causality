/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::ops::{Add, Mul, MulAssign, Neg, Sub};
use deep_causality_algebra::{
    Additive, Algebra, Annihilating, Associative, Commutative, Distributive, Module, MulSemigroup,
    Multiplicative, Ring,
};
use deep_causality_num::{One, Zero};

/// Test that semigroup traits are implemented for the real field.
#[test]
fn test_semigroup_impls() {
    fn require_mul_semigroup<T: MulSemigroup>() {}

    require_mul_semigroup::<f64>();
}

/// Cover the Module::scale and Module::scale_mut blanket-impl helpers.
#[test]
fn test_module_scale_helpers() {
    let mut x: f64 = 3.0;
    let scaled = <f64 as Module<f64>>::scale(&x, 4.0);
    assert_eq!(scaled, 12.0);
    <f64 as Module<f64>>::scale_mut(&mut x, 2.0);
    assert_eq!(x, 6.0);
}

/// Cover the Algebra::sqr default helper.
#[test]
fn test_algebra_sqr() {
    let x: f64 = 5.0;
    assert_eq!(<f64 as Algebra<f64>>::sqr(&x), 25.0);
}

// -----------------------------------------------------------------------------
// A non-commutative ring: 2x2 integer matrices, row-major. `f64` cannot show an exchanged operand
// order or a scalar action confused with the ring product; this can.
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
struct Mat2([i64; 4]);

impl Add for Mat2 {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Mat2(core::array::from_fn(|i| self.0[i] + r.0[i]))
    }
}
impl Sub for Mat2 {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        Mat2(core::array::from_fn(|i| self.0[i] - r.0[i]))
    }
}
impl Neg for Mat2 {
    type Output = Self;
    fn neg(self) -> Self {
        Mat2(self.0.map(|x| -x))
    }
}
impl Mul for Mat2 {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        let ([a, b, c, d], [e, f, g, h]) = (self.0, r.0);
        Mat2([a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h])
    }
}
impl MulAssign for Mat2 {
    fn mul_assign(&mut self, r: Self) {
        *self = *self * r;
    }
}
impl Mul<i64> for Mat2 {
    type Output = Self;
    fn mul(self, s: i64) -> Self {
        Mat2(self.0.map(|x| x * s))
    }
}
impl MulAssign<i64> for Mat2 {
    fn mul_assign(&mut self, s: i64) {
        *self = *self * s;
    }
}
impl Zero for Mat2 {
    fn zero() -> Self {
        Mat2([0; 4])
    }
    fn is_zero(&self) -> bool {
        self.0 == [0; 4]
    }
}
impl One for Mat2 {
    fn one() -> Self {
        Mat2([1, 0, 0, 1])
    }
    fn is_one(&self) -> bool {
        self.0 == [1, 0, 0, 1]
    }
}
impl Associative<Additive> for Mat2 {}
impl Commutative<Additive> for Mat2 {}
impl Associative<Multiplicative> for Mat2 {}
impl Distributive for Mat2 {}
impl Annihilating for Mat2 {}

const A: Mat2 = Mat2([1, 2, 3, 4]);
const B: Mat2 = Mat2([0, 1, -1, 5]);
const C: Mat2 = Mat2([2, -3, 7, 1]);

/// Every `Ring` law, stated through the bound alone.
fn assert_ring_laws<R: Ring + Copy + PartialEq + core::fmt::Debug>(a: R, b: R, c: R) {
    let (zero, one) = (R::zero(), R::one());
    assert_eq!((a + b) + c, a + (b + c));
    assert_eq!(a + b, b + a);
    assert_eq!(a + zero, a);
    assert_eq!(a + (-a), zero);
    assert_eq!(a - b, a + (-b));
    assert_eq!((a * b) * c, a * (b * c));
    assert_eq!(a * one, a);
    assert_eq!(one * a, a);
    assert_eq!(a * (b + c), a * b + a * c);
    assert_eq!((a + b) * c, a * c + b * c);
    assert_eq!(a * zero, zero);
    assert_eq!(zero * a, zero);
}

#[test]
fn test_ring_bound_covers_a_non_commutative_ring() {
    assert_ne!(A * B, B * A);
    assert_ring_laws(A, B, C);
    assert_ring_laws(C, A, B);
}

#[test]
fn test_sqr_is_the_ring_product_and_not_the_componentwise_one() {
    // [[1, 2], [3, 4]]² = [[7, 10], [15, 22]].
    assert_eq!(<Mat2 as Algebra<i64>>::sqr(&A), Mat2([7, 10, 15, 22]));
}

#[test]
fn test_module_axioms_over_the_scalar_ring() {
    let scale = |m: Mat2, r: i64| <Mat2 as Module<i64>>::scale(&m, r);
    let (r, s) = (3, -5);
    assert_eq!(scale(A, r), Mat2([3, 6, 9, 12]));
    assert_eq!(scale(A + B, r), scale(A, r) + scale(B, r));
    assert_eq!(scale(A, r + s), scale(A, r) + scale(A, s));
    assert_eq!(scale(A, r * s), scale(scale(A, s), r));
    assert_eq!(scale(A, 1), A);
    // The scalar action commutes with the ring product, although the ring product does not commute.
    assert_eq!(scale(A * B, r), scale(A, r) * B);
    assert_eq!(scale(A * B, r), A * scale(B, r));

    let mut m = A;
    <Mat2 as Module<i64>>::scale_mut(&mut m, r);
    assert_eq!(m, scale(A, r));
}
