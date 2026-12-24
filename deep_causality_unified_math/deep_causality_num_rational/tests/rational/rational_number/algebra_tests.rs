/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Where ℚ sits in the algebra tower.
//!
//! Non-membership is checked at compile time: `NotReal`, `NotEuclidean` and `NotField` each have
//! one implementation for every type and a second one for the types that carry the trait, so naming
//! the method with an inferred parameter is ambiguous, and fails to compile, for those types.

use deep_causality_algebra::{
    AbelianGroup, Annihilating, Associative, Characteristic, Commutative, CommutativeRing,
    Distributive, DivisibleByIntegers, EuclideanDomain, Field, IntegralDomain, Invertible,
    Multiplicative, Real, Ring, Semiring,
};
use deep_causality_num::{One, Zero};
use deep_causality_num_rational::Rational;

fn assert_markers<T: Commutative<Multiplicative> + Associative<Multiplicative> + Distributive>() {}
fn assert_abelian<T: AbelianGroup>() {}
fn assert_annihilating<T: Annihilating>() {}
fn assert_semiring<T: Semiring>() {}
fn assert_invertible<T: Invertible>() {}
fn assert_ring<T: Ring>() {}
fn assert_commutative_ring<T: CommutativeRing>() {}
fn assert_field<T: Field>() {}

struct Member;

trait NotReal<Marker> {
    fn check() {}
}
impl<T> NotReal<()> for T {}
impl<T: Real> NotReal<Member> for T {}

trait NotEuclidean<Marker> {
    fn check() {}
}
impl<T> NotEuclidean<()> for T {}
impl<T: EuclideanDomain> NotEuclidean<Member> for T {}

trait NotField<Marker> {
    fn check() {}
}
impl<T> NotField<()> for T {}
impl<T: Field> NotField<Member> for T {}

#[test]
fn rational_is_a_field() {
    assert_markers::<Rational<i64>>();
    assert_abelian::<Rational<i64>>();
    assert_annihilating::<Rational<i64>>();
    assert_semiring::<Rational<i64>>();
    assert_invertible::<Rational<i64>>();
    assert_ring::<Rational<i64>>();
    assert_commutative_ring::<Rational<i64>>();
    assert_field::<Rational<i64>>();
}

#[test]
fn rational_is_a_field_over_every_signed_width() {
    assert_field::<Rational<i8>>();
    assert_field::<Rational<i16>>();
    assert_field::<Rational<i32>>();
    assert_field::<Rational<i64>>();
    assert_field::<Rational<i128>>();
    assert_field::<Rational<isize>>();
}

#[test]
fn rational_is_not_analytic() {
    // `Real` is the analytic axis (sqrt, exp, ln, sin), and ℚ is closed under none of them:
    // sqrt(2) is irrational.
    <Rational<i64> as NotReal<_>>::check();
}

#[test]
fn rational_is_not_a_euclidean_domain() {
    // Division with remainder is vacuous in a field, where every non-zero element divides every
    // other exactly.
    <Rational<i64> as NotEuclidean<_>>::check();
}

#[test]
fn rational_has_characteristic_zero_and_no_zero_divisors() {
    fn assert_integral_domain<T: IntegralDomain>() {}
    fn assert_divisible<T: DivisibleByIntegers>() {}
    assert_integral_domain::<Rational<i64>>();
    assert_divisible::<Rational<i64>>();
    assert_eq!(<Rational<i64> as Characteristic>::CHARACTERISTIC, 0);

    // n · 1 is n/1, never zero, so 1/n exists and n copies of it sum to one.
    let mut n_ones = Rational::<i64>::zero();
    for n in 1_i64..=100 {
        n_ones += Rational::one();
        assert_eq!((*n_ones.numer(), *n_ones.denom()), (n, 1));
        let nth = Rational::one() / n_ones;
        let total: Rational<i64> = (0..n).map(|_| nth).sum();
        assert_eq!(total, Rational::one(), "n = {n}");
    }
}

#[test]
fn the_field_axiom_that_z_cannot_satisfy() {
    // ℤ reaches CommutativeRing and stops, because integer `/` truncates: 1/5 == 0.
    // Constructing ℚ supplies the missing inverses, so ℚ earns `Invertible` where ℤ cannot.
    assert_commutative_ring::<i64>();
    <i64 as NotField<_>>::check();
    assert_invertible::<Rational<i64>>();
    assert_field::<Rational<i64>>();
}

#[test]
fn rational_is_a_semiring_because_zero_annihilates() {
    // `0 · a = a · 0 = 0` is a theorem in a ring, where the derivation cancels `0·a` by adding
    // its additive inverse. A semiring has no inverses, so the law is an axiom there and has to
    // be promised separately — which is what the `Annihilating` marker records, and what
    // `Semiring` membership then depends on.
    assert_annihilating::<Rational<i64>>();
    assert_semiring::<Rational<i64>>();
    // Every `Ring` is a `Semiring`, so the two must agree for this type.
    assert_ring::<Rational<i64>>();

    // The law itself, at the values where reduction is doing the work: 0/1 · a/b = 0/b = 0/1.
    let zero = Rational::<i64>::zero();
    for (n, d) in [(3_i64, 7_i64), (-2, 5), (1, 1), (i64::MAX, 2)] {
        let a = Rational::new(n, d);
        assert_eq!(zero * a, zero, "0 · {n}/{d}");
        assert_eq!(a * zero, zero, "{n}/{d} · 0");
    }
}
