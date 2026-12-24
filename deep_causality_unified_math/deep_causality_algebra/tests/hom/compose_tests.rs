/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{Bijective, Compose, Hom, Injective, RingHom, Surjective};
use deep_causality_num::Gf2;

/// The inclusion of `i32` in `i64`: an injective ring homomorphism that misses most of `i64`.
struct Widen;
impl Hom for Widen {
    type Domain = i32;
    type Codomain = i64;
    fn apply(&self, x: i32) -> i64 {
        i64::from(x)
    }
}
impl RingHom for Widen {}
impl Injective for Widen {}

/// Reduction modulo two, ℤ → 𝔽₂: a surjective ring homomorphism that is not injective.
struct Parity;
impl Hom for Parity {
    type Domain = i64;
    type Codomain = Gf2;
    fn apply(&self, x: i64) -> Gf2 {
        Gf2::from(x.rem_euclid(2) == 1)
    }
}
impl RingHom for Parity {}
impl Surjective for Parity {}

/// Doubling: injective, and not a ring homomorphism because `2ab != 2a · 2b`.
struct Double;
impl Hom for Double {
    type Domain = i64;
    type Codomain = i64;
    fn apply(&self, x: i64) -> i64 {
        x * 2
    }
}
impl Injective for Double {}

/// Translation by one, a bijection of ℤ/2⁶⁴ that preserves neither operation.
struct Successor;
impl Hom for Successor {
    type Domain = i64;
    type Codomain = i64;
    fn apply(&self, x: i64) -> i64 {
        x.wrapping_add(1)
    }
}
impl Injective for Successor {}
impl Surjective for Successor {}

/// Logical negation on 𝔽₂, `x ↦ x + 1`: a bijection.
struct Flip;
impl Hom for Flip {
    type Domain = Gf2;
    type Codomain = Gf2;
    fn apply(&self, x: Gf2) -> Gf2 {
        x + Gf2::ONE
    }
}
impl Injective for Flip {}
impl Surjective for Flip {}

/// Supplies `IMPLS = false` to every type; an inherent constant of the same name takes precedence.
trait DoesNotImplement {
    const IMPLS: bool = false;
}
impl<T> DoesNotImplement for T {}

/// Whether a concrete type satisfies a trait bound.
macro_rules! implements {
    ($t:ty, $bound:path) => {{
        #[allow(dead_code)]
        struct Probe<T>(core::marker::PhantomData<T>);
        // Unused whenever the answer is `false`.
        #[allow(dead_code)]
        impl<T: $bound> Probe<T> {
            const IMPLS: bool = true;
        }
        <Probe<$t>>::IMPLS
    }};
}

/// The labels of a map as `(RingHom, Injective, Surjective, Bijective)`.
macro_rules! labels {
    ($t:ty) => {
        (
            implements!($t, RingHom),
            implements!($t, Injective),
            implements!($t, Surjective),
            implements!($t, Bijective),
        )
    };
}

#[test]
fn test_composite_applies_f_then_g() {
    // Doubling and the successor share their ends and do not commute: 2(x + 1) against 2x + 1.
    assert_eq!(Compose::new(Successor, Double).apply(5), 12);
    assert_eq!(Compose::new(Double, Successor).apply(5), 11);
}

#[test]
fn test_composite_ends_are_the_outer_ones() {
    fn ends<H: Hom<Domain = i32, Codomain = Gf2>>(h: &H, x: i32) -> Gf2 {
        h.apply(x)
    }
    // Domain is Widen's i32; codomain is Parity's 𝔽₂. The i64 in the middle is not visible.
    let c = Compose::new(Widen, Parity);
    assert_eq!(ends(&c, 5), Gf2::ONE);
    assert_eq!(ends(&c, -4), Gf2::ZERO);
}

#[test]
fn test_ring_hom_is_closed_under_composition() {
    // The laws of `RingHom`, for i32 → i64 → 𝔽₂.
    let c = Compose::new(Widen, Parity);
    assert_eq!(c.apply(1), Gf2::ONE);
    for a in -4_i32..=4 {
        for b in -4_i32..=4 {
            assert_eq!(c.apply(a + b), c.apply(a) + c.apply(b), "a={a}, b={b}");
            assert_eq!(c.apply(a * b), c.apply(a) * c.apply(b), "a={a}, b={b}");
        }
    }
}

#[test]
fn test_injective_is_closed_under_composition() {
    let c = Compose::new(Widen, Double);
    let mut image: Vec<i64> = (-50..50).map(|x| c.apply(x)).collect();
    image.dedup();
    assert!(image.is_sorted());
    assert_eq!(image.len(), 100);
}

#[test]
fn test_surjective_is_closed_under_composition() {
    let c = Compose::new(Parity, Flip);
    assert_eq!(c.apply(1), Gf2::ZERO);
    assert_eq!(c.apply(0), Gf2::ONE);
}

#[test]
fn test_composite_keeps_only_shared_labels() {
    // (RingHom, Injective, Surjective, Bijective) of each factor...
    assert_eq!(labels!(Widen), (true, true, false, false));
    assert_eq!(labels!(Parity), (true, false, true, false));
    assert_eq!(labels!(Double), (false, true, false, false));
    assert_eq!(labels!(Successor), (false, true, true, true));
    assert_eq!(labels!(Flip), (false, true, true, true));
    // ...and of their composites: a label survives exactly when both factors carry it.
    assert_eq!(labels!(Compose<Widen, Parity>), (true, false, false, false));
    assert_eq!(labels!(Compose<Widen, Double>), (false, true, false, false));
    assert_eq!(labels!(Compose<Parity, Flip>), (false, false, true, false));
    assert_eq!(
        labels!(Compose<Double, Parity>),
        (false, false, false, false)
    );
    assert_eq!(
        labels!(Compose<Successor, Successor>),
        (false, true, true, true)
    );
}

#[test]
fn test_composition_is_associative_in_value() {
    // Three maps of which no two adjacent ones commute.
    let left = Compose::new(Compose::new(Widen, Successor), Double);
    let right = Compose::new(Widen, Compose::new(Successor, Double));
    for x in [-7_i32, 0, 5] {
        assert_eq!(left.apply(x), right.apply(x));
    }
    assert_eq!(left.apply(5_i32), 12_i64);
}

#[test]
fn test_new_and_fields() {
    let c = Compose::new(Widen, Double);
    assert_eq!(c.f.apply(2_i32), 2_i64);
    assert_eq!(c.g.apply(2_i64), 4_i64);
}
