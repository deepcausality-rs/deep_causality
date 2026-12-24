/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Argument reduction modulo `2π` for the trigonometric functions of [`Float106`].
//!
//! Subtracting a multiple of a rounded `2π` leaves an absolute error proportional to the argument,
//! so past `2¹⁰⁶` nothing of the angle is left. The reduction here follows M. H. Payne and
//! R. N. Hanek, "Radian Reduction for Trigonometric Functions", ACM SIGNUM Newsletter 18(1), 1983:
//! multiply the argument by `1/(2π)` in fixed point, and keep only the bits of the product that
//! lie below the binary point. The whole turns are never formed, and the fraction of a turn is
//! exact to more than 260 bits for every finite argument.

use crate::float_106::Float106;

/// `1/(2π)` as a binary fraction, most significant word first. The largest `f64` exponent, 971,
/// plus the width of a `Turn` needs 1291 bits; the table holds 1344.
const INV_TWO_PI: [u64; 21] = [
    0x28BE60DB9391054A,
    0x7F09D5F47D4D3770,
    0x36D8A5664F10E410,
    0x7F9458EAF7AEF158,
    0x6DC91B8E909374B8,
    0x01924BBA82746487,
    0x3F877AC72C4A69CF,
    0xBA208D7D4BAED121,
    0x3A671C09AD17DF90,
    0x4E64758E60D4CE7D,
    0x272117E2EF7E4A0E,
    0xC7FE25FFF7816603,
    0xFBCBC462D6829B47,
    0xDB4D9FB3C9F2C26D,
    0xD3D18FD9A797FA8B,
    0x5D49EEB1FAF97C5E,
    0xCF41CE7DE294A4BA,
    0x9AFED7EC47E35742,
    0x1580CC11BF1EDAEA,
    0xFC33EF0826BD0D87,
    0x6A78E45857B986C2,
];

const WORDS: usize = 5;

/// A fraction of a turn in `[0, 1)`, as 320 bits after the binary point, most significant word
/// first. Arithmetic wraps, which is arithmetic modulo one turn.
type Turn = [u64; WORDS];

/// Reduces a finite `x` to `(k, s)` with `x = k·π/16 + s` modulo `2π`, `-16 <= k <= 16` and
/// `|s| <= π/32`.
pub(crate) fn reduce_pi_16(x: Float106) -> (i32, Float106) {
    let turn = add(turn_of(x.hi), turn_of(x.lo));

    // The nearest of the 32 multiples of 1/32 turn, found by adding half a step.
    let mut half_step = [0; WORDS];
    half_step[0] = 1 << 58;
    let shifted = add(turn, half_step);
    let k = (shifted[0] >> 59) as i32;

    // What is left of the half step above the nearest multiple, as a signed fraction.
    let mut above = shifted;
    above[0] &= (1 << 59) - 1;
    let offset = add(above, negate(half_step));
    let s = to_float(offset) * Float106::TWO_PI;

    (if k > 16 { k - 32 } else { k }, s)
}

/// The fraction of a turn an angle of `x` radians makes.
fn turn_of(x: f64) -> Turn {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1 << 52) - 1);
    // |x| = mantissa · 2^exponent
    let (mantissa, exponent) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1 << 52), biased - 1075)
    };

    // mantissa · (2^exponent · 1/(2π)), keeping the bits below the binary point.
    let mut product = [0; WORDS];
    let mut carry = 0u128;
    for i in (0..WORDS).rev() {
        let word = inv_two_pi_word(exponent + 64 * i as i32);
        let t = mantissa as u128 * word as u128 + carry;
        product[i] = t as u64;
        carry = t >> 64;
    }
    if x < 0.0 { negate(product) } else { product }
}

/// The 64 bits of `1/(2π)` that start `position` bits after the binary point. Bits before the
/// point are zero.
fn inv_two_pi_word(position: i32) -> u64 {
    let word = |index: i32| {
        usize::try_from(index)
            .ok()
            .and_then(|i| INV_TWO_PI.get(i))
            .copied()
            .unwrap_or(0)
    };
    let index = position.div_euclid(64);
    let pair = ((word(index) as u128) << 64) | word(index + 1) as u128;
    (pair >> (64 - position.rem_euclid(64))) as u64
}

fn add(a: Turn, b: Turn) -> Turn {
    let mut sum = [0; WORDS];
    let mut carry = false;
    for i in (0..WORDS).rev() {
        let (partial, c1) = a[i].overflowing_add(b[i]);
        let (total, c2) = partial.overflowing_add(carry as u64);
        sum[i] = total;
        carry = c1 || c2;
    }
    sum
}

fn negate(a: Turn) -> Turn {
    let mut one = [0; WORDS];
    one[WORDS - 1] = 1;
    add(a.map(|word| !word), one)
}

/// A turn read as a signed fraction in `[-1/2, 1/2)`, rounded to the type.
fn to_float(turn: Turn) -> Float106 {
    let negative = turn[0] >> 63 == 1;
    let magnitude = if negative { negate(turn) } else { turn };

    let Some(first) = magnitude.iter().position(|&word| word != 0) else {
        return Float106::from(0.0);
    };
    let word = |i: usize| magnitude.get(i).copied().unwrap_or(0);
    // The leading 128 bits, with the first one set.
    let shift = word(first).leading_zeros();
    let top = ((word(first) as u128) << 64) | word(first + 1) as u128;
    let next = (word(first + 2) as u128) >> (64 - shift);
    let leading = (top << shift) | next;

    let scale = -(128 + 64 * first as i32 + shift as i32);
    let value = Float106::from_u128_exact(leading).scale_binary(scale);
    if negative { -value } else { value }
}
