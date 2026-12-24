/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::SignedInt;

/// Test absolute value for signed integers.
#[test]
fn test_abs() {
    assert_eq!(SignedInt::abs(-5i32), 5);
    assert_eq!(SignedInt::abs(5i32), 5);
    assert_eq!(SignedInt::abs(0i32), 0);

    assert_eq!(SignedInt::abs(-100i64), 100);
    assert_eq!(SignedInt::abs(-1isize), 1);
}

/// Test signum function.
#[test]
fn test_signum() {
    assert_eq!(SignedInt::signum(-42i32), -1);
    assert_eq!(SignedInt::signum(0i32), 0);
    assert_eq!(SignedInt::signum(42i32), 1);

    assert_eq!(SignedInt::signum(i64::MIN), -1);
    assert_eq!(SignedInt::signum(i64::MAX), 1);
}

/// Test is_negative and is_positive.
#[test]
fn test_sign_predicates() {
    assert!(SignedInt::is_negative(-1i32));
    assert!(!SignedInt::is_positive(-1i32));

    assert!(SignedInt::is_positive(1i32));
    assert!(!SignedInt::is_negative(1i32));

    // Zero is neither positive nor negative
    assert!(!SignedInt::is_positive(0i32));
    assert!(!SignedInt::is_negative(0i32));
}

/// Test checked_abs for MIN value edge case.
#[test]
fn test_checked_abs() {
    // Normal cases work
    assert_eq!(SignedInt::checked_abs(-5i32), Some(5));
    assert_eq!(SignedInt::checked_abs(5i32), Some(5));
    assert_eq!(SignedInt::checked_abs(0i32), Some(0));

    // MIN cannot be represented as positive
    assert_eq!(SignedInt::checked_abs(i8::MIN), None);
    assert_eq!(SignedInt::checked_abs(i32::MIN), None);
    assert_eq!(SignedInt::checked_abs(i64::MIN), None);
}

/// Test checked_neg for MIN value edge case.
#[test]
fn test_checked_neg() {
    assert_eq!(SignedInt::checked_neg(5i32), Some(-5));
    assert_eq!(SignedInt::checked_neg(-5i32), Some(5));
    assert_eq!(SignedInt::checked_neg(0i32), Some(0));

    // MIN cannot be negated
    assert_eq!(SignedInt::checked_neg(i8::MIN), None);
    assert_eq!(SignedInt::checked_neg(i32::MIN), None);
}

/// Test saturating_abs.
#[test]
fn test_saturating_abs() {
    assert_eq!(SignedInt::saturating_abs(-5i32), 5);
    assert_eq!(SignedInt::saturating_abs(5i32), 5);

    // MIN saturates to MAX instead of overflowing
    assert_eq!(SignedInt::saturating_abs(i8::MIN), i8::MAX);
    assert_eq!(SignedInt::saturating_abs(i32::MIN), i32::MAX);
}

/// Test wrapping_abs.
#[test]
fn test_wrapping_abs() {
    assert_eq!(SignedInt::wrapping_abs(-5i32), 5);
    assert_eq!(SignedInt::wrapping_abs(5i32), 5);

    // MIN wraps to itself (two's complement)
    assert_eq!(SignedInt::wrapping_abs(i8::MIN), i8::MIN);
    assert_eq!(SignedInt::wrapping_abs(i32::MIN), i32::MIN);
}

/// Test wrapping_neg.
#[test]
fn test_wrapping_neg() {
    assert_eq!(SignedInt::wrapping_neg(5i32), -5);
    assert_eq!(SignedInt::wrapping_neg(-5i32), 5);
    assert_eq!(SignedInt::wrapping_neg(0i32), 0);

    // MIN wraps to itself
    assert_eq!(SignedInt::wrapping_neg(i8::MIN), i8::MIN);
}

/// Test negation via Neg trait (required by SignedInt).
#[test]
fn test_neg_trait() {
    let x: i32 = 42;
    assert_eq!(-x, -42);
    assert_eq!(-(-x), 42);

    let y: i64 = -100;
    assert_eq!(-y, 100);
}

/// Generic function test using SignedInt bound.
#[test]
fn test_generic_signed_function() {
    fn safe_abs<T: SignedInt>(val: T) -> Option<T> {
        val.checked_abs()
    }

    assert_eq!(safe_abs(-10i32), Some(10));
    assert_eq!(safe_abs(i8::MIN), None);
}

/// Test all signed types implement SignedInt.
#[test]
fn test_signed_types() {
    fn require_signed<T: SignedInt>() {}

    require_signed::<i8>();
    require_signed::<i16>();
    require_signed::<i32>();
    require_signed::<i64>();
    require_signed::<i128>();
    require_signed::<isize>();
}
