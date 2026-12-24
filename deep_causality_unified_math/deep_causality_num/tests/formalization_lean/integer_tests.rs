/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Num/Integer.lean`.
//!
//! Pins the commutative-ring and Euclidean-division laws to the crate's real `Integer` trait.
//! Lean proves the laws for all integers; these tests check them empirically on `i64` at
//! representative inputs, including a negative dividend for the Euclidean law.

use deep_causality_num::Integer;

/// THEOREM_MAP: num.integer.mul_comm
#[test]
fn test_integer_mul_comm() {
    // Commutativity of integer multiplication: a * b = b * a.
    for (a, b, product) in [
        (3i64, 7i64, 21),
        (-4, 9, -36),
        (0, 15, 0),
        (-6, -8, 48),
        (i64::MIN, 1, i64::MIN),
    ] {
        assert_eq!(Integer::checked_mul(a, b), Some(product));
        assert_eq!(Integer::checked_mul(b, a), Some(product));
    }
}

/// THEOREM_MAP: num.integer.distrib
#[test]
fn test_integer_distrib() {
    // Left distributivity: a * (b + c) = a * b + a * c.
    for (a, b, c) in [(3i64, 7i64, 2i64), (-4, 9, -5), (0, 15, 11), (-6, -8, 4)] {
        let sum = Integer::checked_add(b, c).expect("small operands");
        let ab = Integer::checked_mul(a, b).expect("small operands");
        let ac = Integer::checked_mul(a, c).expect("small operands");
        assert_eq!(
            Integer::checked_mul(a, sum).expect("small operands"),
            Integer::checked_add(ab, ac).expect("small operands")
        );
    }
}

/// THEOREM_MAP: num.integer.euclidean
#[test]
fn test_integer_euclidean() {
    // Euclidean reconstruction: b * a.div_euclid(b) + a.rem_euclid(b) = a.
    // Rust's `rem_euclid` is always non-negative, so the identity holds for a negative
    // dividend as well, which makes the check meaningful beyond the positive case.
    let check = |a: i64, b: i64| {
        let q = Integer::div_euclid(a, b);
        let r = Integer::rem_euclid(a, b);
        assert_eq!(b * q + r, a);
        // The reconstruction alone also holds for q = 0, r = a; the range of r excludes that.
        assert!(0 <= r && r < b.abs(), "{a} mod {b} = {r}");
    };

    check(17, 5);
    check(-17, 5); // negative dividend
    check(17, -5); // negative divisor
    check(-17, -5);
    check(0, 7);
}
