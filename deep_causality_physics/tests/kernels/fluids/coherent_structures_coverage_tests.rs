/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Coverage tests for the floating-point clamp branches in the closed-form
//! symmetric-3×3 eigenvalue solver used by `lambda2_kernel`.
//!
//! The solver computes `r_val = det(B)/2` and clamps it into `[-1, 1]` before
//! `acos`, because rounding can push a value that is mathematically exactly
//! ±1 slightly outside the domain. Each velocity gradient below is `G = v·vᵀ + c·I`,
//! so `M = G²` is not diagonal and has the double eigenvalue `c²` next to
//! `(v·v + c)²`. In IEEE-754 f64 arithmetic `r_val` overshoots +1 in one case and
//! −1 in the other, and without the clamp the result is NaN.

use deep_causality_physics::{VelocityGradient, lambda2_kernel};

#[test]
fn test_lambda2_clamps_rval_above_one() {
    // v = (3, 3, 2) and c = 1: r_val = 1 + 6.7e-16.
    let g = VelocityGradient::<f64>::new([[10.0, 9.0, 6.0], [9.0, 10.0, 6.0], [6.0, 6.0, 5.0]])
        .unwrap();

    // M has the eigenvalues 1, 1 and 23² = 529.
    let l2 = lambda2_kernel(&g).unwrap();
    assert!((l2 - 1.0).abs() < 529.0 * 1e-8, "{l2}");
}

#[test]
fn test_lambda2_clamps_rval_below_minus_one() {
    // v = (3, 3, 1) and c = −12: r_val = −1 − 8.9e-16.
    let g = VelocityGradient::<f64>::new([[-3.0, 9.0, 3.0], [9.0, -3.0, 3.0], [3.0, 3.0, -11.0]])
        .unwrap();

    // M has the eigenvalues 7² = 49, 144 and 144.
    let l2 = lambda2_kernel(&g).unwrap();
    assert!((l2 - 144.0).abs() < 144.0 * 1e-8, "{l2}");
}
