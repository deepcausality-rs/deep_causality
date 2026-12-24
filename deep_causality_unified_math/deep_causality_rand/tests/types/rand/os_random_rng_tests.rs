/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! [`OsRandomRng`] draws from the operating system, so no value can be stated in advance. Each
//! test here asserts a property that holds for every output, or one whose failure probability on
//! a working source is below `2^-240`.

#[cfg(feature = "os-random")]
use deep_causality_rand::types::OsRandomRng;
#[cfg(feature = "os-random")]
use deep_causality_rand::{Rng, RngCore};

#[cfg(feature = "os-random")]
fn os_rng() -> OsRandomRng {
    OsRandomRng::new().expect("the OS generator holds no state to initialise")
}

#[cfg(feature = "os-random")]
#[test]
fn test_os_random_rng_next_u32_drives_every_bit() {
    // A bit that stays constant over 256 fair draws has probability 2^-255.
    let mut rng = os_rng();
    let (or, and) = (0..256)
        .map(|_| rng.next_u32())
        .fold((0, u32::MAX), |(or, and), w| (or | w, and & w));
    assert_eq!(or, u32::MAX, "some bit was never set");
    assert_eq!(and, 0, "some bit was never clear");
}

#[cfg(feature = "os-random")]
#[test]
fn test_os_random_rng_next_u64_drives_every_bit() {
    let mut rng = os_rng();
    let (or, and) = (0..256)
        .map(|_| rng.next_u64())
        .fold((0, u64::MAX), |(or, and), w| (or | w, and & w));
    assert_eq!(or, u64::MAX, "some bit was never set");
    assert_eq!(and, 0, "some bit was never clear");
}

#[cfg(feature = "os-random")]
#[test]
fn test_os_random_rng_fill_bytes_reaches_every_byte() {
    // 13 is not a multiple of eight, so the last five bytes come from a partial word.
    let mut rng = os_rng();
    let mut seen = [0u8; 13];
    for _ in 0..256 {
        let mut buffer = [0u8; 13];
        rng.fill_bytes(&mut buffer);
        for (s, b) in seen.iter_mut().zip(buffer) {
            *s |= b;
        }
    }
    assert_eq!(seen, [u8::MAX; 13], "some byte was never written");
}

#[cfg(feature = "os-random")]
#[test]
fn test_os_random_rng_range_draws_respect_their_bounds() {
    let mut rng = os_rng();
    for _ in 0..1_000 {
        assert!((10..20).contains(&rng.random_range(10u64..20)));
        assert_eq!(rng.random_range(5u32..6), 5);
        assert!((0.0..1.0).contains(&rng.random_range(0.0f64..1.0)));
    }
}

#[cfg(feature = "os-random")]
#[test]
fn test_os_random_rng_certain_and_impossible_events() {
    let mut rng = os_rng();
    for _ in 0..1_000 {
        assert!(rng.random_bool(1.0));
        assert!(!rng.random_bool(0.0));
        assert!(rng.random_ratio(1, 1));
        assert!(!rng.random_ratio(0, 1));
    }
}
