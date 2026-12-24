/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The seeded constructor: structure, the `splitmix64` stream it draws from, and the half-open
//! range of its entries.

use deep_causality_algebra::Real;
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::CausalTensorTrain;

/// The first outputs of `splitmix64` from the seed 1234567, as published with the reference
/// implementation (Vigna, <https://prng.di.unimi.it/splitmix64.c>) and on Rosetta Code
/// ("Pseudo-random numbers/Splitmix64").
const REFERENCE: [u64; 5] = [
    6457827717110365317,
    3203168211198807973,
    9817491932198370423,
    4593380528125082431,
    16408922859458223821,
];

fn all_entries(t: &CausalTensorTrain<f64>) -> Vec<f64> {
    t.cores()
        .iter()
        .flat_map(|c| c.as_slice().to_vec())
        .collect()
}

#[test]
fn test_random_seeded_structure() {
    let t = CausalTensorTrain::<f64>::random_seeded(&[2, 3, 4], 5, 1);
    assert_eq!(t.phys_dims(), &[2, 3, 4]);
    assert_eq!(t.bond_dims(), vec![5, 5]);
    // A bond of zero is raised to one, and a single site has no interior bond.
    let unit = CausalTensorTrain::<f64>::random_seeded(&[2, 3], 0, 1);
    assert_eq!(unit.bond_dims(), vec![1]);
    let single = CausalTensorTrain::<f64>::random_seeded(&[6], 5, 1);
    assert_eq!(single.cores()[0].shape(), &[1, 6, 1]);
}

/// Entry `n` is `2·(z_n >> 11)/2⁵³ − 1` for the `n`-th generator output, across core boundaries.
#[test]
fn test_random_seeded_follows_the_published_stream() {
    let t = CausalTensorTrain::<f64>::random_seeded(&[2, 3], 1, 1234567);
    let want: Vec<f64> = REFERENCE
        .iter()
        .map(|z| 2.0 * ((z >> 11) as f64 / 9007199254740992.0) - 1.0)
        .collect();
    assert_eq!(all_entries(&t), want);

    // A complex train carries the same draws on the real axis.
    let c = CausalTensorTrain::<Complex<f64>>::random_seeded(&[2, 3], 1, 1234567);
    let flat: Vec<Complex<f64>> = c
        .cores()
        .iter()
        .flat_map(|c| c.as_slice().to_vec())
        .collect();
    let lifted: Vec<Complex<f64>> = want.iter().map(|&x| Complex::new(x, 0.0)).collect();
    assert_eq!(flat, lifted);
}

/// A double-double draw joins two consecutive 53-bit blocks, the second at weight `2⁻¹⁰⁶`.
#[test]
fn test_random_seeded_fills_the_double_double_mantissa() {
    let t = CausalTensorTrain::<Float106>::random_seeded(&[2], 1, 1234567);
    let got = t.cores()[0].as_slice();
    let two53 = Float106::from(9007199254740992.0);
    for (n, pair) in REFERENCE[..4].chunks(2).enumerate() {
        let hi = Float106::from((pair[0] >> 11) as f64);
        let lo = Float106::from((pair[1] >> 11) as f64);
        let u = (hi + lo / two53) / two53;
        let want = u + u - Float106::from(1.0);
        assert!((got[n] - want).abs() <= Float106::from(1e-31));
    }
}

/// Mean 0 and variance 1/3, each within five standard errors for 40 000 draws.
#[test]
fn test_random_seeded_moments() {
    let n = 40_000usize;
    let e = all_entries(&CausalTensorTrain::<f64>::random_seeded(&[n], 1, 5));
    assert!(e.iter().all(|x| (-1.0..1.0).contains(x)));
    let mean = e.iter().sum::<f64>() / n as f64;
    let second = e.iter().map(|x| x * x).sum::<f64>() / n as f64;
    // Var(x) = 1/3 and Var(x²) = 1/5 − 1/9 = 4/45.
    assert!(mean.abs() < 5.0 * (1.0 / 3.0 / n as f64).sqrt());
    assert!((second - 1.0 / 3.0).abs() < 5.0 * (4.0 / 45.0 / n as f64).sqrt());
}

/// The seed from which `splitmix64` first emits `z`: each mixing step is a bijection.
fn seed_emitting(z: u64) -> u64 {
    let unshift = |y: u64, s: u32| (0..64 / s + 1).fold(y, |x, _| y ^ (x >> s));
    // Newton iteration for the inverse modulo 2⁶⁴.
    let inverse = |m: u64| {
        (0..6).fold(m, |x, _| {
            x.wrapping_mul(2u64.wrapping_sub(m.wrapping_mul(x)))
        })
    };
    let z = unshift(z, 31).wrapping_mul(inverse(0x94D0_49BB_1331_11EB));
    let z = unshift(z, 27).wrapping_mul(inverse(0xBF58_476D_1CE4_E5B9));
    unshift(z, 30).wrapping_sub(0x9E37_79B9_7F4A_7C15)
}

/// The largest block, `2⁵³ − 1`, rounds up to `2⁵³` in `f32`. The entry stays below one.
#[test]
fn test_random_seeded_range_is_half_open_in_single_precision() {
    let top = seed_emitting(u64::MAX);
    let wide = CausalTensorTrain::<f64>::random_seeded(&[1], 1, top);
    assert_eq!(all_entries(&wide), vec![1.0 - 2f64.powi(-52)]);
    let narrow = CausalTensorTrain::<f32>::random_seeded(&[1], 1, top);
    let x = narrow.cores()[0].as_slice()[0];
    assert!((-1.0..1.0).contains(&x), "entry {x} outside [-1, 1)");

    let bottom = CausalTensorTrain::<f32>::random_seeded(&[1], 1, seed_emitting(0));
    assert_eq!(bottom.cores()[0].as_slice(), &[-1.0]);
}
