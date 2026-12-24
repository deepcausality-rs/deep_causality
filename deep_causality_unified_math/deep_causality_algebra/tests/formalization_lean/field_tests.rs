/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Algebra/Field.lean` (Mathlib `Field`,
//! `LinearOrderedField`). The laws are stated through the crate's `Field` and `RealField` bounds;
//! `f64` is the representative carrier, and 𝔽₂ covers a field without an order.

use deep_causality_algebra::{Field, InvMonoid, RealField};
use deep_causality_num::Gf2;

/// THEOREM_MAP: algebra.field.mul_inv_cancel
#[test]
fn test_field_mul_inv_cancel() {
    // a ≠ 0 → a * a⁻¹ = 1
    fn law<F: Field + Copy + PartialEq + core::fmt::Debug>(a: F) {
        assert!(!a.is_zero());
        assert_eq!(a * InvMonoid::inverse(&a), F::one());
    }
    for a in [2.0f64, -3.5, 7.25] {
        law(a);
    }
    law(Gf2::ONE);
}

/// THEOREM_MAP: algebra.field.inv_mul_cancel
#[test]
fn test_field_inv_mul_cancel() {
    // a ≠ 0 → a⁻¹ * a = 1
    fn law<F: Field + Copy + PartialEq + core::fmt::Debug>(a: F) {
        assert!(!a.is_zero());
        assert_eq!(InvMonoid::inverse(&a) * a, F::one());
    }
    for a in [2.0f64, -3.5, 7.25] {
        law(a);
    }
    law(Gf2::ONE);
}

/// THEOREM_MAP: algebra.real_field.mul_pos
#[test]
fn test_real_field_mul_pos() {
    // 0 < a → 0 < b → 0 < a * b
    fn law<F: RealField>(a: F, b: F) {
        assert!(a > F::zero() && b > F::zero());
        assert!(a * b > F::zero());
    }
    for (a, b) in [(2.0f64, 3.0f64), (0.25, 0.5), (7.0, 11.0)] {
        law(a, b);
    }
}
