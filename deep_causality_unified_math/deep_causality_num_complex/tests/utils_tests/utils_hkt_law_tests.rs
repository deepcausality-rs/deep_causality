/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::utils_tests::utils_hkt_law_tests::LawRng;

/// The first words for seed 42, from Knuth's MMIX generator in arbitrary-precision integers:
/// `s ← 6364136223846793005 s + 1442695040888963407 mod 2⁶⁴`, started at
/// `42 xor 0x9E3779B97F4A7C15`, with the eleven low bits dropped.
#[test]
fn test_words_follow_the_mmix_recurrence() {
    let mut rng = LawRng::new(42);
    assert_eq!(rng.next_u64(), 5994123769805235);
    assert_eq!(rng.next_u64(), 7113771447973282);
    assert_eq!(rng.next_u64(), 4591267321538568);
}

/// The same words reduced modulo 2000001 and 4001 and centred on zero.
#[test]
fn test_scalars_and_small_integers_reduce_the_words() {
    let mut rng = LawRng::new(42);
    for expected in [-0.255151, 0.089337, 0.906056] {
        assert!((rng.scalar() - expected).abs() < 1e-12);
    }
    let mut rng = LawRng::new(42);
    for expected in [-115, 880, 671] {
        assert_eq!(rng.small(), expected);
    }
}
