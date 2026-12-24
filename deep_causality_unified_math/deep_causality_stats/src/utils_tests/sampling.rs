/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Shared harness for the distribution suites.
//!
//! Every distribution added in this change is checked the same way: draw many times from a seeded
//! generator, reduce to a moment, and compare against the **closed form**. A sampler checked
//! against a reimplementation of itself checks neither, so nothing here computes an expected value
//! by a second route — the caller supplies the analytic answer.

use crate::{StatsError, StatsErrorEnum};
use deep_causality_algebra::RealField;
use deep_causality_num::{FromPrimitive, ToPrimitive};
use deep_causality_rand::{Distribution, Xoshiro256};

/// The seed every distribution suite draws from, so a failure is reproducible.
pub const SUITE_SEED: u64 = 0x5EED_2026;

/// `n` draws from a distribution, at the caller's scalar, lowered once for comparison.
pub fn draws<T, D>(d: &D, n: u64, seed: u64) -> Vec<f64>
where
    T: ToPrimitive,
    D: Distribution<T>,
{
    let mut g = Xoshiro256::from_seed(seed);
    (0..n)
        .map(|_| {
            d.sample(&mut g)
                .to_f64()
                .expect("every supported scalar lowers to f64")
        })
        .collect()
}

/// Sample mean and variance of `n` draws.
///
/// Both are accumulated in `f64` rather than the sampled scalar: the point of these tests is the
/// distribution, and a narrow scalar's accumulation saturates for reasons that have nothing to do
/// with the sampler. Where the accumulation itself is under test, the suite says so.
pub fn moments<T, D>(d: &D, n: u64, seed: u64) -> (f64, f64)
where
    T: ToPrimitive,
    D: Distribution<T>,
{
    let xs = draws::<T, D>(d, n, seed);
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    let var = xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / xs.len() as f64;
    (mean, var)
}

/// Sorted draws, for the distributions whose moments do not exist and whose quantiles do.
pub fn sorted_draws<T, D>(d: &D, n: u64, seed: u64) -> Vec<f64>
where
    T: ToPrimitive,
    D: Distribution<T>,
{
    let mut xs = draws::<T, D>(d, n, seed);
    xs.sort_by(|a, b| a.partial_cmp(b).expect("no draw is NaN"));
    xs
}

/// The `q`-th quantile of an already-sorted sample, by nearest rank.
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    assert!((0.0..=1.0).contains(&q), "a quantile lies in [0, 1]");
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// Assert a relative agreement with a closed form.
pub fn assert_near(got: f64, want: f64, tol: f64, what: &str) {
    let rel = if want == 0.0 {
        got.abs()
    } else {
        (got - want).abs() / want.abs()
    };
    assert!(
        rel <= tol,
        "{what}: got {got}, closed form {want}, relative error {rel} exceeds {tol}"
    );
}

/// The largest distance between the empirical CDF of a sorted sample and a closed-form CDF.
///
/// `at_or_below(x)` is `P(X ≤ x)` and `below(x)` is `P(X < x)`. The two are the same function for a
/// continuous distribution and differ by the point mass for a discrete one.
pub fn ks_distance<F, G>(sorted: &[f64], at_or_below: F, below: G) -> f64
where
    F: Fn(f64) -> f64,
    G: Fn(f64) -> f64,
{
    let n = sorted.len() as f64;
    let mut seen = 0;
    let mut worst = 0.0_f64;
    for run in sorted.chunk_by(|a, b| a == b) {
        let before = seen as f64 / n;
        seen += run.len();
        let after = seen as f64 / n;
        worst = worst
            .max((after - at_or_below(run[0])).abs())
            .max((before - below(run[0])).abs());
    }
    worst
}

/// The distance [`ks_distance`] exceeds with probability at most `1e-9` for `n` correct draws.
///
/// The Dvoretzky–Kiefer–Wolfowitz inequality with Massart's constant, `P(D > ε) ≤ 2·e^{−2nε²}`,
/// solved for `ε`. It holds for every distribution, continuous or not (Massart, "The tight constant
/// in the Dvoretzky–Kiefer–Wolfowitz inequality", Annals of Probability 18(3), 1990).
pub fn ks_bound(n: usize) -> f64 {
    ((2.0e9_f64).ln() / (2.0 * n as f64)).sqrt()
}

/// Assert a constructor refused a parameter with the given kind of error.
///
/// The kind is named by its constructor, as in `StatsErrorEnum::NonPositiveScale`.
pub fn expect_refused<T>(
    got: Result<T, StatsError>,
    kind: fn(String) -> StatsErrorEnum,
    what: &str,
) {
    let want = kind(String::new());
    match got {
        Ok(_) => panic!(
            "{what}: the constructor accepted a parameter the distribution is not defined for"
        ),
        Err(e) => assert!(
            core::mem::discriminant(e.kind()) == core::mem::discriminant(&want),
            "{what}: refused with {:?}, expected the kind of {want:?}",
            e.kind()
        ),
    }
}

/// Assert a constructor accepted a parameter inside the support.
pub fn expect_accepted<T>(got: Result<T, StatsError>, what: &str) -> T {
    match got {
        Ok(v) => v,
        Err(e) => panic!("{what}: the constructor refused a valid parameter: {e}"),
    }
}

/// A configuration literal at the caller's scalar.
pub fn lift<T: FromPrimitive + RealField>(v: f64) -> T {
    T::from_f64(v).expect("a configuration literal converts to every supported scalar")
}

/// A generator whose words are all zero.
///
/// Several inverse-CDF draws take `ln(u)`, and a zero `u` gives an infinity. From a real generator
/// that happens with probability `2^-53` — one in nine quadrillion — so no sampling test reaches
/// it however many draws it takes. This one reaches it on the first draw.
///
/// A draw from the open interval redraws forever here. [`ScriptedRng`] observes such a draw: a zero
/// word followed by another gives the value of the second.
#[derive(Clone, Copy, Debug, Default)]
pub struct ZeroRng;

impl deep_causality_rand::RngCore for ZeroRng {
    fn next_u32(&mut self) -> u32 {
        0
    }
    fn next_u64(&mut self) -> u64 {
        0
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        dest.fill(0);
    }
}

impl deep_causality_rand::Rng for ZeroRng {}

/// A generator whose words are all ones, giving a uniform draw as close to 1 as the scalar allows.
///
/// The counterpart to [`ZeroRng`]. Where a zero draw exercises a lower boundary, this exercises the
/// upper one: a cumulative scan that exhausts its weights, a rejection that must not loop, a
/// transform whose argument approaches its limit. Like the zero case it sits at probability
/// `2^-53` from a real generator and so cannot be reached by sampling.
#[derive(Clone, Copy, Debug, Default)]
pub struct MaxRng;

impl deep_causality_rand::RngCore for MaxRng {
    fn next_u32(&mut self) -> u32 {
        u32::MAX
    }
    fn next_u64(&mut self) -> u64 {
        u64::MAX
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        dest.fill(0xFF);
    }
}

impl deep_causality_rand::Rng for MaxRng {}

/// A generator that hands out a fixed script of words and panics when it is asked for more.
#[derive(Clone, Debug)]
pub struct ScriptedRng {
    words: Vec<u64>,
    drawn: usize,
}

impl ScriptedRng {
    /// A generator that returns `words` in order.
    pub fn new(words: &[u64]) -> Self {
        Self {
            words: words.to_vec(),
            drawn: 0,
        }
    }

    /// How many words have been drawn.
    pub fn drawn(&self) -> usize {
        self.drawn
    }
}

impl deep_causality_rand::RngCore for ScriptedRng {
    fn next_u32(&mut self) -> u32 {
        self.next_u64() as u32
    }
    fn next_u64(&mut self) -> u64 {
        let word = *self
            .words
            .get(self.drawn)
            .expect("the sampler drew more words than the script holds");
        self.drawn += 1;
        word
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(8) {
            let bytes = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }
}

impl deep_causality_rand::Rng for ScriptedRng {}

/// The word a one-word uniform draw turns into `u`, for `u` in `[0, 1)` a multiple of `2^-53`.
pub fn unit_word(u: f64) -> u64 {
    ((u * (1_u64 << 53) as f64) as u64) << 11
}
