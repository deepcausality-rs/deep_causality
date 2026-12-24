/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Algebra/Ring.lean` (Mathlib `Ring`, `CommRing`). The laws
//! are stated through the crate's `Ring` and `CommutativeRing` bounds; ℤ and `f64` at small
//! integers, where its arithmetic is exact, are the carriers.

use deep_causality_algebra::{CommutativeRing, Ring};

/// THEOREM_MAP: algebra.ring.left_distrib
#[test]
fn test_ring_left_distrib() {
    // a * (b + c) = a * b + a * c
    fn law<R: Ring + Copy + PartialEq + core::fmt::Debug>(a: R, b: R, c: R) {
        assert_eq!(a * (b + c), a * b + a * c);
    }
    law(2.0f64, -3.0f64, 5.0f64);
    law(2i64, -3i64, 5i64);
}

/// THEOREM_MAP: algebra.ring.right_distrib
#[test]
fn test_ring_right_distrib() {
    // (a + b) * c = a * c + b * c
    fn law<R: Ring + Copy + PartialEq + core::fmt::Debug>(a: R, b: R, c: R) {
        assert_eq!((a + b) * c, a * c + b * c);
    }
    law(2.0f64, -3.0f64, 5.0f64);
    law(2i64, -3i64, 5i64);
}

/// THEOREM_MAP: algebra.ring.mul_assoc
#[test]
fn test_ring_mul_assoc() {
    // (a * b) * c = a * (b * c)
    fn law<R: Ring + Copy + PartialEq + core::fmt::Debug>(a: R, b: R, c: R) {
        assert_eq!((a * b) * c, a * (b * c));
    }
    law(2.0f64, -3.0f64, 5.0f64);
    law(2i64, -3i64, 5i64);
}

/// THEOREM_MAP: algebra.commutative_ring.mul_comm
#[test]
fn test_commutative_ring_mul_comm() {
    // a * b = b * a
    fn law<R: CommutativeRing + Copy + PartialEq + core::fmt::Debug>(a: R, b: R) {
        assert_eq!(a * b, b * a);
    }
    law(2.5f64, -4.0f64);
    law(6i64, -7i64);
}
