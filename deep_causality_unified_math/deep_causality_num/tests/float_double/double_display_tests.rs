/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for Display, LowerExp, and UpperExp formatting for DoubleFloat.

use deep_causality_num::Float106;

// =============================================================================
// Display Tests
// =============================================================================

#[test]
fn test_display_lo_zero() {
    let x = Float106::from(42.0);
    let s = format!("{}", x);
    assert_eq!(s, "42");
}

#[test]
fn test_display_renders_the_value_not_its_halves() {
    // A `lo` below f64 resolution does not show: Display renders the value to f64 precision and
    // Debug is where the two components are.
    let x = Float106::new(42.0, 1e-20);
    assert_eq!(format!("{}", x), "42");
    assert_eq!(format!("{:e}", x), "4.2e1");
    assert_eq!(format!("{:E}", x), "4.2E1");
}

#[test]
fn test_display_honours_precision_width_and_sign() {
    // The flags a caller writes at the display boundary reach the number.
    let x = Float106::from(0.37695);
    assert_eq!(format!("{:.3}", x), "0.377");
    assert_eq!(format!("{:.1}", x), "0.4");
    assert_eq!(format!("{:>8.2}", x), "    0.38");
    assert_eq!(format!("{:<8.2}|", x), "0.38    |");
    assert_eq!(format!("{:+.2}", x), "+0.38");
    let big = Float106::from(1234.5);
    assert_eq!(format!("{:.3e}", big), "1.234e3");
    assert_eq!(format!("{:.0}", big), "1234");
}

#[test]
fn test_display_negative() {
    let x = Float106::from(-42.0);
    let s = format!("{}", x);
    assert_eq!(s, "-42");
}

#[test]
fn test_display_zero() {
    let x = Float106::from(0.0);
    let s = format!("{}", x);
    assert_eq!(s, "0");
}

#[test]
fn test_display_very_large() {
    let x = Float106::from(1e100);
    let s = format!("{}", x);
    assert_eq!(s, format!("1{}", "0".repeat(100)));
}

#[test]
fn test_display_very_small() {
    let x = Float106::from(1e-100);
    let s = format!("{}", x);
    assert_eq!(s, format!("0.{}1", "0".repeat(99)));
}

// =============================================================================
// LowerExp Tests
// =============================================================================

#[test]
fn test_lower_exp_positive() {
    let x = Float106::from(1234.5);
    let s = format!("{:e}", x);
    assert_eq!(s, "1.2345e3");
}

#[test]
fn test_lower_exp_negative() {
    let x = Float106::from(-1234.5);
    let s = format!("{:e}", x);
    assert_eq!(s, "-1.2345e3");
}

#[test]
fn test_lower_exp_one() {
    let x = Float106::from(1.0);
    let s = format!("{:e}", x);
    assert_eq!(s, "1e0");
}

#[test]
fn test_lower_exp_very_large() {
    let x = Float106::from(1e100);
    let s = format!("{:e}", x);
    assert_eq!(s, "1e100");
}

#[test]
fn test_lower_exp_very_small() {
    let x = Float106::from(1e-100);
    let s = format!("{:e}", x);
    assert_eq!(s, "1e-100");
}

// =============================================================================
// UpperExp Tests
// =============================================================================

#[test]
fn test_upper_exp_positive() {
    let x = Float106::from(1234.5);
    let s = format!("{:E}", x);
    assert_eq!(s, "1.2345E3");
}

#[test]
fn test_upper_exp_negative() {
    let x = Float106::from(-1234.5);
    let s = format!("{:E}", x);
    assert_eq!(s, "-1.2345E3");
}

#[test]
fn test_upper_exp_one() {
    let x = Float106::from(1.0);
    let s = format!("{:E}", x);
    assert_eq!(s, "1E0");
}

#[test]
fn test_upper_exp_very_large() {
    let x = Float106::from(1e100);
    let s = format!("{:E}", x);
    assert_eq!(s, "1E100");
}

#[test]
fn test_upper_exp_very_small() {
    let x = Float106::from(1e-100);
    let s = format!("{:E}", x);
    assert_eq!(s, "1E-100");
}

// =============================================================================
// Debug Tests
// =============================================================================

#[test]
fn test_debug_format() {
    let x = Float106::from(42.0);
    let s = format!("{:?}", x);
    assert_eq!(s, "DoubleFloat { hi: 42.0, lo: 0.0 }");
}

#[test]
fn test_debug_with_lo() {
    let x = Float106::new(42.0, 1e-20);
    let s = format!("{:?}", x);
    assert_eq!(s, "DoubleFloat { hi: 42.0, lo: 1e-20 }");
}

/// The value of a pair that is not normalized is its sum, in every notation.
#[test]
fn test_display_adds_the_two_words() {
    let x = Float106::from_raw(1.0, 0.5);
    assert_eq!(format!("{x}"), "1.5");
    assert_eq!(format!("{x:e}"), "1.5e0");
    assert_eq!(format!("{x:E}"), "1.5E0");
}
