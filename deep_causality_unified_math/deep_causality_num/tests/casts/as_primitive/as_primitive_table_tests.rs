/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `AsPrimitive` between integers keeps the low bytes and extends by the sign.
//!
//! The reference builds each result from bytes: the source's little-endian bytes, filled to 128
//! bits with its sign, cut to the target's width. No `as` cast takes part in it.

use deep_causality_num::AsPrimitive;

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

/// Whether `v` is negative. `None` from `i128` means a `u128` above its range, which is positive.
fn is_negative<S: TryInto<i128>>(v: S) -> bool {
    v.try_into().is_ok_and(|n: i128| n < 0)
}

macro_rules! test_source {
    ($name:ident, $src:ty) => {
        #[test]
        fn $name() {
            for v in edges::<$src>() {
                let mut wide = [if is_negative(v) { 0xFF } else { 0x00 }; 16];
                let bytes = v.to_le_bytes();
                wide[..bytes.len()].copy_from_slice(&bytes);
                test_source!(@targets v, wide, $src;
                    isize, i8, i16, i32, i64, i128, usize, u8, u16, u32, u64, u128);
            }
        }
    };
    (@targets $v:ident, $wide:ident, $src:ty; $($dst:ty),*) => {
        $(
            let mut low = [0u8; size_of::<$dst>()];
            low.copy_from_slice(&$wide[..size_of::<$dst>()]);
            assert_eq!(
                AsPrimitive::<$dst>::as_($v),
                <$dst>::from_le_bytes(low),
                "{} as {} at {}", stringify!($src), stringify!($dst), $v
            );
        )*
    };
}

test_source!(test_isize_as_every_integer, isize);
test_source!(test_i8_as_every_integer, i8);
test_source!(test_i16_as_every_integer, i16);
test_source!(test_i32_as_every_integer, i32);
test_source!(test_i64_as_every_integer, i64);
test_source!(test_i128_as_every_integer, i128);
test_source!(test_usize_as_every_integer, usize);
test_source!(test_u8_as_every_integer, u8);
test_source!(test_u16_as_every_integer, u16);
test_source!(test_u32_as_every_integer, u32);
test_source!(test_u64_as_every_integer, u64);
test_source!(test_u128_as_every_integer, u128);

/// An integer cast to a float takes the nearest value in a single rounding.
///
/// `2⁵⁴ + 2³⁰ + 1` lies just above the midpoint of two `f32` values; a route through `f64` drops the
/// final 1 and rounds to 2⁵⁴ instead.
#[test]
fn test_wide_integers_as_floats_round_once() {
    const N: u64 = (1 << 54) + (1 << 30) + 1;
    const NEAREST: f32 = 18_014_400_656_965_632.0; // 2^54 + 2^31
    assert_eq!(AsPrimitive::<f32>::as_(N), NEAREST);
    assert_eq!(AsPrimitive::<f32>::as_(N as i64), NEAREST);
    assert_eq!(AsPrimitive::<f32>::as_(-(N as i64)), -NEAREST);
    assert_eq!(AsPrimitive::<f32>::as_(N as u128), NEAREST);
    assert_eq!(AsPrimitive::<f32>::as_(-(N as i128)), -NEAREST);
    #[cfg(target_pointer_width = "64")]
    {
        assert_eq!(AsPrimitive::<f32>::as_(N as usize), NEAREST);
        assert_eq!(AsPrimitive::<f32>::as_(-(N as isize)), -NEAREST);
    }

    assert_eq!(AsPrimitive::<f64>::as_(u128::MAX), 2.0f64.powi(128));
    assert_eq!(AsPrimitive::<f64>::as_(i128::MIN), -(2.0f64.powi(127)));
    assert_eq!(
        AsPrimitive::<f64>::as_(-9_007_199_254_740_995i64),
        -9_007_199_254_740_996.0
    );
}
