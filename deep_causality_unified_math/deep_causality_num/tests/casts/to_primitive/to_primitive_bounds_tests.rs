/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The first value past each wide integer target is refused, not saturated.

use deep_causality_num::ToPrimitive;

#[test]
fn test_two_to_the_64_is_not_a_u64() {
    let beyond = 18_446_744_073_709_551_616.0f64;
    assert_eq!(beyond.to_u64(), None);
    assert_eq!((beyond as f32).to_u64(), None);
    assert_eq!(
        18_446_744_073_709_549_568.0f64.to_u64(),
        Some(18_446_744_073_709_549_568)
    );
}

#[test]
fn test_two_to_the_63_is_not_an_i64() {
    let beyond = 9_223_372_036_854_775_808.0f64;
    assert_eq!(beyond.to_i64(), None);
    assert_eq!((-beyond).to_i64(), Some(i64::MIN));
    assert_eq!((beyond as f32).to_i64(), None);
}

#[test]
fn test_the_128_bit_edges() {
    assert_eq!(3.402_823_669_209_385e38f64.to_u128(), None);
    assert_eq!(1.701_411_834_604_692_3e38f64.to_i128(), None);
    assert_eq!((-1.701_411_834_604_692_3e38f64).to_i128(), Some(i128::MIN));
    // 2^127 is out of range for i128 and in range for u128.
    assert_eq!(1.701_411_834_604_692_3e38f64.to_u128(), Some(1u128 << 127));
}

#[test]
fn test_the_narrow_targets_keep_their_exact_maxima() {
    assert_eq!(255.0f64.to_u8(), Some(255));
    assert_eq!(256.0f64.to_u8(), None);
    assert_eq!(4_294_967_295.0f64.to_u32(), Some(u32::MAX));
    assert_eq!(4_294_967_296.0f64.to_u32(), None);
}

/// Both floats at the ends of a target's range.
///
/// `$past` is `MAX + 1`, a power of two and therefore exact in either float. Its predecessor is the
/// largest float below it and truncates to an integer the target holds, for targets wider than the
/// significand. `MIN` is exact as well, and the next float below it is refused.
macro_rules! assert_wide_target {
    ($float:ty, $to:ident, $dst:ty, $past:expr, $last:expr) => {{
        let past: $float = $past;
        assert_eq!(past.$to(), None);
        assert_eq!(past.next_up().$to(), None);
        assert_eq!(past.next_down().$to(), Some($last));
        if <$dst>::MIN != 0 {
            assert_eq!((-past).$to(), Some(<$dst>::MIN));
            assert_eq!((-past).next_down().$to(), None);
            // The float above MIN mirrors the float below MAX + 1.
            assert_eq!(
                (-past).next_up().$to(),
                Some(<$dst>::MIN + (<$dst>::MAX - $last) + 1)
            );
        }
    }};
}

#[test]
fn test_wide_targets_accept_the_last_float_in_range() {
    let p = |k: i32| 2.0f64.powi(k);
    let q = |k: i32| 2.0f32.powi(k);
    // One f64 step below 2^k is 2^(k-53); one f32 step is 2^(k-24).
    assert_wide_target!(f64, to_i64, i64, p(63), i64::MAX - ((1 << 10) - 1));
    assert_wide_target!(f64, to_u64, u64, p(64), u64::MAX - ((1 << 11) - 1));
    assert_wide_target!(f64, to_i128, i128, p(127), i128::MAX - ((1 << 74) - 1));
    assert_wide_target!(f64, to_u128, u128, p(128), u128::MAX - ((1 << 75) - 1));
    assert_wide_target!(f32, to_i32, i32, q(31), i32::MAX - ((1 << 7) - 1));
    assert_wide_target!(f32, to_u32, u32, q(32), u32::MAX - ((1 << 8) - 1));
    assert_wide_target!(f32, to_i64, i64, q(63), i64::MAX - ((1 << 39) - 1));
    assert_wide_target!(f32, to_u64, u64, q(64), u64::MAX - ((1 << 40) - 1));
    assert_wide_target!(f32, to_i128, i128, q(127), i128::MAX - ((1 << 103) - 1));
    // 2^128 is past f32::MAX, so the largest finite f32 is the last value in range.
    assert_eq!(f32::MAX.to_u128(), Some(u128::MAX - ((1 << 104) - 1)));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn test_pointer_width_targets_accept_the_last_float_in_range() {
    let p = |k: i32| 2.0f64.powi(k);
    let q = |k: i32| 2.0f32.powi(k);
    assert_wide_target!(f64, to_isize, isize, p(63), isize::MAX - ((1 << 10) - 1));
    assert_wide_target!(f64, to_usize, usize, p(64), usize::MAX - ((1 << 11) - 1));
    assert_wide_target!(f32, to_isize, isize, q(63), isize::MAX - ((1 << 39) - 1));
    assert_wide_target!(f32, to_usize, usize, q(64), usize::MAX - ((1 << 40) - 1));
}

/// Targets the float holds exactly: both ends convert, one integer beyond is refused, and a
/// fraction inside the range truncates toward zero.
macro_rules! assert_narrow_target {
    ($float:ty, $to:ident, $dst:ty) => {{
        let max = <$float>::from(<$dst>::MAX);
        let min = <$float>::from(<$dst>::MIN);
        assert_eq!(max.$to(), Some(<$dst>::MAX));
        assert_eq!((max + 1.0).$to(), None);
        assert_eq!((max + 2.0).$to(), None);
        assert_eq!((max - 0.5).$to(), Some(<$dst>::MAX - 1));
        assert_eq!(min.$to(), Some(<$dst>::MIN));
        assert_eq!((min - 1.0).$to(), None);
        assert_eq!((min - 2.0).$to(), None);
        assert_eq!(
            (min + 1.5).$to(),
            Some(<$dst>::MIN + if min < 0.0 { 2 } else { 1 })
        );
        assert_eq!(<$float>::NAN.$to(), None);
        assert_eq!(<$float>::INFINITY.$to(), None);
        assert_eq!(<$float>::NEG_INFINITY.$to(), None);
    }};
}

#[test]
fn test_narrow_targets_at_both_ends_and_inside() {
    assert_narrow_target!(f64, to_i8, i8);
    assert_narrow_target!(f64, to_i16, i16);
    assert_narrow_target!(f64, to_i32, i32);
    assert_narrow_target!(f64, to_u8, u8);
    assert_narrow_target!(f64, to_u16, u16);
    assert_narrow_target!(f64, to_u32, u32);
    assert_narrow_target!(f32, to_i8, i8);
    assert_narrow_target!(f32, to_i16, i16);
    assert_narrow_target!(f32, to_u8, u8);
    assert_narrow_target!(f32, to_u16, u16);
}

/// Truncation, as against rounding or flooring, at every target of both floats.
#[test]
fn test_fractions_truncate_toward_zero() {
    macro_rules! assert_truncates {
        ($($to:ident)*; $($signed:ident)*) => {
            $(
                assert_eq!(2.75f64.$to(), Some(2), stringify!($to));
                assert_eq!(2.75f32.$to(), Some(2), stringify!($to));
                assert_eq!(0.99f64.$to(), Some(0), stringify!($to));
            )*
            $(
                assert_eq!((-2.75f64).$signed(), Some(-2), stringify!($signed));
                assert_eq!((-2.75f32).$signed(), Some(-2), stringify!($signed));
                assert_eq!((-0.99f64).$signed(), Some(0), stringify!($signed));
            )*
        };
    }
    assert_truncates!(
        to_isize to_i8 to_i16 to_i32 to_i64 to_i128 to_usize to_u8 to_u16 to_u32 to_u64 to_u128;
        to_isize to_i8 to_i16 to_i32 to_i64 to_i128
    );
}
