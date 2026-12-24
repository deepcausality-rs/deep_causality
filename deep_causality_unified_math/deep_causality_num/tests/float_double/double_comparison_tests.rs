/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for comparison operations on DoubleFloat.

use deep_causality_num::Float106;
use std::cmp::Ordering;

// =============================================================================
// PartialEq Tests
// =============================================================================

#[test]
fn test_eq_same() {
    let a = Float106::from(42.0);
    let b = Float106::from(42.0);
    assert_eq!(a, b);
}

#[test]
fn test_eq_different_hi() {
    let a = Float106::from(42.0);
    let b = Float106::from(43.0);
    assert_ne!(a, b);
}

#[test]
fn test_eq_different_lo() {
    let a = Float106::new(42.0, 1e-20);
    let b = Float106::new(42.0, 2e-20);
    assert_ne!(a, b);
}

#[test]
fn test_eq_zero() {
    let a = Float106::from(0.0);
    let b = Float106::from(0.0);
    assert_eq!(a, b);
}

// =============================================================================
// PartialEq<f64> Tests
// =============================================================================

#[test]
fn test_eq_f64_same() {
    let a = Float106::from(42.0);
    assert!(a == 42.0_f64);
}

#[test]
fn test_eq_f64_different() {
    let a = Float106::from(42.0);
    assert!(a != 43.0_f64);
}

#[test]
fn test_eq_f64_with_lo() {
    // If lo != 0, should not equal bare f64
    let a = Float106::new(42.0, 1e-20);
    assert!(a != 42.0_f64);
}

// =============================================================================
// f64 PartialEq<DoubleFloat> Tests
// =============================================================================

#[test]
fn test_f64_eq_doublefloat_same() {
    let a = Float106::from(42.0);
    assert!(42.0_f64 == a);
}

#[test]
fn test_f64_eq_doublefloat_different() {
    let a = Float106::from(42.0);
    assert!(43.0_f64 != a);
}

// =============================================================================
// PartialOrd Tests
// =============================================================================

#[test]
fn test_partial_cmp_equal() {
    let a = Float106::from(42.0);
    let b = Float106::from(42.0);
    assert_eq!(a.partial_cmp(&b), Some(Ordering::Equal));
}

#[test]
fn test_partial_cmp_less_by_hi() {
    let a = Float106::from(41.0);
    let b = Float106::from(42.0);
    assert_eq!(a.partial_cmp(&b), Some(Ordering::Less));
}

#[test]
fn test_partial_cmp_greater_by_hi() {
    let a = Float106::from(43.0);
    let b = Float106::from(42.0);
    assert_eq!(a.partial_cmp(&b), Some(Ordering::Greater));
}

#[test]
fn test_partial_cmp_equal_hi_less_lo() {
    let a = Float106::new(42.0, 1e-20);
    let b = Float106::new(42.0, 2e-20);
    assert_eq!(a.partial_cmp(&b), Some(Ordering::Less));
}

#[test]
fn test_partial_cmp_equal_hi_greater_lo() {
    let a = Float106::new(42.0, 3e-20);
    let b = Float106::new(42.0, 2e-20);
    assert_eq!(a.partial_cmp(&b), Some(Ordering::Greater));
}

// =============================================================================
// PartialOrd operator tests
// =============================================================================

#[test]
fn test_lt_by_hi() {
    let a = Float106::from(41.0);
    let b = Float106::from(42.0);
    assert!(a < b);
}

#[test]
fn test_lt_by_lo() {
    let a = Float106::new(42.0, 1e-20);
    let b = Float106::new(42.0, 2e-20);
    assert!(a < b);
}

#[test]
fn test_le_less() {
    let a = Float106::from(41.0);
    let b = Float106::from(42.0);
    assert!(a <= b);
}

#[test]
fn test_le_equal() {
    let a = Float106::from(42.0);
    let b = Float106::from(42.0);
    assert!(a <= b);
}

#[test]
fn test_gt_by_hi() {
    let a = Float106::from(43.0);
    let b = Float106::from(42.0);
    assert!(a > b);
}

#[test]
fn test_gt_by_lo() {
    let a = Float106::new(42.0, 3e-20);
    let b = Float106::new(42.0, 2e-20);
    assert!(a > b);
}

#[test]
fn test_ge_greater() {
    let a = Float106::from(43.0);
    let b = Float106::from(42.0);
    assert!(a >= b);
}

#[test]
fn test_ge_equal() {
    let a = Float106::from(42.0);
    let b = Float106::from(42.0);
    assert!(a >= b);
}

// =============================================================================
// PartialOrd<f64> Tests
// =============================================================================

#[test]
fn test_partial_cmp_f64_less() {
    let a = Float106::from(41.0);
    assert_eq!(a.partial_cmp(&42.0_f64), Some(Ordering::Less));
}

#[test]
fn test_partial_cmp_f64_equal() {
    let a = Float106::from(42.0);
    assert_eq!(a.partial_cmp(&42.0_f64), Some(Ordering::Equal));
}

#[test]
fn test_partial_cmp_f64_greater() {
    let a = Float106::from(43.0);
    assert_eq!(a.partial_cmp(&42.0_f64), Some(Ordering::Greater));
}

// =============================================================================
// f64 PartialOrd<DoubleFloat> Tests
// =============================================================================

#[test]
fn test_f64_partial_cmp_doublefloat_less() {
    let a = Float106::from(42.0);
    assert_eq!(41.0_f64.partial_cmp(&a), Some(Ordering::Less));
}

#[test]
fn test_f64_partial_cmp_doublefloat_equal() {
    let a = Float106::from(42.0);
    assert_eq!(42.0_f64.partial_cmp(&a), Some(Ordering::Equal));
}

#[test]
fn test_f64_partial_cmp_doublefloat_greater() {
    let a = Float106::from(42.0);
    assert_eq!(43.0_f64.partial_cmp(&a), Some(Ordering::Greater));
}

// =============================================================================
// Every operator over every order of the two words
// =============================================================================

/// Values in increasing order. Neighbours differ in the high word, in the low word, or in both
/// with the low words the other way round.
#[test]
fn test_every_operator_agrees_with_the_order_of_the_values() {
    let ascending = [
        Float106::from(f64::NEG_INFINITY),
        Float106::new(-42.0, -1e-20),
        Float106::from(-42.0),
        Float106::from(0.0),
        Float106::new(41.0, 3e-20),
        Float106::new(42.0, -1e-20),
        Float106::from(42.0),
        Float106::new(42.0, 1e-20),
        Float106::new(43.0, -1e-20),
        Float106::from(f64::INFINITY),
    ];
    for (i, a) in ascending.iter().enumerate() {
        for (j, b) in ascending.iter().enumerate() {
            assert_eq!(a.partial_cmp(b), i.partial_cmp(&j), "{a:?} cmp {b:?}");
            assert_eq!(a == b, i == j, "{a:?} == {b:?}");
            assert_eq!(a < b, i < j, "{a:?} < {b:?}");
            assert_eq!(a <= b, i <= j, "{a:?} <= {b:?}");
            assert_eq!(a > b, i > j, "{a:?} > {b:?}");
            assert_eq!(a >= b, i >= j, "{a:?} >= {b:?}");
        }
    }
}

#[test]
fn test_f64_comparisons_see_the_low_word() {
    let above = Float106::new(42.0, 1e-20);
    assert!(42.0_f64 != above);
    assert_eq!(above.partial_cmp(&42.0_f64), Some(Ordering::Greater));
    assert_eq!(42.0_f64.partial_cmp(&above), Some(Ordering::Less));
}

#[test]
fn test_nan_is_unordered() {
    let nan = Float106::from(f64::NAN);
    for x in [nan, Float106::from(1.0), Float106::from(f64::INFINITY)] {
        assert_eq!(nan.partial_cmp(&x), None);
        assert_eq!(x.partial_cmp(&nan), None);
        for holds in [nan < x, nan <= x, nan > x, nan >= x, nan == x] {
            assert!(!holds, "NaN against {x:?}");
        }
    }
}

#[test]
fn test_the_two_zeros_are_equal() {
    let (pos, neg) = (Float106::from(0.0), Float106::from(-0.0));
    assert_eq!(pos, neg);
    assert_eq!(pos.partial_cmp(&neg), Some(Ordering::Equal));
}
