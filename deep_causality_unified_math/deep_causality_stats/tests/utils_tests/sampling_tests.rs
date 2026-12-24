/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the harness the distribution suites are measured with.
//!
//! Expected values are hand arithmetic, and each assertion helper is checked on both sides.

use deep_causality_num::BFloat16;
use deep_causality_rand::{Distribution, Rng, RngCore};
use deep_causality_stats::utils_tests::sampling::{
    MaxRng, ScriptedRng, ZeroRng, assert_near, draws, expect_accepted, expect_refused, ks_bound,
    ks_distance, lift, moments, quantile, sorted_draws, unit_word,
};
use deep_causality_stats::{Exponential, StandardUniform, StatsError, StatsErrorEnum};

/// A distribution that ignores its generator's value and walks 3, 1, 2 by the word's residue.
struct Residue;

impl Distribution<f64> for Residue {
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> f64 {
        [3.0, 1.0, 2.0][(rng.next_u64() % 3) as usize]
    }
}

#[test]
fn moments_are_the_mean_and_the_population_variance_of_the_draws() {
    let xs = draws::<f64, _>(&Residue, 50, 9);
    assert_eq!(xs.len(), 50);
    let count = |v: f64| xs.iter().filter(|x| **x == v).count() as f64;
    let (ones, twos, threes) = (count(1.0), count(2.0), count(3.0));
    assert!(ones > 0.0 && twos > 0.0 && threes > 0.0 && ones != threes);

    // E[X] and E[X²] − E[X]² from the counts.
    let mean = (ones + 2.0 * twos + 3.0 * threes) / 50.0;
    let var = (ones + 4.0 * twos + 9.0 * threes) / 50.0 - mean * mean;
    let got = moments::<f64, _>(&Residue, 50, 9);
    assert!((got.0 - mean).abs() < 1e-14 && (got.1 - var).abs() < 1e-14);
}

#[test]
fn sorted_draws_are_the_draws_in_order() {
    let mut xs = draws::<f64, _>(&StandardUniform, 100, 3);
    let sorted = sorted_draws::<f64, _>(&StandardUniform, 100, 3);
    assert!(sorted.windows(2).all(|w| w[0] <= w[1]));
    assert_ne!(xs, sorted);
    xs.sort_by(f64::total_cmp);
    assert_eq!(xs, sorted);
    assert_ne!(
        draws::<f64, _>(&StandardUniform, 5, 3),
        draws::<f64, _>(&StandardUniform, 5, 4),
        "the seed selects the sample"
    );
}

#[test]
fn quantile_takes_the_nearest_rank() {
    let xs = [10.0, 20.0, 30.0, 40.0, 50.0];
    for (q, want) in [
        (0.0, 10.0),
        (0.3, 20.0),
        (0.4, 30.0),
        (0.9, 50.0),
        (1.0, 50.0),
    ] {
        assert_eq!(quantile(&xs, q), want, "q = {q}");
    }
}

#[test]
#[should_panic(expected = "a quantile lies in [0, 1]")]
fn quantile_refuses_a_level_above_one() {
    quantile(&[1.0], 1.5);
}

#[test]
fn ks_distance_is_the_largest_gap_on_either_side_of_a_step() {
    let uniform = |x: f64| x;
    // Steps at 0.1, 0.5 and 0.6. The gap after the last step is 1 − 0.6 = 0.4.
    assert!((ks_distance(&[0.1, 0.5, 0.6], uniform, uniform) - 0.4).abs() < 1e-15);
    // The mirror image: the gap before the first step is 0.4 − 0.
    assert!((ks_distance(&[0.4, 0.5, 0.9], uniform, uniform) - 0.4).abs() < 1e-15);
    // A tie is one step from 0 to 2/3, so the gap after it is 2/3 − 1/4.
    let tied = ks_distance(&[0.25, 0.25, 0.75], uniform, uniform);
    assert!((tied - (2.0 / 3.0 - 0.25)).abs() < 1e-15);
}

#[test]
fn ks_distance_of_a_discrete_sample_uses_the_mass_below_the_step() {
    // Half the mass at 0 and half at 1, matched exactly.
    let at_or_below = |x: f64| if x == 0.0 { 0.5 } else { 1.0 };
    let below = |x: f64| if x == 0.0 { 0.0 } else { 0.5 };
    assert_eq!(ks_distance(&[0.0, 0.0, 1.0, 1.0], at_or_below, below), 0.0);
    assert_eq!(ks_distance(&[0.0, 1.0, 1.0, 1.0], at_or_below, below), 0.25);
}

#[test]
fn ks_bound_solves_the_inequality_for_its_false_alarm_rate() {
    for n in [100usize, 50_000] {
        let e = ks_bound(n);
        let alarm = 2.0 * (-2.0 * n as f64 * e * e).exp();
        assert!((alarm / 1e-9 - 1.0).abs() < 1e-12, "n = {n}: {alarm:e}");
    }
}

#[test]
fn assert_near_accepts_a_relative_error_up_to_the_tolerance() {
    assert_near(4.5, 4.0, 0.125, "an eighth of four");
    assert_near(-3.5, -4.0, 0.125, "a negative target");
    assert_near(0.1, 0.0, 0.1, "an absolute error against zero");
}

#[test]
#[should_panic(expected = "the label")]
fn assert_near_rejects_a_larger_relative_error() {
    assert_near(4.6, 4.0, 0.125, "the label");
}

#[test]
#[should_panic(expected = "the label")]
fn assert_near_rejects_a_larger_error_against_zero() {
    assert_near(-0.2, 0.0, 0.1, "the label");
}

#[test]
fn expect_refused_accepts_the_named_kind() {
    expect_refused(
        Exponential::new(0.0f64),
        StatsErrorEnum::NonPositiveScale,
        "a zero rate",
    );
}

#[test]
#[should_panic(expected = "a zero rate: refused with NonPositiveScale")]
fn expect_refused_rejects_another_kind() {
    expect_refused(
        Exponential::new(0.0f64),
        StatsErrorEnum::NonFiniteInput,
        "a zero rate",
    );
}

#[test]
#[should_panic(expected = "a valid rate: the constructor accepted")]
fn expect_refused_rejects_success() {
    expect_refused(
        Exponential::new(1.0f64),
        StatsErrorEnum::NonFiniteInput,
        "a valid rate",
    );
}

#[test]
fn expect_accepted_returns_the_value() {
    assert_eq!(expect_accepted(Ok(7), "seven"), 7);
}

#[test]
#[should_panic(expected = "an error: the constructor refused a valid parameter")]
fn expect_accepted_rejects_an_error() {
    expect_accepted::<u8>(Err(StatsError::EmptyInput("nothing")), "an error");
}

#[test]
fn lift_rounds_to_the_scalar() {
    assert_eq!(lift::<f64>(0.1), 0.1);
    // Eight significand bits: 0.1 rounds to 205·2^-11.
    assert_eq!(lift::<BFloat16>(0.1).to_f64(), 0.10009765625);
}

#[test]
fn the_constant_generators_return_their_word_in_every_form() {
    let mut buffer = [7u8; 5];
    assert_eq!((ZeroRng.next_u32(), ZeroRng.next_u64()), (0, 0));
    ZeroRng.fill_bytes(&mut buffer);
    assert_eq!(buffer, [0; 5]);
    assert_eq!((MaxRng.next_u32(), MaxRng.next_u64()), (u32::MAX, u64::MAX));
    MaxRng.fill_bytes(&mut buffer);
    assert_eq!(buffer, [0xFF; 5]);
}

#[test]
fn the_scripted_generator_plays_its_words_in_order() {
    let mut rng = ScriptedRng::new(&[1 << 40 | 5, 6, 0x0807_0605_0403_0201, 0x0A09]);
    assert_eq!(rng.next_u32(), 5, "the low half of the word");
    assert_eq!(rng.next_u64(), 6);
    let mut buffer = [0u8; 10];
    rng.fill_bytes(&mut buffer);
    assert_eq!(buffer, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(rng.drawn(), 4);
}

#[test]
#[should_panic(expected = "more words than the script holds")]
fn the_scripted_generator_refuses_to_run_past_its_script() {
    let mut rng = ScriptedRng::new(&[1]);
    rng.next_u64();
    rng.next_u64();
}

#[test]
fn a_unit_word_draws_its_value() {
    for u in [0.0, 2f64.powi(-53), 0.375, 1.0 - 2f64.powi(-53)] {
        let got: f64 = StandardUniform.sample(&mut ScriptedRng::new(&[unit_word(u)]));
        assert_eq!(got, u);
    }
}
