/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every integer source against every integer target, at every boundary of either type.
//!
//! The reference is `core`'s `TryFrom`, which refuses exactly the values outside the target's
//! range. `ToPrimitive`, `FromPrimitive`, `NumCast` and their `Wrapping` forms must all agree
//! with it.

use core::num::Wrapping;
use deep_causality_num::{FromPrimitive, NumCast, ToPrimitive};

/// Every representable value one below, at, and one above each power of two that bounds an
/// integer type, with both signs, plus the extremes of the 128-bit types and a mixed bit pattern.
fn edges<S: TryFrom<u128> + TryFrom<i128>>() -> Vec<S> {
    let mut magnitudes = vec![0u128, 1, 42, u128::MAX - 1, u128::MAX];
    for k in [7, 8, 15, 16, 31, 32, 63, 64, 127] {
        let p = 1u128 << k;
        magnitudes.extend([p - 1, p, p + 1]);
    }
    magnitudes.push(0x0123_4567_89AB_CDEF_FEDC_BA98_7654_3210);
    let negatives = magnitudes
        .iter()
        .filter_map(|&m| 0i128.checked_sub_unsigned(m))
        .filter_map(|n| S::try_from(n).ok());
    magnitudes
        .iter()
        .filter_map(|&m| S::try_from(m).ok())
        .chain(negatives)
        .collect()
}

/// The mathematical answer: the same integer in the target type, or `None` if it is out of range.
fn exact<S, T: TryFrom<S>>(v: S) -> Option<T> {
    T::try_from(v).ok()
}

macro_rules! assert_source {
    ($src:ty, $from:ident => $($dst:ty, $to:ident;)*) => {
        let sources = edges::<$src>();
        assert!(sources.contains(&<$src>::MIN) && sources.contains(&<$src>::MAX));
        for v in sources {
            $(
                let want: Option<$dst> = exact(v);
                let pair = concat!(stringify!($src), " -> ", stringify!($dst));
                assert_eq!(v.$to(), want, "ToPrimitive {pair} at {v}");
                assert_eq!(<$dst>::$from(v), want, "FromPrimitive {pair} at {v}");
                assert_eq!(<$dst as NumCast>::from(v), want, "NumCast {pair} at {v}");
                assert_eq!(Wrapping(v).$to(), want, "Wrapping source {pair} at {v}");
                assert_eq!(
                    Wrapping::<$dst>::$from(v),
                    want.map(Wrapping),
                    "Wrapping target {pair} at {v}"
                );
            )*
        }
    };
}

macro_rules! test_source {
    ($name:ident, $src:ty, $from:ident) => {
        #[test]
        fn $name() {
            assert_source! { $src, $from =>
                isize, to_isize;
                i8, to_i8;
                i16, to_i16;
                i32, to_i32;
                i64, to_i64;
                i128, to_i128;
                usize, to_usize;
                u8, to_u8;
                u16, to_u16;
                u32, to_u32;
                u64, to_u64;
                u128, to_u128;
            }
        }
    };
}

test_source!(test_isize_reaches_every_integer_in_range, isize, from_isize);
test_source!(test_i8_reaches_every_integer_in_range, i8, from_i8);
test_source!(test_i16_reaches_every_integer_in_range, i16, from_i16);
test_source!(test_i32_reaches_every_integer_in_range, i32, from_i32);
test_source!(test_i64_reaches_every_integer_in_range, i64, from_i64);
test_source!(test_i128_reaches_every_integer_in_range, i128, from_i128);
test_source!(test_usize_reaches_every_integer_in_range, usize, from_usize);
test_source!(test_u8_reaches_every_integer_in_range, u8, from_u8);
test_source!(test_u16_reaches_every_integer_in_range, u16, from_u16);
test_source!(test_u32_reaches_every_integer_in_range, u32, from_u32);
test_source!(test_u64_reaches_every_integer_in_range, u64, from_u64);
test_source!(test_u128_reaches_every_integer_in_range, u128, from_u128);

/// Integers whose nearest `f32` differs from the one reached through `f64`.
///
/// At 2⁵⁴ an `f32` step is 2³¹ and an `f64` step is 4. `2⁵⁴ + 2³⁰ + 1` lies just above the midpoint
/// of two `f32` values and rounds up; an `f64` drops the final 1, leaves the midpoint, and ties to
/// even would then round down.
#[test]
fn test_wide_integers_round_once_into_f32() {
    const N: u64 = (1 << 54) + (1 << 30) + 1;
    const NEAREST: f32 = 18_014_400_656_965_632.0; // 2^54 + 2^31
    let signed = N as i64;

    macro_rules! assert_rounds_once {
        ($($v:expr, $from:ident, $want:expr;)*) => {
            $(
                assert_eq!(($v).to_f32(), Some($want), stringify!($v));
                assert_eq!(f32::$from($v), Some($want), stringify!($from));
                assert_eq!(<f32 as NumCast>::from($v), Some($want), stringify!($v));
                assert_eq!(Wrapping($v).to_f32(), Some($want), stringify!($v));
            )*
        };
    }
    assert_rounds_once! {
        N, from_u64, NEAREST;
        N as u128, from_u128, NEAREST;
        signed, from_i64, NEAREST;
        -signed, from_i64, -NEAREST;
        signed as i128, from_i128, NEAREST;
        -(signed as i128), from_i128, -NEAREST;
    }
    #[cfg(target_pointer_width = "64")]
    assert_rounds_once! {
        N as usize, from_usize, NEAREST;
        signed as isize, from_isize, NEAREST;
        -(signed as isize), from_isize, -NEAREST;
    }
}

/// The first integers past the `f64` and `f32` significands tie to the even neighbour, and the
/// top of `u128` reaches 2¹²⁸ in `f64` and overflows `f32`.
#[test]
fn test_integers_past_the_significand_tie_to_even() {
    assert_eq!(
        9_007_199_254_740_993u64.to_f64(),
        Some(9_007_199_254_740_992.0)
    );
    assert_eq!(
        9_007_199_254_740_995u64.to_f64(),
        Some(9_007_199_254_740_996.0)
    );
    assert_eq!(
        (-9_007_199_254_740_995i64).to_f64(),
        Some(-9_007_199_254_740_996.0)
    );
    assert_eq!(16_777_217u32.to_f32(), Some(16_777_216.0));
    assert_eq!(16_777_219u32.to_f32(), Some(16_777_220.0));
    assert_eq!((-16_777_219i32).to_f32(), Some(-16_777_220.0));
    assert_eq!(u128::MAX.to_f64(), Some(2.0f64.powi(128)));
    assert_eq!(i128::MIN.to_f64(), Some(-(2.0f64.powi(127))));
    assert_eq!(u128::MAX.to_f32(), Some(f32::INFINITY));
}

/// Every float-to-integer route truncates the same value and refuses the same ones.
#[test]
fn test_floats_reach_every_integer_by_every_route() {
    macro_rules! assert_target {
        ($($dst:ty, $to:ident, $below_zero:expr;)*) => {
            $(
                let cases: [(f32, Option<$dst>); 5] = [
                    (42.75, Some(42)),
                    (3.0, Some(3)),
                    (-2.75, $below_zero),
                    (f32::NAN, None),
                    (f32::INFINITY, None),
                ];
                for (x, want) in cases {
                    let wide = x as f64;
                    let target = stringify!($dst);
                    assert_eq!(x.$to(), want, "f32 {x} to {target}");
                    assert_eq!(wide.$to(), want, "f64 {x} to {target}");
                    assert_eq!(<$dst>::from_f32(x), want, "from_f32 {x} to {target}");
                    assert_eq!(<$dst>::from_f64(wide), want, "from_f64 {x} to {target}");
                    assert_eq!(<$dst as NumCast>::from(x), want, "NumCast f32 {x} to {target}");
                    assert_eq!(<$dst as NumCast>::from(wide), want, "NumCast f64 {x} to {target}");
                }
            )*
        };
    }
    assert_target! {
        isize, to_isize, Some(-2);
        i8, to_i8, Some(-2);
        i16, to_i16, Some(-2);
        i32, to_i32, Some(-2);
        i64, to_i64, Some(-2);
        i128, to_i128, Some(-2);
        usize, to_usize, None;
        u8, to_u8, None;
        u16, to_u16, None;
        u32, to_u32, None;
        u64, to_u64, None;
        u128, to_u128, None;
    }
}
