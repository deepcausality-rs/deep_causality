/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Complex;
use deep_causality_num_complex::utils_tests::utils_complex_tests::{
    assert_approx_eq, assert_complex_approx_eq,
};

#[test]
fn test_values_within_the_tolerance_pass() {
    assert_approx_eq(1.0, 1.25, 0.5);
    assert_approx_eq(1.25, 1.0, 0.5);
    assert_complex_approx_eq(Complex::new(1.0, 2.0), Complex::new(1.25, 1.75), 0.5);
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

#[test]
#[should_panic(expected = "1 is not approximately equal to 2")]
fn test_a_different_real_part_fails() {
    assert_complex_approx_eq(Complex::new(1.0, 0.0), Complex::new(2.0, 0.0), 0.5);
}

#[test]
#[should_panic(expected = "3 is not approximately equal to 4")]
fn test_a_different_imaginary_part_fails() {
    assert_complex_approx_eq(Complex::new(0.0, 3.0), Complex::new(0.0, 4.0), 0.5);
}
