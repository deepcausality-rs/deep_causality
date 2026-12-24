/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::f64::consts::{E, PI};
use deep_causality_algebra::DivisionAlgebra;
use deep_causality_num::Zero;
use deep_causality_num_complex::Complex;
use deep_causality_num_complex::utils_tests::utils_complex_tests;

// --- Inherent Complex<T> method tests ---

#[test]
fn test_complex_is_zero() {
    let c = Complex::<f64>::zero();
    assert!(c.is_zero());
    let c2 = Complex::new(1.0, 0.0);
    assert!(!c2.is_zero());
}

#[test]
fn test_complex_powi() {
    let c = Complex::new(1.0, 1.0);
    let c_sq = c.powi(2);
    utils_complex_tests::assert_complex_approx_eq(c_sq, Complex::new(0.0, 2.0), 1e-9);

    // Negative exponents
    let c_neg_2 = c.powi(-2); // (1+i)^-2 = 1/(2i) = -0.5i
    utils_complex_tests::assert_complex_approx_eq(c_neg_2, Complex::new(0.0, -0.5), 1e-9);

    let c2 = Complex::new(2.0, 0.0);
    let c2_neg_2 = c2.powi(-2); // 2^-2 = 0.25
    utils_complex_tests::assert_complex_approx_eq(c2_neg_2, Complex::new(0.25, 0.0), 1e-9);

    let c2_neg_3 = c2.powi(-3); // 2^-3 = 0.125
    utils_complex_tests::assert_complex_approx_eq(c2_neg_3, Complex::new(0.125, 0.0), 1e-9);

    let c_neg = c.powi(-1);
    utils_complex_tests::assert_complex_approx_eq(c_neg, Complex::new(0.5, -0.5), 1e-9);

    let c_zero = c.powi(0);
    utils_complex_tests::assert_complex_approx_eq(c_zero, Complex::new(1.0, 0.0), 1e-9);
}

#[test]
fn test_complex_powf() {
    let c = Complex::new(2.0, 0.0); // 2
    let n = 3.0; // real exponent
    let result = c.powf(n);
    utils_complex_tests::assert_complex_approx_eq(result, Complex::new(8.0, 0.0), 1e-9);

    let c_imag = Complex::new(0.0, 1.0); // i
    let n_half = 0.5; // real exponent
    let result_imag = c_imag.powf(n_half);
    utils_complex_tests::assert_complex_approx_eq(
        result_imag,
        Complex::new(
            std::f64::consts::FRAC_1_SQRT_2,
            std::f64::consts::FRAC_1_SQRT_2,
        ),
        1e-9,
    );
}

#[test]
fn test_complex_powc() {
    let c = Complex::new(E, 0.0); // e
    let n = Complex::new(0.0, PI / 2.0); // i * pi/2
    let result = c.powc(n);
    utils_complex_tests::assert_complex_approx_eq(result, Complex::new(0.0, 1.0), 1e-9);
}

#[test]
fn test_complex_sqrt() {
    let c = Complex::new(0.0, 2.0); // 2i
    let sqrt_c = c.sqrt();
    utils_complex_tests::assert_complex_approx_eq(sqrt_c, Complex::new(1.0, 1.0), 1e-9);
}

#[test]
fn test_complex_exp() {
    let c = Complex::new(0.0, PI); // i*pi
    let exp_c = c.exp();
    utils_complex_tests::assert_complex_approx_eq(exp_c, Complex::new(-1.0, 0.0), 1e-9);
}

#[test]
fn test_complex_ln() {
    let c = Complex::new(-1.0, 0.0); // -1
    let ln_c = c.ln();
    utils_complex_tests::assert_complex_approx_eq(ln_c, Complex::new(0.0, PI), 1e-9);
}

#[test]
fn test_complex_sin() {
    let c = Complex::new(PI / 2.0, 0.0);
    let sin_c = c.sin();
    utils_complex_tests::assert_complex_approx_eq(sin_c, Complex::new(1.0, 0.0), 1e-9);
}

#[test]
fn test_complex_cos() {
    let c = Complex::new(PI, 0.0);
    let cos_c = c.cos();
    utils_complex_tests::assert_complex_approx_eq(cos_c, Complex::new(-1.0, 0.0), 1e-9);
}

#[test]
fn test_complex_tan() {
    let c = Complex::new(PI / 4.0, 0.0);
    let tan_c = c.tan();
    utils_complex_tests::assert_complex_approx_eq(tan_c, Complex::new(1.0, 0.0), 1e-9);
}

#[test]
fn test_complex_inverse_zero() {
    let c = Complex::<f64>::zero();
    let inv_c = c.inverse();
    assert!(inv_c.re.is_nan());
    assert!(inv_c.im.is_nan());
}
