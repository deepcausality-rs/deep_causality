/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Twiddle-factor generation.
//!
//! Every factor is computed from its own angle, so there is no recurrence and no error
//! accumulation across a table. The angle is reduced to the first octant on the integer index,
//! before `π` enters, so each value is accurate to the precision of the scalar's `sin`/`cos`.
//! Tables are built once at plan construction; the per-call cost is irrelevant on the execution hot
//! path.

use deep_causality_num_complex::Complex;

use crate::traits::fft_scalar::FftScalar;

/// `W_n^k = e^{-2πi·k/n}`, with `k` reduced modulo `n`.
pub(crate) fn twiddle<R: FftScalar>(k: usize, n: usize) -> Complex<R> {
    debug_assert!(n > 0);
    // 64-bit throughout: `4k` does not fit a 32-bit `usize` for every length.
    let n = n as u64;
    let quarter_turns = 4 * (k as u64 % n);
    let quadrant = quarter_turns / n;
    // The angle inside the quadrant is `(π/2)·r/n`; past `π/4` its complement is used.
    let r = quarter_turns % n;
    let mirrored = 2 * r > n;
    let r = if mirrored { n - r } else { r };

    let rr = R::from_u64(r).expect("twiddle index is representable in every supported scalar");
    let nr = R::from_u64(n).expect("transform length is representable in every supported scalar");
    let theta = R::pi() * rr / (nr + nr);
    let (cos, sin) = if mirrored {
        (theta.sin(), theta.cos())
    } else {
        (theta.cos(), theta.sin())
    };
    match quadrant {
        0 => Complex::new(cos, -sin),
        1 => Complex::new(-sin, -cos),
        2 => Complex::new(-cos, sin),
        _ => Complex::new(sin, cos),
    }
}

/// `a·b mod n`, formed in 64 bits, or in 128 where the product does not fit: that of two indices
/// below `n` fits a `u32` up to `n = 65 536` and a `u64` up to `n = 2³²`.
pub(crate) fn mul_mod(a: usize, b: usize, n: usize) -> usize {
    match (a as u64).checked_mul(b as u64) {
        Some(product) => (product % n as u64) as usize,
        None => (a as u128 * b as u128 % n as u128) as usize,
    }
}
