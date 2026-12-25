/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::math_utils;

#[test]
fn test_sum_float() {
    let v = vec![1.0, 2.0, 3.0, 4.0];
    let res = math_utils::sum(v);

    assert_eq!(res, 10.0);
}

#[test]
fn test_sum_int() {
    let v = vec![1, 2, 3, 4];
    let res = math_utils::sum(v);

    assert_eq!(res, 10);
}

#[test]
fn test_abs_num_neg() {
    let n = -1.0;
    let res = math_utils::abs_num(n);
    assert_eq!(res, 1.0);
}

#[test]
fn test_abs_num_pos() {
    let n = 1.0;
    let res = math_utils::abs_num(n);
    assert_eq!(res, 1.0);
}

#[test]
fn test_abs_num_clears_the_sign_of_zero_and_nan() {
    for n in [0.0, -0.0, f64::NAN, -f64::NAN] {
        let res = math_utils::abs_num(n);
        assert!(res.is_sign_positive());
        assert_eq!(res.is_nan(), n.is_nan());
    }
    assert_eq!(math_utils::abs_num(0.0), 0.0);
    assert_eq!(math_utils::abs_num(f64::NEG_INFINITY), f64::INFINITY);
}

#[test]
fn test_constants() {
    assert_eq!(math_utils::ZERO, 0.0);
    assert_eq!(math_utils::MINUS_ONE, -1.0);
}
