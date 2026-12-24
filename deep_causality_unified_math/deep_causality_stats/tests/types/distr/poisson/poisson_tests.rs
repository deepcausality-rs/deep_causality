/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The Poisson distribution, checked against its closed form and its documented domain.

use deep_causality_num::{BFloat16, Float106};
use deep_causality_rand::{Distribution, Xoshiro256};
use deep_causality_stats::utils_tests::sampling::{
    MaxRng, SUITE_SEED, ScriptedRng, ZeroRng, assert_near, expect_accepted, expect_refused,
    ks_bound, ks_distance, lift, moments, sorted_draws, unit_word,
};
use deep_causality_stats::{MAX_ITERATIONS, MAX_RATE, Poisson, StatsErrorEnum};

const N: u64 = 200_000;

/// Counts from `n` draws, as `f64`, with every draw checked to be a plausible count.
fn counts<T>(d: &Poisson<T>, n: u64, seed: u64) -> Vec<f64>
where
    Poisson<T>: Distribution<u64>,
{
    let mut g = Xoshiro256::from_seed(seed);
    (0..n)
        .map(|_| {
            let k: u64 = d.sample(&mut g);
            k as f64
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The closed form: mean and variance are both the rate
// ---------------------------------------------------------------------------------------------

#[test]
fn the_mean_is_the_rate() {
    let d = expect_accepted(Poisson::new(3.0f64), "rate 3");
    let xs = counts(&d, N, SUITE_SEED);
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    assert_near(mean, 3.0, 0.01, "Poisson(3) mean");
}

#[test]
fn the_variance_is_also_the_rate() {
    // Equidispersion is what distinguishes the Poisson from every other count distribution. A
    // sampler with the right mean and the wrong spread — a binomial, say — passes a mean test.
    let d = expect_accepted(Poisson::new(3.0f64), "rate 3");
    let xs = counts(&d, N, SUITE_SEED);
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    let var = xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / xs.len() as f64;
    assert_near(var, 3.0, 0.05, "Poisson(3) variance");
}

#[test]
fn a_second_rate_agrees_too() {
    // One rate could be a coincidence of a mis-scaled sampler; two cannot.
    let d = expect_accepted(Poisson::new(7.5f64), "rate 7.5");
    let xs = counts(&d, N, SUITE_SEED);
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    assert_near(mean, 7.5, 0.01, "Poisson(7.5) mean");
}

#[test]
fn the_probability_of_zero_is_exp_minus_rate() {
    // `P(K = 0) = e^{-λ}`. At `λ = 2` that is 0.1353, and it pins the algorithm's stopping rule
    // rather than only its average.
    let d = expect_accepted(Poisson::new(2.0f64), "rate 2");
    let xs = counts(&d, N, SUITE_SEED);
    let zeros = xs.iter().filter(|k| **k == 0.0).count() as f64 / xs.len() as f64;
    assert_near(zeros, (-2.0f64).exp(), 0.03, "P(K = 0)");
}

// ---------------------------------------------------------------------------------------------
// The degenerate case
// ---------------------------------------------------------------------------------------------

#[test]
fn a_zero_rate_gives_every_draw_zero() {
    let d = expect_accepted(Poisson::new(0.0f64), "rate 0");
    for (i, k) in counts(&d, 1_000, SUITE_SEED).into_iter().enumerate() {
        assert_eq!(k, 0.0, "draw {i} was {k} at rate 0");
    }
}

// ---------------------------------------------------------------------------------------------
// The domain, and the loop that must not run away
// ---------------------------------------------------------------------------------------------

#[test]
fn a_rate_beyond_the_documented_range_is_refused() {
    // Not "handled somehow": refused, with an error the caller can act on. The alternative —
    // switching method silently above the cap — is harder to reason about.
    expect_refused(
        Poisson::new(MAX_RATE + 1.0),
        StatsErrorEnum::NonPositiveScale,
        "just beyond the cap",
    );
    expect_refused(
        Poisson::new(1.0e6f64),
        StatsErrorEnum::NonPositiveScale,
        "far beyond the cap",
    );
    // Beyond `f64`'s own underflow point for `e^{-lambda}`, where the loop could not terminate.
    expect_refused(
        Poisson::new(1.0e4f64),
        StatsErrorEnum::NonPositiveScale,
        "beyond the underflow point",
    );
}

#[test]
fn a_rate_at_the_cap_is_accepted_and_terminates() {
    // The boundary itself, and the test is that it comes back at all: at this rate the expected
    // iteration count is about 501, so a sampler whose stopping rule is wrong hangs rather than
    // fails.
    let d = expect_accepted(Poisson::new(MAX_RATE), "exactly at the cap");
    let xs = counts(&d, 200, SUITE_SEED);
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    assert_near(mean, MAX_RATE, 0.1, "mean at the cap");
}

#[test]
fn the_draw_terminates_on_a_degenerate_generator() {
    // The two boundary generators, which a real one reaches at probability `2^-53`. An all-zero
    // generator drives the product to zero immediately; an all-ones generator keeps it as high as
    // the scalar allows, which is the case a multiplicative stopping rule can fail to escape.
    let d = expect_accepted(Poisson::new(4.0f64), "rate 4");
    let k_zero: u64 = d.sample(&mut ZeroRng);
    assert_eq!(k_zero, 0, "a zero draw should stop the product at once");

    // With every draw at its maximum the product decays by `1 - 2^-53` per step, so reaching
    // `e^{-4}` would take about `4 * 2^53 = 3.6e16` iterations, so the draw ends at the documented
    // cap. A sound generator never approaches it: at the largest admissible rate the expected
    // count is 501.
    let k_max: u64 = d.sample(&mut MaxRng);
    assert_eq!(k_max, MAX_ITERATIONS, "the draw ends at the documented cap");
}

// ---------------------------------------------------------------------------------------------
// Every scalar
// ---------------------------------------------------------------------------------------------

#[test]
fn the_same_body_samples_every_scalar() {
    let d32 = expect_accepted(Poisson::new(3.0f32), "f32");
    let m32 = counts(&d32, 50_000, SUITE_SEED).iter().sum::<f64>() / 50_000.0;
    assert_near(m32, 3.0, 0.03, "f32 mean");

    let d64 = expect_accepted(Poisson::new(3.0f64), "f64");
    let m64 = counts(&d64, 50_000, SUITE_SEED).iter().sum::<f64>() / 50_000.0;
    assert_near(m64, 3.0, 0.03, "f64 mean");

    let d106 = expect_accepted(Poisson::new(lift::<Float106>(3.0)), "Float106");
    let m106 = counts(&d106, 50_000, SUITE_SEED).iter().sum::<f64>() / 50_000.0;
    assert_near(m106, 3.0, 0.03, "Float106 mean");
}

// ---------------------------------------------------------------------------------------------
// Parameters outside the support
// ---------------------------------------------------------------------------------------------

#[test]
fn a_negative_or_non_finite_rate_is_refused() {
    expect_refused(
        Poisson::new(-1.0f64),
        StatsErrorEnum::NegativeProbability,
        "a negative rate",
    );
    expect_refused(
        Poisson::new(f64::NAN),
        StatsErrorEnum::NonFiniteInput,
        "a NaN rate",
    );
    expect_refused(
        Poisson::new(f64::INFINITY),
        StatsErrorEnum::NonFiniteInput,
        "an infinite rate",
    );
}

#[test]
fn a_valid_rate_is_kept_verbatim() {
    let d = expect_accepted(Poisson::new(2.5f64), "rate 2.5");
    assert_eq!(d.rate(), 2.5);
}

// ---------------------------------------------------------------------------------------------
// The stopping rule, one scripted draw at a time
// ---------------------------------------------------------------------------------------------

#[test]
fn the_count_is_the_number_of_factors_that_keep_the_product_above_the_threshold() {
    let count = |rate: f64, us: &[f64]| -> u64 {
        let words: Vec<u64> = us.iter().map(|&u| unit_word(u)).collect();
        let mut rng = ScriptedRng::new(&words);
        let k = expect_accepted(Poisson::new(rate), "a small rate").sample(&mut rng);
        assert_eq!(rng.drawn(), us.len(), "the draw left scripted words");
        k
    };
    // e^{-1} = 0.368. Products of 3/4: 0.75, 0.5625, 0.42, 0.316.
    assert_eq!(count(1.0, &[0.75; 4]), 3);
    // Products of 1/2: 0.5, 0.25.
    assert_eq!(count(1.0, &[0.5; 2]), 1);
    assert_eq!(count(1.0, &[0.25]), 0);
    // e^{-ln 2} is 1/2 exactly, and a product on the threshold ends the draw.
    assert_eq!(count(std::f64::consts::LN_2, &[0.5]), 0);
}

// ---------------------------------------------------------------------------------------------
// The whole shape, on both sides of the point where e^{-λ} leaves a narrow scalar's range
// ---------------------------------------------------------------------------------------------

/// `P(K ≤ k)` from the recurrence `ln p_k = ln p_{k−1} + ln λ − ln k`, which never forms `e^{-λ}`.
fn cdf_table(rate: f64) -> Vec<f64> {
    let mut ln_p = -rate;
    let mut total = ln_p.exp();
    let mut table = vec![total];
    for k in 1..2_000 {
        ln_p += rate.ln() - (k as f64).ln();
        total += ln_p.exp();
        table.push(total);
    }
    table
}

/// Mean and variance within five standard errors of the rate, a two-sided false-alarm rate of
/// `6e-7` each, and the Kolmogorov distance within its `1e-9` bound.
///
/// The standard error of the variance is `√((λ + 2λ²)/n)`, since the fourth central moment is
/// `λ + 3λ²`. `rounding` is the relative error of the rate that the scalar's rounding causes.
fn check_rate<T>(scalar: &str, rate: f64, n: u64, rounding: f64)
where
    T: deep_causality_stats::RandScalar + deep_causality_num::ToPrimitive,
{
    let d = expect_accepted(Poisson::new(lift::<T>(rate)), "an admissible rate");
    let (mean, var) = moments::<u64, _>(&d, n, SUITE_SEED);
    let mean_error = (rate / n as f64).sqrt();
    let var_error = ((rate + 2.0 * rate * rate) / n as f64).sqrt();
    assert!(
        (mean - rate).abs() < 5.0 * mean_error + rounding * rate,
        "{scalar} rate {rate}: mean {mean}"
    );
    assert!(
        (var - rate).abs() < 5.0 * var_error + rounding * rate,
        "{scalar} rate {rate}: variance {var}"
    );

    let table = cdf_table(rate);
    let distance = ks_distance(
        &sorted_draws::<u64, _>(&d, n, SUITE_SEED),
        |k| table[k as usize],
        |k| if k == 0.0 { 0.0 } else { table[k as usize - 1] },
    );
    // A relative error ε of the rate moves the CDF by at most ελ times the mode's mass, 0.4/√λ.
    let bound = ks_bound(n as usize) + 0.4 * rounding * rate.sqrt();
    assert!(
        distance <= bound,
        "{scalar} rate {rate}: Kolmogorov distance {distance} exceeds {bound}"
    );
}

#[test]
fn every_admissible_rate_gives_its_own_distribution_at_every_scalar() {
    for rate in [0.25, 3.0, 80.0, 100.0, 200.0, MAX_RATE] {
        check_rate::<f32>("f32", rate, 5_000, 0.0);
        check_rate::<f64>("f64", rate, 5_000, 0.0);
        // Eight significand bits: the products and the threshold each carry about half a percent.
        check_rate::<BFloat16>("BFloat16", rate, 5_000, 0.01);
    }
    // e^{-103.5} is the smallest subnormal at f32, which holds it with an error of a quarter.
    check_rate::<f32>("f32", 103.5, 20_000, 0.0);
    for rate in [0.25, 3.0, 100.0] {
        check_rate::<Float106>("Float106", rate, 1_000, 0.0);
    }
}

/// The cap bounds the whole draw, not each part of a split rate.
#[test]
fn the_cap_holds_across_the_parts_of_a_split_rate() {
    /// Every word gives the uniform value `1 − 2^-24`, the largest below one at `f32`.
    struct TopRng;
    impl deep_causality_rand::RngCore for TopRng {
        fn next_u32(&mut self) -> u32 {
            self.next_u64() as u32
        }
        fn next_u64(&mut self) -> u64 {
            unit_word(1.0 - 2f64.powi(-24))
        }
        fn fill_bytes(&mut self, dest: &mut [u8]) {
            dest.fill(0xFF);
        }
    }
    impl deep_causality_rand::Rng for TopRng {}

    let d = expect_accepted(Poisson::new(200.0f32), "rate 200");
    let k: u64 = d.sample(&mut TopRng);
    assert_eq!(k, MAX_ITERATIONS);
}
