/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for ToPrimitive, FromPrimitive, NumCast, and iterator traits on DoubleFloat.

use deep_causality_num::{Float106, FromPrimitive, ToPrimitive};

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
// ToPrimitive Tests - Signed Integers
// =============================================================================

#[test]
fn test_to_isize() {
    let x = Float106::from(42.0);
    assert_eq!(ToPrimitive::to_isize(&x), Some(42));
}

#[test]
fn test_to_isize_negative() {
    let x = Float106::from(-42.0);
    assert_eq!(ToPrimitive::to_isize(&x), Some(-42));
}

#[test]
fn test_to_i8() {
    let x = Float106::from(42.0);
    assert_eq!(ToPrimitive::to_i8(&x), Some(42));
}

#[test]
fn test_to_i8_negative() {
    let x = Float106::from(-42.0);
    assert_eq!(ToPrimitive::to_i8(&x), Some(-42));
}

#[test]
fn test_to_i16() {
    let x = Float106::from(1000.0);
    assert_eq!(ToPrimitive::to_i16(&x), Some(1000));
}

#[test]
fn test_to_i32() {
    let x = Float106::from(100000.0);
    assert_eq!(ToPrimitive::to_i32(&x), Some(100000));
}

#[test]
fn test_to_i64() {
    let x = Float106::from(1e15);
    assert_eq!(ToPrimitive::to_i64(&x), Some(1000000000000000));
}

#[test]
fn test_to_i128() {
    let x = Float106::from(1e15);
    assert_eq!(ToPrimitive::to_i128(&x), Some(1000000000000000));
}

#[test]
fn test_to_i128_accepts_the_exact_positive_boundary() {
    let x = Float106::from_i128(i128::MAX).unwrap();
    assert_eq!(x.to_i128(), Some(i128::MAX));
}

// =============================================================================
// ToPrimitive Tests - Unsigned Integers
// =============================================================================

#[test]
fn test_to_usize() {
    let x = Float106::from(42.0);
    assert_eq!(ToPrimitive::to_usize(&x), Some(42));
}

#[test]
fn test_to_u8() {
    let x = Float106::from(200.0);
    assert_eq!(ToPrimitive::to_u8(&x), Some(200));
}

#[test]
fn test_to_u16() {
    let x = Float106::from(60000.0);
    assert_eq!(ToPrimitive::to_u16(&x), Some(60000));
}

#[test]
fn test_to_u32() {
    let x = Float106::from(4000000000.0);
    assert_eq!(ToPrimitive::to_u32(&x), Some(4000000000));
}

#[test]
fn test_to_u64() {
    let x = Float106::from(1e15);
    assert_eq!(ToPrimitive::to_u64(&x), Some(1000000000000000));
}

#[test]
fn test_to_u128() {
    let x = Float106::from(1e15);
    assert_eq!(ToPrimitive::to_u128(&x), Some(1000000000000000));
}

#[test]
fn test_to_u128_accepts_the_exact_positive_boundary_and_rejects_negative_fraction() {
    let x = Float106::from_u128(u128::MAX).unwrap();
    assert_eq!(x.to_u128(), Some(u128::MAX));
    assert_eq!(Float106::new(-0.5, 0.0).to_u64(), None);
    assert_eq!(Float106::new(-0.5, 0.0).to_u128(), None);
}

// =============================================================================
// ToPrimitive Tests - Floats
// =============================================================================

#[test]
fn test_to_f32() {
    let x = Float106::from(42.5);
    assert_eq!(ToPrimitive::to_f32(&x), Some(42.5_f32));
}

#[test]
fn test_to_f64() {
    let x = Float106::from(42.5);
    assert_eq!(ToPrimitive::to_f64(&x), Some(42.5_f64));
}

// =============================================================================
// FromPrimitive Tests - Signed Integers
// =============================================================================

#[test]
fn test_from_i64() {
    let x = Float106::from_i64(42).unwrap();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_i64_negative() {
    let x = Float106::from_i64(-42).unwrap();
    assert_exact(x, -42.0);
}

#[test]
fn test_from_isize() {
    let x = Float106::from_isize(42).unwrap();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_i8() {
    let x = Float106::from_i8(42).unwrap();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_i16() {
    let x = Float106::from_i16(1000).unwrap();
    assert_exact(x, 1000.0);
}

#[test]
fn test_from_i32() {
    let x = Float106::from_i32(100000).unwrap();
    assert_exact(x, 100000.0);
}

#[test]
fn test_from_i128() {
    let x = Float106::from_i128(1000000).unwrap();
    assert_exact(x, 1000000.0);
}

// =============================================================================
// FromPrimitive Tests - Unsigned Integers
// =============================================================================

#[test]
fn test_from_u64() {
    let x = Float106::from_u64(42).unwrap();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_usize() {
    let x = Float106::from_usize(42).unwrap();
    assert_exact(x, 42.0);
}

#[test]
fn test_from_u8() {
    let x = Float106::from_u8(200).unwrap();
    assert_exact(x, 200.0);
}

#[test]
fn test_from_u16() {
    let x = Float106::from_u16(60000).unwrap();
    assert_exact(x, 60000.0);
}

#[test]
fn test_from_u32() {
    let x = Float106::from_u32(100000).unwrap();
    assert_exact(x, 100000.0);
}

#[test]
fn test_from_u128() {
    let x = Float106::from_u128(1000000).unwrap();
    assert_exact(x, 1000000.0);
}

// =============================================================================
// FromPrimitive Tests - Floats
// =============================================================================

#[test]
fn test_from_f32() {
    let x = Float106::from_f32(42.5_f32).unwrap();
    assert_exact(x, 42.5);
}

#[test]
fn test_from_f64_primitive() {
    let x = <Float106 as FromPrimitive>::from_f64(42.5).unwrap();
    assert_exact(x, 42.5);
}

// =============================================================================
// Sum Trait Tests
// =============================================================================

#[test]
fn test_sum_owned() {
    let values = vec![
        Float106::from(1.0),
        Float106::from(2.0),
        Float106::from(3.0),
    ];
    let sum: Float106 = values.into_iter().sum();
    assert_exact(sum, 6.0);
}

#[test]
fn test_sum_borrowed() {
    let values = [
        Float106::from(1.0),
        Float106::from(2.0),
        Float106::from(3.0),
    ];
    let sum: Float106 = values.iter().sum();
    assert_exact(sum, 6.0);
}

#[test]
fn test_sum_empty() {
    let values: Vec<Float106> = vec![];
    let sum: Float106 = values.into_iter().sum();
    assert_eq!(sum.hi(), 0.0);
}

// =============================================================================
// Product Trait Tests
// =============================================================================

#[test]
fn test_product_owned() {
    let values = vec![
        Float106::from(2.0),
        Float106::from(3.0),
        Float106::from(4.0),
    ];
    let product: Float106 = values.into_iter().product();
    assert_exact(product, 24.0);
}

#[test]
fn test_product_borrowed() {
    let values = [
        Float106::from(2.0),
        Float106::from(3.0),
        Float106::from(4.0),
    ];
    let product: Float106 = values.iter().product();
    assert_exact(product, 24.0);
}

#[test]
fn test_product_empty() {
    let values: Vec<Float106> = vec![];
    let product: Float106 = values.into_iter().product();
    assert_eq!(product.hi(), 1.0);
}

// The integer crossings are exact past 2⁵³ in both directions.

#[test]
fn test_from_u64_keeps_every_bit() {
    let just_past = (1u64 << 53) + 1;
    let x = Float106::from_u64(just_past).unwrap();
    assert_eq!(x.to_u64(), Some(just_past));
    let max = Float106::from_u64(u64::MAX).unwrap();
    assert_eq!(max.to_u64(), Some(u64::MAX));
    assert_eq!(max.to_u128(), Some(u64::MAX as u128));
    assert_eq!(Float106::from_u64(0).unwrap().to_u64(), Some(0));
}

#[test]
fn test_from_i64_keeps_every_bit_and_the_sign() {
    for n in [
        i64::MIN,
        i64::MIN + 1,
        -((1i64 << 53) + 1),
        -1,
        0,
        1,
        (1i64 << 53) + 1,
        i64::MAX,
    ] {
        let x = Float106::from_i64(n).unwrap();
        assert_eq!(x.to_i64(), Some(n), "{n}");
        assert_eq!(x.to_i128(), Some(n as i128), "{n}");
    }
}

#[test]
fn test_from_u128_is_exact_below_two_to_the_106() {
    for n in [(1u128 << 100) + 1, (1u128 << 105) + 12345, 1u128 << 106] {
        let x = Float106::from_u128(n).unwrap();
        assert_eq!(x.to_u128(), Some(n), "{n}");
    }
    let x = Float106::from_u128(u128::MAX).unwrap();
    assert!(ToPrimitive::to_f64(&x).unwrap() >= 3.4e38);
    assert_eq!(
        Float106::from_i128(i128::MIN).unwrap().to_i128(),
        Some(i128::MIN)
    );
}

#[test]
fn test_integer_conversion_truncates_the_whole_value() {
    // hi = 3, lo just below zero: the value is below 3 and truncates to 2.
    let x = Float106::new(3.0, -1e-19);
    assert_eq!(x.to_u64(), Some(2));
    assert_eq!(x.to_i32(), Some(2));
    // hi = 2, lo just above one: the value is 3.0000…1 and truncates to 3.
    let y = Float106::new(2.0, 1.0 + 1e-17);
    assert_eq!(y.to_u64(), Some(3));
    assert_eq!(Float106::from(-0.5).to_i8(), Some(0));
    assert_eq!(Float106::from(-1.5).to_u8(), None);
    assert_eq!(Float106::from(300.0).to_u8(), None);
}

#[test]
fn test_to_f64_carries_the_low_half() {
    let y = Float106::new(1.0, 2e-16);
    assert_eq!(ToPrimitive::to_f64(&y), Some(1.0 + 2e-16));
    assert_eq!(ToPrimitive::to_f64(&Float106::new(1.0, 1e-17)), Some(1.0));
}

#[test]
fn test_num_cast_is_exact_on_integers() {
    let cast =
        |n: u64| <Float106 as deep_causality_num::NumCast>::from(n).expect("every u64 is in range");
    for n in [0, 42, (1 << 53) - 1, 1 << 53, (1 << 53) + 1, u64::MAX] {
        assert_eq!(cast(n).to_u64(), Some(n), "{n}");
    }
    for n in [i64::MIN, -(1 << 53) - 1, -(1 << 53), -42] {
        let x = <Float106 as deep_causality_num::NumCast>::from(n).expect("every i64 is in range");
        assert_eq!(x.to_i64(), Some(n), "{n}");
    }
    let max =
        <Float106 as deep_causality_num::NumCast>::from(u128::MAX).expect("u128::MAX is in range");
    assert_eq!(max.to_u128(), Some(u128::MAX));
}

#[test]
fn test_num_cast_of_floats_keeps_the_f64_value() {
    for v in [0.1, -2.75, 1e300, -1e300, f64::INFINITY, f64::NEG_INFINITY] {
        assert_exact(
            <Float106 as deep_causality_num::NumCast>::from(v).expect("a float is in range"),
            v,
        );
    }
    let nan =
        <Float106 as deep_causality_num::NumCast>::from(f64::NAN).expect("NaN converts to NaN");
    assert!(nan.is_nan());
}

/// The bounds of every integer target, each with the first integer past it.
#[test]
fn test_integer_conversions_stop_at_the_bounds_of_the_target() {
    macro_rules! bounds {
        ($($t:ident $to:ident)*) => {$(
            let max = Float106::from_i128($t::MAX as i128).expect("in range");
            let min = Float106::from_i128($t::MIN as i128).expect("in range");
            let one = Float106::from(1.0);
            assert_eq!(max.$to(), Some($t::MAX));
            assert_eq!(min.$to(), Some($t::MIN));
            assert_eq!((max + one).$to(), None, "{} + 1", $t::MAX);
            assert_eq!((min - one).$to(), None, "{} - 1", $t::MIN);
            // The fraction above the last integer is truncated away.
            assert_eq!((max + Float106::from(0.5)).$to(), Some($t::MAX));
        )*};
    }
    bounds!(i8 to_i8 i16 to_i16 i32 to_i32 i64 to_i64 isize to_isize
        u8 to_u8 u16 to_u16 u32 to_u32 u64 to_u64 usize to_usize);
}

#[test]
fn test_128_bit_conversions_near_the_bounds() {
    let d = Float106::from;
    let two_127 = d(2f64.powi(127));
    let two_128 = d(2f64.powi(128));
    // 2^127 - 1 and 2^128 - 1 fit the pair exactly; the powers themselves are out of range.
    assert_eq!((two_127 - d(1.0)).to_i128(), Some(i128::MAX));
    assert_eq!((two_127 - d(2.0)).to_i128(), Some(i128::MAX - 1));
    assert_eq!((-two_127 + d(1.0)).to_i128(), Some(i128::MIN + 1));
    assert_eq!((two_128 - d(2.0)).to_u128(), Some(u128::MAX - 1));
    assert_eq!((two_128 - d(4096.0)).to_u128(), Some(u128::MAX - 4095));
    assert_eq!((two_127 + d(1.0)).to_u128(), Some((1 << 127) + 1));
    assert_eq!((two_127 * 1.5).to_i128(), None);
    assert_eq!((-two_127 - d(1.0)).to_i128(), None);
    assert_eq!((two_128 * 1.5).to_u128(), None);
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(d(v).to_i128(), None, "{v}");
        assert_eq!(d(v).to_u128(), None, "{v}");
    }
}

#[test]
fn test_to_f64_is_the_high_word() {
    // Just above one, where the spacing of f64 doubles.
    for lo in [1e-16, -5e-17] {
        let x = Float106::from_raw(1.0, lo);
        assert_eq!(deep_causality_num::ToPrimitive::to_f64(&x), Some(1.0));
    }
}

#[test]
fn test_is_one_reads_both_words() {
    use deep_causality_num::One;
    assert!(Float106::from(1.0).is_one());
    assert!(!Float106::from_raw(1.0, 1e-20).is_one());
    assert!(!Float106::from(2.0).is_one());
}
