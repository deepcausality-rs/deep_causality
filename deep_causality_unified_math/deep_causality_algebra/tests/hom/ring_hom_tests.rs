/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{Hom, Ring, RingHom};
use deep_causality_num::{Gf2, One};

/// Reduction modulo two, ℤ → 𝔽₂. The two rings add and multiply differently, so the laws relate
/// distinct operations.
struct Parity;
impl Hom for Parity {
    type Domain = i64;
    type Codomain = Gf2;
    fn apply(&self, x: i64) -> Gf2 {
        Gf2::from(x.rem_euclid(2) == 1)
    }
}
impl RingHom for Parity {}

/// Asserts the three `RingHom` laws over all pairs of samples.
fn assert_ring_hom_laws<H>(h: &H, samples: &[H::Domain])
where
    H: RingHom,
    H::Domain: Ring + Copy,
    H::Codomain: Ring + PartialEq + core::fmt::Debug,
{
    assert_eq!(h.apply(H::Domain::one()), H::Codomain::one());
    for &a in samples {
        for &b in samples {
            assert_eq!(h.apply(a + b), h.apply(a) + h.apply(b));
            assert_eq!(h.apply(a * b), h.apply(a) * h.apply(b));
        }
    }
}

#[test]
fn test_ring_hom_laws_hold_for_reduction_modulo_two() {
    assert_ring_hom_laws(&Parity, &[-5, -2, 0, 1, 3, 8]);
}

#[test]
fn test_zero_and_negation_follow_from_additivity() {
    assert_eq!(Parity.apply(0), Gf2::ZERO);
    for x in [-5_i64, 1, 4] {
        assert_eq!(Parity.apply(-x), -Parity.apply(x));
    }
}

#[test]
fn test_unital_law() {
    // Unitality does not follow from the other two: the zero map preserves both operations and
    // sends 1 to 0, which is why `RingHom` states it.
    assert_eq!(Parity.apply(1), Gf2::ONE);

    struct ZeroMap;
    impl Hom for ZeroMap {
        type Domain = i64;
        type Codomain = i64;
        fn apply(&self, _: i64) -> i64 {
            0
        }
    }
    // The zero map is additive and multiplicative...
    let (a, b) = (3_i64, 4_i64);
    assert_eq!(ZeroMap.apply(a + b), ZeroMap.apply(a) + ZeroMap.apply(b));
    assert_eq!(ZeroMap.apply(a * b), ZeroMap.apply(a) * ZeroMap.apply(b));
    // ...but not unital, so it is deliberately not given a `RingHom` impl.
    assert_ne!(ZeroMap.apply(1), 1);
}
