/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `Real` and `DivisionAlgebra` reached through the trait on `BFloat16`, with values derived by
//! hand from the bf16 grid: in `[2^k, 2^(k+1))` the step is `2^(k-7)`.

use deep_causality_algebra::{DivisionAlgebra, Real};
use deep_causality_num::BFloat16;

fn bf(x: f32) -> BFloat16 {
    let v = BFloat16::from(x);
    assert_eq!(
        v.to_f32(),
        x,
        "test operand {x} is not exactly representable"
    );
    v
}

// =============================================================================
// Real: special values and classification
// =============================================================================

#[test]
fn test_real_nan_and_classification() {
    let nan = <BFloat16 as Real>::nan();
    assert!(Real::is_nan(nan));
    assert!(!Real::is_nan(bf(1.0)));
    assert!(Real::is_infinite(BFloat16::INFINITY));
    assert!(!Real::is_infinite(bf(1.0)));
    assert!(Real::is_finite(bf(1.0)));
    assert!(!Real::is_finite(BFloat16::INFINITY));
    assert!(!Real::is_finite(nan));
}

// =============================================================================
// Real: clamp, all branches
// =============================================================================

#[test]
fn test_real_clamp() {
    let (lo, hi) = (BFloat16::ZERO, bf(10.0));
    assert_eq!(Real::clamp(bf(5.0), lo, hi), bf(5.0));
    assert_eq!(Real::clamp(bf(-5.0), lo, hi), lo);
    assert_eq!(Real::clamp(bf(15.0), lo, hi), hi);
    assert_eq!(Real::clamp(lo, lo, hi), lo);
    assert_eq!(Real::clamp(hi, lo, hi), hi);
}

// =============================================================================
// Real: functions
// =============================================================================

#[test]
fn test_real_functions() {
    assert_eq!(Real::abs(bf(-42.0)), bf(42.0));
    assert_eq!(Real::sqrt(bf(4.0)), bf(2.0));
    // sqrt(2) = 1.41421; in [1, 2) the step is 2^-7, so 1 + 53/128 = 1.4140625 = 0x3FB5.
    assert_eq!(Real::sqrt(bf(2.0)).to_bits(), 0x3FB5);
    // Negative arguments separate floor, ceil and round from truncation and from each other.
    assert_eq!(Real::floor(bf(3.75)), bf(3.0));
    assert_eq!(Real::floor(bf(-3.25)), bf(-4.0));
    assert_eq!(Real::ceil(bf(3.25)), bf(4.0));
    assert_eq!(Real::ceil(bf(-3.75)), bf(-3.0));
    assert_eq!(Real::round(bf(3.25)), bf(3.0));
    assert_eq!(Real::round(bf(-2.5)), bf(-3.0));
    // e = 2.71828 rounds to 2 + 46/64 = 2.71875 = 0x402E; ln of that is 1.00017, which rounds
    // to 1 on a grid with step 2^-7.
    assert_eq!(Real::exp(bf(1.0)).to_bits(), 0x402E);
    assert_eq!(Real::ln(BFloat16::E), bf(1.0));
    assert_eq!(Real::log(bf(100.0), bf(10.0)), bf(2.0));
    assert_eq!(Real::log2(bf(8.0)), bf(3.0));
    assert_eq!(Real::log10(bf(1000.0)), bf(3.0));
    assert_eq!(Real::powf(bf(2.0), bf(3.0)), bf(8.0));
}

/// The correctly rounded bf16 of a 60-digit series evaluation, given as bits with the decimal
/// value they round. None of the arguments is a zero or a fixed point of its function, so no two
/// methods share an answer.
#[test]
fn test_real_functions_round_to_the_nearest_bf16() {
    let one = bf(1.0);
    for (name, got, bits) in [
        ("exp(2) = 7.38906", Real::exp(bf(2.0)), 0x40EC),
        ("ln(3) = 1.09861", Real::ln(bf(3.0)), 0x3F8D),
        ("log_3(10) = 2.09590", Real::log(bf(10.0), bf(3.0)), 0x4006),
        ("log2(10) = 3.32193", Real::log2(bf(10.0)), 0x4055),
        ("log10(3) = 0.477121", Real::log10(bf(3.0)), 0x3EF4),
        ("3^1.25 = 3.94822", Real::powf(bf(3.0), bf(1.25)), 0x407D),
        ("cbrt(2) = 1.25992", Real::cbrt(bf(2.0)), 0x3FA1),
        ("sin(1) = 0.841471", Real::sin(one), 0x3F57),
        ("cos(1) = 0.540302", Real::cos(one), 0x3F0A),
        ("tan(1) = 1.55741", Real::tan(one), 0x3FC7),
        ("asin(1/4) = 0.252680", Real::asin(bf(0.25)), 0x3E81),
        ("acos(1/4) = 1.31812", Real::acos(bf(0.25)), 0x3FA9),
        ("atan(2) = 1.10715", Real::atan(bf(2.0)), 0x3F8E),
        ("sinh(1) = 1.17520", Real::sinh(one), 0x3F96),
        ("cosh(1) = 1.54308", Real::cosh(one), 0x3FC6),
        ("tanh(1) = 0.761594", Real::tanh(one), 0x3F43),
        ("atan2(1, 2) = 0.463648", Real::atan2(one, bf(2.0)), 0x3EED),
        ("atan2(1, -2) = 2.67795", Real::atan2(one, bf(-2.0)), 0x402B),
    ] {
        assert_eq!(got.to_bits(), bits, "{name}, got {got}");
    }
}

#[test]
fn test_real_trigonometry() {
    assert_eq!(Real::sin(BFloat16::ZERO).to_bits(), 0x0000);
    assert_eq!(Real::cos(BFloat16::ZERO), bf(1.0));
    assert_eq!(Real::tan(BFloat16::ZERO).to_bits(), 0x0000);
    assert_eq!(Real::acos(bf(1.0)).to_bits(), 0x0000);
    // atan2(1, 1) = pi/4 = 0.7853982; in [0.5, 1) the step is 2^-8 and (0.7853982 - 0.5) / 2^-8
    // = 73.06, so 0.5 + 73/256 = 0.78515625 = 0x3F49.
    assert_eq!(Real::atan2(bf(1.0), bf(1.0)).to_bits(), 0x3F49);
    assert_eq!(Real::sinh(BFloat16::ZERO).to_bits(), 0x0000);
    assert_eq!(Real::cosh(BFloat16::ZERO), bf(1.0));
    assert_eq!(Real::tanh(BFloat16::ZERO).to_bits(), 0x0000);
}

#[test]
fn test_real_constants() {
    // pi = 3.14159 rounds to 2 + 73/64 = 3.140625 = 0x4049.
    assert_eq!(<BFloat16 as Real>::pi().to_bits(), 0x4049);
    assert_eq!(<BFloat16 as Real>::e().to_bits(), 0x402E);
    // The gap above one is 2^-7.
    assert_eq!(<BFloat16 as Real>::epsilon().to_f32(), 0.0078125);
}

// =============================================================================
// DivisionAlgebra
// =============================================================================

#[test]
fn test_division_algebra() {
    let x = bf(5.0);
    assert_eq!(DivisionAlgebra::conjugate(&x), x);
    assert_eq!(DivisionAlgebra::norm_sqr(&bf(3.0)), bf(9.0));
    // (1 + 2^-7)² = 1 + 2^-6 + 2^-14, and the last term is below the step of 2^-7.
    assert_eq!(DivisionAlgebra::norm_sqr(&bf(1.0078125)), bf(1.015625));
    assert_eq!(DivisionAlgebra::inverse(&bf(4.0)), bf(0.25));
    let four = bf(4.0);
    assert_eq!(four * four.inverse(), bf(1.0));
    // 1/3 = 0x3EAB = 0.333984375, and 3 * 0.333984375 = 1.001953125, which lies below the
    // midpoint 1 + 2^-8 and rounds back to 1.
    let three = bf(3.0);
    assert_eq!(three.inverse().to_bits(), 0x3EAB);
    assert_eq!(three * three.inverse(), bf(1.0));
}
