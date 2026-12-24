/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::{ConstOne, ConstZero, One, Zero};
use deep_causality_num_complex::Complex;

#[test]
fn test_complex_zero() {
    let c = Complex::<f64>::zero();
    assert_eq!(c.re(), 0.0);
    assert_eq!(c.im(), 0.0);
    assert!(c.is_zero());
}

#[test]
fn test_complex_one() {
    let c = Complex::<f64>::one();
    assert_eq!(c.re(), 1.0);
    assert_eq!(c.im(), 0.0);
    assert!(c.is_one());
}

#[test]
fn test_zero_and_one_are_recognized_by_both_components() {
    for (re, im) in [(0.0, 1.0), (1.0, 1.0), (2.0, 0.0), (0.0, 0.0)] {
        assert!(!Complex::<f64>::new(re, im).is_one(), "({re}, {im})");
    }
    assert!(!Complex::<f64>::new(0.0, 1.0).is_zero());
    assert!(!Complex::<f64>::new(1.0, 0.0).is_zero());
}

#[test]
fn test_associated_constants() {
    assert_eq!(Complex::<f64>::ZERO, Complex::new(0.0, 0.0));
    assert_eq!(Complex::<f64>::ONE, Complex::new(1.0, 0.0));
}
