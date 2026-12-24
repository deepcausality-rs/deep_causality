/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::ops::{Add, Mul, Neg, Sub};
use deep_causality_algebra::iso::witness::iso::Iso;
use deep_causality_algebra::iso::witness::test_support::{
    assert_witness_iso_round_trip, assert_witness_ring_iso_laws,
};
use deep_causality_algebra::iso::witness::{GroupIso, RingIso};
use deep_causality_algebra::{
    Additive, Annihilating, Associative, Bijective, Commutative, Distributive, Hom, Injective,
    IsoBackward, IsoForward, Isomorphism, Multiplicative, RingHom, Surjective,
};
use deep_causality_num::{One, Zero};

/// A witness for the automorphism of ℤ/2⁶⁴ given by negation — its own inverse.
struct NegateWitness;
impl Iso<i64, i64> for NegateWitness {
    fn to_target(s: i64) -> i64 {
        s.wrapping_neg()
    }
    fn to_source(t: i64) -> i64 {
        t.wrapping_neg()
    }
}

/// A witness with different ends: i32 ≅ u32 by two's complement, a bijection of the 2^32 patterns.
struct TwosComplement;
impl Iso<i32, u32> for TwosComplement {
    fn to_target(s: i32) -> u32 {
        s.cast_unsigned()
    }
    fn to_source(t: u32) -> i32 {
        t.cast_signed()
    }
}

/// A witness whose two directions have the same type and are different maps: translation of ℤ/2⁶⁴.
struct Shift;
impl Iso<i64, i64> for Shift {
    fn to_target(s: i64) -> i64 {
        s.wrapping_add(3)
    }
    fn to_source(t: i64) -> i64 {
        t.wrapping_sub(3)
    }
}

fn assert_bijective<H: Bijective>() {}
fn assert_injective<H: Injective>() {}
fn assert_surjective<H: Surjective>() {}

#[test]
fn test_forward_view_is_a_hom() {
    let f = IsoForward::<NegateWitness, i64, i64>::new();
    assert_eq!(f.apply(7), -7);
    assert_eq!(f.apply(-3), 3);
}

#[test]
fn test_backward_view_is_a_hom() {
    let b = IsoBackward::<NegateWitness, i64, i64>::new();
    assert_eq!(b.apply(7), -7);
    // `to_source`, not `to_target`.
    assert_eq!(IsoBackward::<Shift, i64, i64>::new().apply(7), 4);
}

#[test]
fn test_iso_views_are_bijective() {
    assert_bijective::<IsoForward<NegateWitness, i64, i64>>();
    assert_bijective::<IsoBackward<NegateWitness, i64, i64>>();
    assert_injective::<IsoForward<NegateWitness, i64, i64>>();
    assert_surjective::<IsoForward<NegateWitness, i64, i64>>();
}

#[test]
fn test_ends_are_named_and_swap_in_the_inverse() {
    // The forward view goes i32 -> u32; its inverse goes u32 -> i32.
    let f = IsoForward::<TwosComplement, i32, u32>::new();
    assert_eq!(f.apply(-1_i32), u32::MAX);

    let inv = f.inverse();
    assert_eq!(inv.apply(u32::MAX), -1_i32);
}

#[test]
fn test_round_trip_through_the_inverse_is_the_identity() {
    let f = IsoForward::<Shift, i64, i64>::new();
    let inv = f.inverse();
    for x in [i64::MIN, -9, 0, 1, 42, i64::MAX] {
        assert_eq!(inv.apply(f.apply(x)), x);
        assert_eq!(f.apply(inv.apply(x)), x);
    }
    // The two directions are different maps, so the round trip is not one map applied twice.
    assert_eq!(f.apply(0), 3);
    assert_eq!(inv.apply(0), -3);

    let f = IsoForward::<TwosComplement, i32, u32>::new();
    for x in [i32::MIN, -1, 0, 1, i32::MAX] {
        assert_eq!(f.inverse().apply(f.apply(x)), x);
    }
}

#[test]
fn test_inverse_of_the_inverse_is_the_original_direction() {
    let f = IsoForward::<Shift, i64, i64>::new();
    let back = f.inverse();
    let fwd_again = back.inverse();
    assert_eq!(fwd_again, f);
    assert_eq!(fwd_again.apply(11), 14);
}

#[test]
fn test_new_and_default_agree() {
    assert_eq!(
        IsoForward::<NegateWitness, i64, i64>::new(),
        IsoForward::<NegateWitness, i64, i64>::default()
    );
    assert_eq!(
        IsoBackward::<NegateWitness, i64, i64>::new(),
        IsoBackward::<NegateWitness, i64, i64>::default()
    );
}

#[test]
fn test_compile_time_assertion_helper() {
    deep_causality_algebra::hom::iso_bridge::assert_iso_is_bijective_hom::<NegateWitness, i64, i64>(
    );
}

// ---------------------------------------------------------------------------
// The hand-written marker impls. They exist so a view does not demand `Debug`,
// `Default` or `Eq` of its phantom parameters — `NegateWitness` implements none
// of them, so these tests do not compile with derived impls.
// ---------------------------------------------------------------------------

#[test]
fn test_debug_does_not_require_the_witness_to_be_debug() {
    let f = IsoForward::<NegateWitness, i64, i64>::new();
    let b = IsoBackward::<NegateWitness, i64, i64>::new();
    assert_eq!(format!("{f:?}"), "IsoForward");
    assert_eq!(format!("{b:?}"), "IsoBackward");
}

#[test]
fn test_clone_and_copy() {
    let f = IsoForward::<NegateWitness, i64, i64>::new();
    #[allow(clippy::clone_on_copy)]
    let cloned = f.clone();
    let copied = f;
    assert_eq!(cloned.apply(4), -4);
    assert_eq!(copied.apply(4), -4);
    // the original is still usable, so it really is `Copy`
    assert_eq!(f.apply(4), -4);

    let b = IsoBackward::<NegateWitness, i64, i64>::new();
    #[allow(clippy::clone_on_copy)]
    let b_cloned = b.clone();
    assert_eq!(b_cloned.apply(4), -4);
    assert_eq!(b.apply(4), -4);
}

#[test]
fn test_equality_is_trivial_for_a_zero_sized_view() {
    // Two views of the same witness carry no data, so they are equal.
    assert_eq!(
        IsoForward::<NegateWitness, i64, i64>::new(),
        IsoForward::<NegateWitness, i64, i64>::new()
    );
    assert_eq!(
        IsoBackward::<NegateWitness, i64, i64>::new(),
        IsoBackward::<NegateWitness, i64, i64>::new()
    );
}

// ---------------------------------------------------------------------------
// Ring isomorphisms. The witness is conjugation on ℤ[√2], a + b√2 ↦ a − b√2: the
// only ring automorphism of ℤ[√2] besides the identity.
// ---------------------------------------------------------------------------

/// `a + b√2` with integer coefficients.
#[derive(Clone, Copy, PartialEq, Debug)]
struct ZSqrt2(i64, i64);

impl Add for ZSqrt2 {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        ZSqrt2(self.0 + r.0, self.1 + r.1)
    }
}
impl Sub for ZSqrt2 {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        ZSqrt2(self.0 - r.0, self.1 - r.1)
    }
}
impl Neg for ZSqrt2 {
    type Output = Self;
    fn neg(self) -> Self {
        ZSqrt2(-self.0, -self.1)
    }
}
impl Mul for ZSqrt2 {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        ZSqrt2(self.0 * r.0 + 2 * self.1 * r.1, self.0 * r.1 + self.1 * r.0)
    }
}
impl Zero for ZSqrt2 {
    fn zero() -> Self {
        ZSqrt2(0, 0)
    }
    fn is_zero(&self) -> bool {
        *self == Self::zero()
    }
}
impl One for ZSqrt2 {
    fn one() -> Self {
        ZSqrt2(1, 0)
    }
    fn is_one(&self) -> bool {
        *self == Self::one()
    }
}
impl Associative<Additive> for ZSqrt2 {}
impl Commutative<Additive> for ZSqrt2 {}
impl Associative<Multiplicative> for ZSqrt2 {}
impl Distributive for ZSqrt2 {}
impl Annihilating for ZSqrt2 {}

struct Conjugation;
impl Iso<ZSqrt2, ZSqrt2> for Conjugation {
    fn to_target(s: ZSqrt2) -> ZSqrt2 {
        ZSqrt2(s.0, -s.1)
    }
    fn to_source(t: ZSqrt2) -> ZSqrt2 {
        ZSqrt2(t.0, -t.1)
    }
}
impl GroupIso<ZSqrt2, ZSqrt2> for Conjugation {}
impl RingIso<ZSqrt2, ZSqrt2> for Conjugation {}

#[test]
fn test_both_views_of_a_ring_isomorphism_are_ring_homs() {
    fn assert_laws<H>(h: &H, a: ZSqrt2, b: ZSqrt2)
    where
        H: RingHom<Domain = ZSqrt2, Codomain = ZSqrt2>,
    {
        assert_eq!(h.apply(a + b), h.apply(a) + h.apply(b));
        assert_eq!(h.apply(a * b), h.apply(a) * h.apply(b));
        assert_eq!(h.apply(ZSqrt2::one()), ZSqrt2::one());
    }
    let (a, b) = (ZSqrt2(3, 5), ZSqrt2(-2, 7));
    let f = IsoForward::<Conjugation, ZSqrt2, ZSqrt2>::new();
    assert_eq!(f.apply(a), ZSqrt2(3, -5));
    assert_laws(&f, a, b);
    assert_laws(&f.inverse(), a, b);
}

#[test]
fn test_law_helpers_accept_an_isomorphism_that_is_not_the_identity() {
    let (a, b) = (ZSqrt2(3, 5), ZSqrt2(-2, 7));
    assert_witness_iso_round_trip::<Conjugation, ZSqrt2, ZSqrt2>(a, b);
    assert_witness_ring_iso_laws::<Conjugation, ZSqrt2, ZSqrt2>(a, b);
}
