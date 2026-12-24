/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Algebra/Monoid.lean` (Mathlib `AddMonoid`). The laws are
//! stated through the crate's `AddMonoid` bound; ℤ and ℕ are the carriers.

use deep_causality_algebra::AddMonoid;

/// THEOREM_MAP: algebra.add_monoid.assoc
#[test]
fn test_add_monoid_assoc() {
    // (a + b) + c = a + (b + c)
    fn law<M: AddMonoid + Copy + PartialEq + core::fmt::Debug>(a: M, b: M, c: M) {
        assert_eq!((a + b) + c, a + (b + c));
    }
    law(7i64, -11i64, 13i64);
    law(7u64, 11u64, 13u64);
}

/// THEOREM_MAP: algebra.add_monoid.identity
#[test]
fn test_add_monoid_identity() {
    // a + 0 = a and 0 + a = a, with the identity `0` obtained from the `Zero` trait.
    fn law<M: AddMonoid + Copy + PartialEq + core::fmt::Debug>(a: M) {
        assert_eq!(a + M::zero(), a);
        assert_eq!(M::zero() + a, a);
    }
    law(-42i64);
    law(42u64);
}
