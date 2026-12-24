/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{Bijective, Hom, Injective, Surjective};
use deep_causality_num::Gf2;

/// Injective and not surjective: doubling on ℤ misses every odd number.
struct Double;
impl Hom for Double {
    type Domain = i64;
    type Codomain = i64;
    fn apply(&self, x: i64) -> i64 {
        x * 2
    }
}
impl Injective for Double {}

/// Surjective and not injective: `n ↦ n mod 2` hits both elements of 𝔽₂ and collapses infinitely
/// many integers onto each.
struct Parity;
impl Hom for Parity {
    type Domain = i64;
    type Codomain = Gf2;
    fn apply(&self, x: i64) -> Gf2 {
        Gf2::from(x.rem_euclid(2) == 1)
    }
}
impl Surjective for Parity {}

/// Both: negation on ℤ.
struct Negate;
impl Hom for Negate {
    type Domain = i64;
    type Codomain = i64;
    fn apply(&self, x: i64) -> i64 {
        -x
    }
}
impl Injective for Negate {}
impl Surjective for Negate {}

fn assert_injective<H: Injective>() {}
fn assert_surjective<H: Surjective>() {}
fn assert_bijective<H: Bijective>() {}

#[test]
fn test_injective_separates_points() {
    assert_injective::<Double>();
    assert_ne!(Double.apply(3), Double.apply(4));
}

#[test]
fn test_injective_need_not_be_surjective() {
    // Nothing doubles to 5, so the image misses it.
    assert!((-100..100).all(|n| Double.apply(n) != 5));
}

#[test]
fn test_surjective_covers_the_codomain() {
    assert_surjective::<Parity>();
    for y in [Gf2::ZERO, Gf2::ONE] {
        assert!((0..2).any(|n| Parity.apply(n) == y), "{y} has no preimage");
    }
}

#[test]
fn test_surjective_need_not_be_injective() {
    assert_eq!(Parity.apply(1), Parity.apply(7));
    assert_eq!(Parity.apply(0), Parity.apply(-4));
}

#[test]
fn test_bijective_is_blanket_derived() {
    // `Bijective` is a definition rather than a promise: `Negate` never implements it directly,
    // yet satisfies it because it is both injective and surjective.
    assert_bijective::<Negate>();
    assert_eq!(Negate.apply(Negate.apply(9)), 9);
}

#[test]
fn test_bijective_requires_both() {
    // A generic that demands both resolves only for maps carrying both.
    fn both<H: Injective + Surjective>() {
        assert_bijective::<H>();
    }
    both::<Negate>();
}
