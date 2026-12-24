/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! [`Xoshiro256`] against the published algorithm.
//!
//! The generator is xoshiro256** (Blackman and Vigna, "Scrambled Linear Pseudorandom Number
//! Generators", ACM TOMS 47(4), 2021), its state expanded from one 64-bit seed by SplitMix64
//! (Steele, Lea and Flood, "Fast Splittable Pseudorandom Number Generators", OOPSLA 2014). The
//! vectors below come from a separate Python implementation of the two reference listings. That
//! implementation reproduces the vector of `rand_xoshiro` for xoshiro256** at state `[1, 2, 3, 4]`
//! (11520, 0, 1509978240, 1215971899390074240, ...) and the well-known SplitMix64 vector at seed
//! 1234567 (6457827717110365317, 3203168211198807973, 9817491932198370423, ...).

use deep_causality_rand::types::Xoshiro256;
use deep_causality_rand::{Rng, RngCore};

const REFERENCE: [(u64, [u64; 8]); 4] = [
    (
        0,
        [
            0x99ec_5f36_cb75_f2b4,
            0xbf6e_1f78_4956_452a,
            0x1a5f_849d_4933_e6e0,
            0x6aa5_94f1_262d_2d2c,
            0xbba5_ad4a_1f84_2e59,
            0xffef_8375_d9eb_caca,
            0x6c16_0dee_d2f5_4c98,
            0x8920_ad64_8fc3_0a3f,
        ],
    ),
    (
        1,
        [
            0xb3f2_af6d_0fc7_10c5,
            0x853b_5596_4736_4cea,
            0x92f8_9756_082a_4514,
            0x642e_1c7b_c266_a3a7,
            0xb27a_48e2_9a23_3673,
            0x24c1_2312_6ffd_a722,
            0x1230_04ef_8df5_10e6,
            0x6195_4dcc_47b1_e89d,
        ],
    ),
    (
        42,
        [
            0x1578_0b2e_0c2e_c716,
            0x6104_d986_6d11_3a7e,
            0xae17_5332_39e4_99a1,
            0xecb8_ad47_03b3_60a1,
            0xfde6_dc7f_e2ec_5e64,
            0xc50d_a531_0179_5238,
            0xb821_5485_5a65_ddb2,
            0xd99a_2743_ebe6_0087,
        ],
    ),
    (
        u64::MAX,
        [
            0x8f55_20d5_2a7e_ad08,
            0xc476_a018_caa1_802d,
            0x81de_31c0_d260_469e,
            0xbf65_8d7e_065f_3c2f,
            0x9135_93fd_a1bc_a32a,
            0xbb53_5e93_941b_a525,
            0x5ecd_a415_c3c6_dfde,
            0xc487_398f_c9de_9ae2,
        ],
    ),
];

#[test]
fn test_xoshiro256_matches_the_reference_vectors() {
    for (seed, words) in REFERENCE {
        let mut rng = Xoshiro256::from_seed(seed);
        for (i, word) in words.into_iter().enumerate() {
            assert_eq!(rng.next_u64(), word, "seed {seed}, draw {i}");
        }
    }
}

#[test]
fn test_xoshiro256_next_u32_is_the_high_half_of_the_word() {
    for (seed, words) in REFERENCE {
        let mut rng = Xoshiro256::from_seed(seed);
        for (i, word) in words.into_iter().enumerate() {
            assert_eq!(
                u64::from(rng.next_u32()),
                word >> 32,
                "seed {seed}, draw {i}"
            );
        }
    }
}

#[test]
fn test_xoshiro256_fill_bytes_is_the_word_stream_at_every_length() {
    // Each started group of eight bytes takes one word, so a tail shorter than eight takes the
    // leading bytes of its word and drops the rest.
    let words = REFERENCE[2].1;
    let stream: Vec<u8> = words.iter().flat_map(|w| w.to_ne_bytes()).collect();
    for len in 0..=33 {
        let mut rng = Xoshiro256::from_seed(42);
        let mut buffer = vec![0u8; len];
        rng.fill_bytes(&mut buffer);
        assert_eq!(buffer, stream[..len], "length {len}");
        assert_eq!(
            rng.next_u64(),
            words[len.div_ceil(8)],
            "length {len} consumed the wrong number of words"
        );
    }
}

#[test]
fn test_xoshiro256_from_seed_is_reproducible() {
    // Two generators built from the same seed must produce identical streams.
    let mut a = Xoshiro256::from_seed(0xDEAD_BEEF);
    let mut b = Xoshiro256::from_seed(0xDEAD_BEEF);
    for _ in 0..16 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
}

// ---------------------------------------------------------------------------------------------
// Ambient seeding. The seed is not known, so these compare streams with each other. Two distinct
// 256-bit states agree on four consecutive words with probability of about 2^-256.
// ---------------------------------------------------------------------------------------------

fn first_words(mut rng: Xoshiro256) -> [u64; 4] {
    core::array::from_fn(|_| rng.next_u64())
}

#[test]
fn test_xoshiro256_new_and_default_give_distinct_streams() {
    let streams = [
        first_words(Xoshiro256::new()),
        first_words(Xoshiro256::new()),
        first_words(Xoshiro256::default()),
        first_words(Xoshiro256::default()),
    ];
    for i in 0..streams.len() {
        for j in 0..i {
            assert_ne!(streams[i], streams[j], "streams {i} and {j} coincide");
        }
    }
}

#[test]
fn test_xoshiro256_new_gives_distinct_streams_across_threads() {
    let here = first_words(Xoshiro256::new());
    let there = std::thread::spawn(|| first_words(Xoshiro256::new()))
        .join()
        .expect("the thread draws four words and returns");
    assert_ne!(here, there);
}

// ---------------------------------------------------------------------------------------------
// The range draws reach the generator
// ---------------------------------------------------------------------------------------------

#[test]
fn test_xoshiro256_random_range_masks_and_offsets_the_word() {
    // `0..16` keeps the low four bits of each word, so the draws are the last hex digits of the
    // reference vector at seed 42.
    let mut rng = Xoshiro256::from_seed(42);
    let drawn: Vec<u64> = (0..8).map(|_| rng.random_range(100u64..116)).collect();
    assert_eq!(drawn, [106, 114, 101, 101, 104, 108, 102, 107]);
}

#[test]
#[should_panic(expected = "cannot sample empty range")]
fn test_xoshiro256_random_range_empty_panics() {
    let mut rng = Xoshiro256::from_seed(42);
    let _ = rng.random_range(10u64..10u64);
}
