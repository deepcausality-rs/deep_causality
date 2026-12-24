/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The three-way split: a sampler answers for one kind of mathematical object.
//!
//! `StandardWord` samples machine words and `StandardBool` Booleans; the uniform on `[0, 1)` for
//! real scalars is `StandardUniform` in `deep_causality_stats`.

use deep_causality_rand::{Distribution, Rng, RngCore, StandardBool, StandardWord, Xoshiro256};

const SEED: u64 = 0x5EED_1234;

#[test]
fn standard_bool_yields_both_values() {
    let mut g = Xoshiro256::from_seed(SEED);
    let (mut saw_true, mut saw_false) = (false, false);
    for _ in 0..64 {
        if StandardBool.sample(&mut g) {
            saw_true = true;
        } else {
            saw_false = true;
        }
    }
    assert!(
        saw_true && saw_false,
        "a constant Boolean body passes nothing"
    );
}

#[test]
fn standard_bool_is_unbiased() {
    // The standard deviation of the frequency over 10 000 fair draws is 0.005.
    let mut g = Xoshiro256::from_seed(SEED);
    let trials = 10_000;
    let hits = (0..trials).filter(|_| StandardBool.sample(&mut g)).count();
    let fraction = hits as f64 / trials as f64;
    assert!(
        (0.475..=0.525).contains(&fraction),
        "true fraction {fraction} more than five standard deviations from 0.5"
    );
}

#[test]
fn the_rng_methods_reach_their_own_samplers() {
    let mut g = Xoshiro256::from_seed(SEED);
    let word: u64 = g.random_word();
    let mut g2 = Xoshiro256::from_seed(SEED);
    let direct: u64 = StandardWord.sample(&mut g2);
    assert_eq!(
        word, direct,
        "Rng::random_word must delegate to StandardWord"
    );

    let mut g3 = Xoshiro256::from_seed(SEED);
    let mut g4 = Xoshiro256::from_seed(SEED);
    // 64 draws, because a single Boolean agrees with a constant half of the time.
    for _ in 0..64 {
        assert_eq!(
            g3.random_boolean(),
            StandardBool.sample(&mut g4),
            "Rng::random_boolean must delegate to StandardBool"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Mock-driven cases
// ---------------------------------------------------------------------------------------------
//
// The tests above run against a real generator and check distributional properties. These pin the
// exact word-to-value rule against a generator whose output is fixed, which is what catches a
// change of rule rather than a change of quality.

struct MockRng {
    val_u32: u32,
    val_u64: u64,
}

impl RngCore for MockRng {
    fn next_u32(&mut self) -> u32 {
        self.val_u32
    }
    fn next_u64(&mut self) -> u64 {
        self.val_u64
    }
    fn fill_bytes(&mut self, _dest: &mut [u8]) {
        unimplemented!()
    }
}

impl Rng for MockRng {}

#[test]
fn test_standard_word_u32() {
    let mut rng = MockRng {
        val_u32: 123,
        val_u64: 0,
    };
    let sample: u32 = StandardWord.sample(&mut rng);
    assert_eq!(sample, 123);
}

#[test]
fn test_standard_word_u64() {
    let mut rng = MockRng {
        val_u32: 0,
        val_u64: 456,
    };
    let sample: u64 = StandardWord.sample(&mut rng);
    assert_eq!(sample, 456);
}

#[test]
fn test_standard_bool() {
    // Only the top bit decides: every other bit is set opposite to it.
    let mut rng_high = MockRng {
        val_u32: 0,
        val_u64: 1 << 63,
    };
    let sample_true: bool = StandardBool.sample(&mut rng_high);
    assert!(sample_true, "a word with the top bit set yields true");

    let mut rng_low = MockRng {
        val_u32: 0,
        val_u64: u64::MAX >> 1,
    };
    let sample_false: bool = StandardBool.sample(&mut rng_low);
    assert!(!sample_false, "a word with the top bit clear yields false");
}
