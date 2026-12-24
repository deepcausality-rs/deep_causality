/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Num/Float106.lean`.
//!
//! These tests witness the ALGEBRAIC-MODEL laws: the sense in which `Float106`'s arithmetic
//! models the ordered-field laws of the real number it stands for (commutativity of add and mul,
//! left distributivity). The bit-exact double-double error bounds — the limb-level
//! two-sum/two-product behaviour — are out of scope here; the regular `float_double` tests cover
//! those numerics. The operands are thirds and sevenths, so both of their words are filled and the
//! low-word terms of every operation take part.

use deep_causality_num::Float106;

/// Relative tolerance, about 80 units of the `2^-106` the type resolves.
const EPSILON: f64 = 1e-30;

fn operands() -> (Float106, Float106, Float106) {
    let seven = Float106::from(7.0);
    (
        Float106::from(3.25) / Float106::from(3.0),
        Float106::from(-7.5) / seven,
        Float106::from(2.0) / seven,
    )
}

/// Assert two `Float106` values represent the same real number to the precision of the type.
fn assert_close(a: Float106, b: Float106) {
    let error = f64::from(a - b).abs();
    assert!(
        error <= EPSILON * b.hi().abs(),
        "left = {a:?}, right = {b:?}, difference = {error:e}"
    );
}

/// THEOREM_MAP: num.float106.model.add_comm
#[test]
fn test_float106_add_comm() {
    // Commutativity of addition: a + b = b + a.
    let (a, b, _) = operands();
    assert_close(a + b, b + a);
}

/// THEOREM_MAP: num.float106.model.mul_comm
#[test]
fn test_float106_mul_comm() {
    // Commutativity of multiplication: a * b = b * a.
    let (a, b, _) = operands();
    assert_close(a * b, b * a);
}

/// THEOREM_MAP: num.float106.model.distrib
#[test]
fn test_float106_distrib() {
    // Left distributivity: a * (b + c) = a * b + a * c.
    let (a, b, c) = operands();
    assert_close(a * (b + c), a * b + a * c);
}
