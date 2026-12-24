/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Octonion;
use deep_causality_num_complex::utils_tests::utils_octonion_tests::{
    assert_approx_eq, assert_octonion_approx_eq,
};
use std::panic::catch_unwind;

#[test]
fn test_values_within_the_tolerance_pass() {
    assert_approx_eq(1.0, 1.25, 0.5);
    assert_approx_eq(1.25, 1.0, 0.5);
}

#[test]
#[should_panic(expected = "1 is not approximately equal to 1.5")]
fn test_a_difference_equal_to_the_tolerance_fails() {
    assert_approx_eq(1.0, 1.5, 0.5);
}

#[test]
#[should_panic(expected = "-3 is not approximately equal to 3")]
fn test_a_negative_difference_fails() {
    assert_approx_eq(-3.0, 3.0, 0.5);
}

/// A deviation in any one of the eight components is reported.
#[test]
fn test_every_component_is_compared() {
    let make = |i: usize, x: f64| {
        let mut c = [0.0; 8];
        c[i] = x;
        Octonion::new(c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7])
    };
    for i in 0..8 {
        assert_octonion_approx_eq(make(i, 1.0), make(i, 1.25), 0.5);
        let outcome = catch_unwind(|| assert_octonion_approx_eq(make(i, 1.0), make(i, 2.0), 0.5));
        assert!(outcome.is_err(), "component {i} is not compared");
    }
}
