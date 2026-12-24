/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Algebra/Group.lean` (Mathlib `Group`, `AddGroup`,
//! `AddCommGroup`). The laws are stated through the crate's `MulGroup`, `AddGroup` and
//! `AbelianGroup` bounds; `f64` is the representative carrier.

use deep_causality_algebra::{AbelianGroup, AddGroup, InvMonoid, MulGroup};

/// THEOREM_MAP: algebra.group.mul_inv
#[test]
fn test_group_mul_inv() {
    // a * a⁻¹ = 1 for a ≠ 0
    fn law<G: MulGroup + Copy + PartialEq + core::fmt::Debug>(a: G) {
        assert_eq!(a * InvMonoid::inverse(&a), G::one());
    }
    for a in [2.0f64, -3.5, 7.25] {
        law(a);
    }
}

/// THEOREM_MAP: algebra.add_group.neg_cancel
#[test]
fn test_add_group_neg_cancel() {
    // -a + a = 0
    fn law<G: AddGroup + Copy + PartialEq + core::fmt::Debug>(a: G) {
        assert_eq!(-a + a, G::zero());
    }
    for a in [2.0f64, -3.5, 0.0, 7.25] {
        law(a);
    }
    law(-9_i64);
}

/// THEOREM_MAP: algebra.abelian_group.add_comm
#[test]
fn test_abelian_group_add_comm() {
    // a + b = b + a
    fn law<G: AbelianGroup + Copy + PartialEq + core::fmt::Debug>(a: G, b: G) {
        assert_eq!(a + b, b + a);
    }
    law(1.5f64, -4.25f64);
    law(7_i64, -11_i64);
}
