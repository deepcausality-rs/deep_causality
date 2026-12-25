/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for From trait implementations for DoubleFloat.

use deep_causality_num::{Float, Float106, ToPrimitive};

/// Both words of an exactly representable result.
///
/// Every value converted or accumulated in this file is exact in the high word — a small
/// integer, a dyadic fraction, or an integer bound — so the low word must be exactly zero.
/// A tolerance on the high word alone accepts any low word, including a wrong one.
fn assert_exact(got: Float106, want: f64) {
    assert_eq!(got.hi(), want, "high word");
    assert_eq!(
        got.lo(),
        0.0,
        "low word must be exactly zero for an exactly representable result"
    );
}

// =============================================================================
// From<f64> for DoubleFloat
// =============================================================================

#[test]
fn test_from_f64_positive() {
    let x: Float106 = 42.5_f64.into();
    assert_exact(x, 42.5);
}

#[test]
fn test_from_f64_negative() {
    let x: Float106 = (-42.5_f64).into();
    assert_exact(x, -42.5);
}

#[test]
fn test_from_f64_zero() {
    let x: Float106 = 0.0_f64.into();
    assert_eq!(x.hi(), 0.0);
    assert_eq!(x.lo(), 0.0);
}

#[test]
fn test_from_f64_very_small() {
    // Widening an f64 is exact at every magnitude, subnormals included.
    for v in [1e-300_f64, 1e300, f64::MIN_POSITIVE, f64::MAX, 5e-324] {
        assert_exact(Float106::from(v), v);
        assert_exact(Float106::from(-v), -v);
    }
}

// =============================================================================
// From<f32> for DoubleFloat
// =============================================================================

#[test]
fn test_from_f32_positive() {
    let x: Float106 = 42.5_f32.into();
    assert_exact(x, 42.5);
}

#[test]
fn test_from_f32_negative() {
    let x: Float106 = (-42.5_f32).into();
    assert_exact(x, -42.5);
}

#[test]
fn test_from_f32_zero() {
    let x: Float106 = 0.0_f32.into();
    assert_eq!(x.hi(), 0.0);
}

// =============================================================================
// From<i32> for DoubleFloat
// =============================================================================

#[test]
fn test_from_i32_positive() {
    let x: Float106 = 42_i32.into();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_i32_negative() {
    let x: Float106 = (-42_i32).into();
    assert_exact(x, -42.0);
}

#[test]
fn test_from_i32_zero() {
    let x: Float106 = 0_i32.into();
    assert_eq!(x.hi(), 0.0);
}

#[test]
fn test_from_i32_max() {
    let x: Float106 = i32::MAX.into();
    assert_exact(x, i32::MAX as f64);
}

#[test]
fn test_from_i32_min() {
    let x: Float106 = i32::MIN.into();
    assert_exact(x, i32::MIN as f64);
}

// =============================================================================
// From<i64> for DoubleFloat
// =============================================================================

#[test]
fn test_from_i64_positive() {
    let x: Float106 = 42_i64.into();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_i64_negative() {
    let x: Float106 = (-42_i64).into();
    assert_exact(x, -42.0);
}

#[test]
fn test_from_i64_zero() {
    let x: Float106 = 0_i64.into();
    assert_eq!(x.hi(), 0.0);
}

// =============================================================================
// From<u32> for DoubleFloat
// =============================================================================

#[test]
fn test_from_u32_positive() {
    let x: Float106 = 42_u32.into();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_u32_zero() {
    let x: Float106 = 0_u32.into();
    assert_eq!(x.hi(), 0.0);
}

#[test]
fn test_from_u32_max() {
    let x: Float106 = u32::MAX.into();
    assert_exact(x, u32::MAX as f64);
}

// =============================================================================
// From<u64> for DoubleFloat
// =============================================================================

#[test]
fn test_from_u64_positive() {
    let x: Float106 = 42_u64.into();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_u64_zero() {
    let x: Float106 = 0_u64.into();
    assert_eq!(x.hi(), 0.0);
}

// =============================================================================
// From<DoubleFloat> for f64
// =============================================================================

#[test]
fn test_to_f64_positive() {
    // 42.5 is exactly representable, so widening and narrowing must return it unchanged.
    let x = Float106::from(42.5);
    let y: f64 = x.into();
    assert_eq!(y, 42.5);
    // The round trip is the identity on every exactly representable f64.
    for v in [
        42.5_f64,
        0.5,
        1.0,
        -1.0,
        1e-300,
        1e300,
        f64::MAX,
        f64::MIN_POSITIVE,
    ] {
        let back: f64 = Float106::from(v).into();
        assert_eq!(back, v, "round trip at {v}");
    }
}

#[test]
fn test_to_f64_negative() {
    let x = Float106::from(-42.5);
    let y: f64 = x.into();
    assert_eq!(y, -42.5);
    for v in [-42.5_f64, -0.5, -1e-300, -1e300, f64::MIN] {
        let back: f64 = Float106::from(v).into();
        assert_eq!(back, v, "round trip at {v}");
    }
}

#[test]
fn test_to_f64_zero() {
    let x = Float106::from(0.0);
    let y: f64 = x.into();
    assert_eq!(y, 0.0);
}

// =============================================================================
// From<DoubleFloat> for f32
// =============================================================================

#[test]
fn test_to_f32_positive() {
    // 42.5 is exactly representable in f32, so the narrowing is exact, not approximate.
    let x = Float106::from(42.5);
    let y: f32 = x.into();
    assert_eq!(y, 42.5_f32);
    for v in [42.5_f32, 0.5, 1.0, 1024.0, f32::MIN_POSITIVE] {
        let back: f32 = Float106::from(v as f64).into();
        assert_eq!(back, v, "narrowing at {v}");
    }
}

#[test]
fn test_to_f32_negative() {
    let x = Float106::from(-42.5);
    let y: f32 = x.into();
    assert_eq!(y, -42.5_f32);
}

#[test]
fn test_to_f32_zero() {
    let x = Float106::from(0.0);
    let y: f32 = x.into();
    assert_eq!(y, 0.0_f32);
}

/// Two values either side of a midpoint of two neighbouring `f32`, told apart by the low word
/// alone. `1 + 2^-24` is half way between `1` and `1 + 2^-23`.
#[test]
fn test_to_f32_rounds_the_whole_value() {
    let next = 1.0 + f32::EPSILON;
    let midpoint = 1.0 + 2f64.powi(-24);
    let cases = [
        (midpoint, 1e-20, next),
        (midpoint, -1e-20, 1.0),
        (midpoint, 0.0, 1.0), // ties to even
        // Half way between 1 + 2^-23 and 1 + 2^-22, where the even neighbour is the upper one.
        (1.0 + 3.0 * 2f64.powi(-24), -1e-20, next),
        (1.0 + 3.0 * 2f64.powi(-24), 1e-20, 1.0 + 2.0 * f32::EPSILON),
    ];
    for (hi, lo, want) in cases {
        for sign in [1.0, -1.0] {
            let x = Float106::from_raw(sign * hi, sign * lo);
            assert_eq!(
                f32::from(x),
                sign as f32 * want,
                "({hi:e}, {lo:e}) * {sign}"
            );
            assert_eq!(x.to_f32(), Some(sign as f32 * want));
        }
    }
    assert_eq!(f32::from(Float106::from(f64::INFINITY)), f32::INFINITY);
    assert_eq!(f32::from(Float106::from(1e300)), f32::INFINITY);
    assert!(f32::from(<Float106 as Float>::nan()).is_nan());
}

/// Every 64-bit integer fits the 106 bits, and comes back unchanged.
#[test]
fn test_from_64_bit_integers_is_exact() {
    for n in [
        i64::MIN,
        i64::MIN + 1,
        -(1 << 53) - 1,
        (1 << 53) + 1,
        i64::MAX,
    ] {
        assert_eq!(Float106::from(n).to_i64(), Some(n), "{n}");
    }
    for n in [(1 << 53) + 1, u64::MAX - 1, u64::MAX] {
        assert_eq!(Float106::from(n).to_u64(), Some(n), "{n}");
    }
    // 2^53 + 1 is the first integer an f64 skips.
    let x = Float106::from((1u64 << 53) + 1);
    assert_eq!((x.hi(), x.lo()), (2f64.powi(53), 1.0));
}

#[test]
fn test_to_f32_just_below_a_tie() {
    // 1 + 3·2^-24 is half way between two f32 values, and its tie goes up. The largest f64 below it
    // plus a small positive low word is still below it, so the answer is the lower neighbour.
    let tie = 1.0 + 3.0 * 2f64.powi(-24);
    let below = 1.0 + f32::EPSILON;
    let above = 1.0 + 2.0 * f32::EPSILON;
    assert_eq!(f32::from(Float106::from(tie)), above);
    assert_eq!(f32::from(Float106::new(tie.next_down(), 1e-17)), below);
    assert_eq!(f32::from(-Float106::new(tie.next_down(), 1e-17)), -below);
}

/// Every `i8` is held exactly.
#[test]
fn test_from_i8_is_exact() {
    for n in i8::MIN..=i8::MAX {
        assert_exact(Float106::from(n), f64::from(n));
    }
}
