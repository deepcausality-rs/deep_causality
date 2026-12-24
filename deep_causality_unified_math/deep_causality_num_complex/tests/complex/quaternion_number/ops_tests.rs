/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::DivisionAlgebra;
use deep_causality_algebra::Real;
use deep_causality_num::{One, Zero};
use deep_causality_num_complex::Quaternion;

const EPSILON: f64 = 1e-9;

#[test]
fn test_sin_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.sin();

    let expected_q = Quaternion::new(0.5f64.sin(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_sin_purely_imaginary() {
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.sin();

    // sin(i) = i sinh(1)
    let expected_q = Quaternion::new(0.0, 1.0f64.sinh(), 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_sin_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.sin();

    let expected_q = Quaternion::<f64>::zero();

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_cos_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.cos();

    let expected_q = Quaternion::new(0.5f64.cos(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_cos_purely_imaginary() {
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.cos();

    // cos(i) = cosh(1)
    let expected_q = Quaternion::new(1.0f64.cosh(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_cos_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.cos();

    let expected_q = Quaternion::<f64>::one(); // cos(0) = 1

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_tan_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.tan();

    let expected_q = Quaternion::new(0.5f64.tan(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_tan_purely_imaginary() {
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.tan();

    // tan(i) = i tanh(1)
    let expected_q = Quaternion::new(0.0, 1.0f64.tanh(), 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_tan_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.tan();

    let expected_q = Quaternion::<f64>::zero(); // tan(0) = 0

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_sinh_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.sinh();

    let expected_q = Quaternion::new(0.5f64.sinh(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_sinh_purely_imaginary() {
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.sinh();

    // sinh(i) = i sin(1)
    let expected_q = Quaternion::new(0.0, 1.0f64.sin(), 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_sinh_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.sinh();

    let expected_q = Quaternion::<f64>::zero(); // sinh(0) = 0

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_cosh_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.cosh();

    let expected_q = Quaternion::new(0.5f64.cosh(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_cosh_purely_imaginary() {
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.cosh();

    // cosh(i) = cos(1)
    let expected_q = Quaternion::new(1.0f64.cos(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_cosh_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.cosh();

    let expected_q = Quaternion::<f64>::one(); // cosh(0) = 1

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_tanh_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.tanh();

    let expected_q = Quaternion::new(0.5f64.tanh(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_tanh_purely_imaginary() {
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.tanh();

    // tanh(i) = i tan(1)
    let expected_q = Quaternion::new(0.0, 1.0f64.tan(), 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_tanh_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.tanh();

    let expected_q = Quaternion::<f64>::zero(); // tanh(0) = 0

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_acos_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.acos();

    let expected_q = Quaternion::new(0.5f64.acos(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_acos_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.acos();

    // acos(0) = π/2
    let expected_q = Quaternion::new(std::f64::consts::FRAC_PI_2, 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_acos_identity() {
    let q = Quaternion::<f64>::identity(); // w = 1.0, x=y=z=0.0
    let result = q.acos();

    // acos(1) = 0
    let expected_q = Quaternion::<f64>::zero();

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_ln_purely_real_positive() {
    let q = Quaternion::new(2.0, 0.0, 0.0, 0.0);
    let result = q.ln();

    let expected_q = Quaternion::new(2.0f64.ln(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_ln_purely_real_negative() {
    use std::f64::consts::PI;

    let q = Quaternion::new(-2.0, 0.0, 0.0, 0.0);
    let result = q.ln();

    let expected_q = Quaternion::new(2.0f64.ln(), PI, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_ln_purely_imaginary() {
    use std::f64::consts::FRAC_PI_2;

    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.ln();

    // ln(i) = (π/2) i
    let expected_q = Quaternion::new(0.0, FRAC_PI_2, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_ln_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.ln();

    assert!(result.w.is_infinite() && result.w.is_sign_negative());
    assert!((result.x).abs() < EPSILON);
    assert!((result.y).abs() < EPSILON);
    assert!((result.z).abs() < EPSILON);
}

#[test]
fn test_exp_purely_real() {
    let q = Quaternion::new(0.5, 0.0, 0.0, 0.0);
    let result = q.exp();

    let expected_q = Quaternion::new(0.5f64.exp(), 0.0, 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_exp_purely_imaginary() {
    // exp(i*theta) = cos(theta) + i sin(theta)
    // For q = 0 + i, exp(q) = cos(1) + i sin(1)
    let q = Quaternion::new(0.0, 1.0, 0.0, 0.0); // i
    let result = q.exp();

    let expected_q = Quaternion::new(1.0f64.cos(), 1.0f64.sin(), 0.0, 0.0);

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_exp_zero() {
    let q = Quaternion::<f64>::zero();
    let result = q.exp();

    let expected_q = Quaternion::<f64>::one(); // exp(0) = 1

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powi_positive_exponent() {
    let q = Quaternion::new(0.5, 0.5, 0.5, 0.5).normalize(); // Unit quaternion
    let n = 3;
    let result = q.powi(n);

    let mut expected_q = Quaternion::identity();
    for _ in 0..n {
        expected_q *= q;
    }

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powi_negative_one_exponent() {
    let q = Quaternion::new(1.0, 2.0, 3.0, 4.0);
    let n = -1;
    let result = q.powi(n);

    let expected_q = q.inverse();

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powi_negative_exponent() {
    let q = Quaternion::new(0.5, 0.5, 0.5, 0.5).normalize(); // Unit quaternion
    let n = -2;
    let result = q.powi(n);

    let q_inv = q.inverse();
    let mut expected_q = Quaternion::identity();
    for _ in 0..n.abs() {
        expected_q *= q_inv;
    }

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powi_zero_quaternion_positive_exponent() {
    let q = Quaternion::<f64>::zero();
    let n = 2;
    let result = q.powi(n);

    let expected_q = Quaternion::<f64>::zero();

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powi_zero_quaternion_negative_exponent() {
    let q = Quaternion::<f64>::zero();
    let n = -2;
    let result = q.powi(n);

    // Should result in NaNs due to inverse of zero quaternion
    assert!(result.w.is_nan());
    assert!(result.x.is_nan());
    assert!(result.y.is_nan());
    assert!(result.z.is_nan());
}

#[test]
fn test_powf_one_exponent() {
    let q = Quaternion::new(1.0, 2.0, 3.0, 4.0);
    let n = 1.0f64;
    let result = q.powf(n);

    let expected_q = q; // q^1 = q

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powf_zero_quaternion_positive_exponent() {
    let q = Quaternion::<f64>::zero();
    let n = 2.5f64;
    let result = q.powf(n);

    assert!((result.w).abs() < EPSILON); // e^(-inf) = 0
    assert!((result.x).abs() < EPSILON);
    assert!((result.y).abs() < EPSILON);
    assert!((result.z).abs() < EPSILON);
}

#[test]
fn test_powf_zero_quaternion_negative_exponent() {
    let q = Quaternion::<f64>::zero();
    let n = -2.5f64;
    let result = q.powf(n);

    assert!(result.w.is_infinite() && result.w.is_sign_positive()); // e^(Inf) = Inf
    assert!((result.x).abs() < EPSILON);
    assert!((result.y).abs() < EPSILON);
    assert!((result.z).abs() < EPSILON);
}

#[test]
fn test_powc_exponent_identity() {
    let q_base = Quaternion::new(1.0, 2.0, 3.0, 4.0);
    let q_exp = Quaternion::<f64>::one(); // Identity quaternion
    let result = q_base.powc(q_exp);

    let expected_q = q_base; // q^1 = q

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powc_base_identity() {
    let q_base = Quaternion::<f64>::one(); // Identity quaternion
    let q_exp = Quaternion::new(1.0, 2.0, 3.0, 4.0);
    let result = q_base.powc(q_exp);

    let expected_q = Quaternion::<f64>::one(); // 1^p = 1

    assert!((result.w - expected_q.w).abs() < EPSILON);
    assert!((result.x - expected_q.x).abs() < EPSILON);
    assert!((result.y - expected_q.y).abs() < EPSILON);
    assert!((result.z - expected_q.z).abs() < EPSILON);
}

#[test]
fn test_powc_base_zero() {
    let q_base = Quaternion::<f64>::zero();
    let q_exp = Quaternion::new(1.0, 2.0, 3.0, 4.0);
    let result = q_base.powc(q_exp);

    // Uses ln(q_base), and ln(zero) results in NaNs.
    // This propagates through the calculations to result in a NaN quaternion.
    assert!(result.w.is_nan());
    assert!(result.x.is_nan());
    assert!(result.y.is_nan());
    assert!(result.z.is_nan());
}
