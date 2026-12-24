/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! [`rng`], whichever generator the enabled features select. Its output is not reproducible, so
//! the assertions hold for every working source up to a failure probability below `2^-240`.

use deep_causality_rand::{RngCore, rng};

#[test]
fn test_rng_words_drive_every_bit() {
    let mut g = rng();
    let (or64, and64) = (0..256)
        .map(|_| g.next_u64())
        .fold((0, u64::MAX), |(or, and), w| (or | w, and & w));
    assert_eq!((or64, and64), (u64::MAX, 0));

    let (or32, and32) = (0..256)
        .map(|_| g.next_u32())
        .fold((0, u32::MAX), |(or, and), w| (or | w, and & w));
    assert_eq!((or32, and32), (u32::MAX, 0));
}

#[test]
fn test_rng_fill_bytes_reaches_every_byte() {
    let mut g = rng();
    let mut seen = [0u8; 13];
    for _ in 0..256 {
        let mut buffer = [0u8; 13];
        g.fill_bytes(&mut buffer);
        for (s, b) in seen.iter_mut().zip(buffer) {
            *s |= b;
        }
    }
    assert_eq!(seen, [u8::MAX; 13], "some byte was never written");
}

#[test]
fn test_two_handles_do_not_repeat_each_other() {
    let (mut a, mut b) = (rng(), rng());
    let from_a: [u64; 4] = core::array::from_fn(|_| a.next_u64());
    let from_b: [u64; 4] = core::array::from_fn(|_| b.next_u64());
    assert_ne!(from_a, from_b);
}
