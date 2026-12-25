/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The sequential probability ratio test, against Wald's published results.
//!
//! With type I and type II error `α`, the test stops at the first sample where the log-likelihood
//! ratio leaves `(ln(α/(1−α)), ln((1−α)/α))` (Wald, "Sequential Tests of Statistical Hypotheses",
//! Annals of Mathematical Statistics 16(2), 1945). A constant outcome moves the ratio by the same
//! step at every sample, so the stopping sample has a closed form and pins every constant in the
//! test. Random outcomes are checked against the error rates.

use core::cell::Cell;
use core::fmt::Debug;
use deep_causality_num::{BFloat16, Float106};
use deep_causality_uncertain::{
    RandScalar, SampleSession, Uncertain, UncertainBool, UncertainError, sprt_eval,
};

const SEED: u64 = 0x5EED_2026;

thread_local! {
    /// How many outcomes the current test has drawn.
    static DRAWN: Cell<usize> = const { Cell::new(0) };
}

/// Counts one draw and returns how many came before it.
fn count_draw() -> usize {
    DRAWN.with(|drawn| drawn.replace(drawn.get() + 1))
}

/// An outcome that is always `value` and counts its draws.
fn counted(value: bool) -> UncertainBool<f64> {
    let outcome: fn(f64) -> bool = if value {
        |_| {
            count_draw();
            true
        }
    } else {
        |_| {
            count_draw();
            false
        }
    };
    Uncertain::point(0.0).map_to_bool(outcome)
}

/// Runs the test from index 0 and returns the decision with the number of draws it took.
fn decide(
    event: &UncertainBool<f64>,
    threshold: f64,
    confidence: f64,
    epsilon: f64,
    max_samples: usize,
) -> (bool, usize) {
    DRAWN.with(|drawn| drawn.set(0));
    let session = SampleSession::seeded(SEED);
    let decision = sprt_eval::evaluate_hypothesis(
        event,
        &session,
        threshold,
        confidence,
        epsilon,
        max_samples,
        0,
    )
    .expect("the outcome draws");
    (decision, DRAWN.with(Cell::get))
}

/// Draws are taken in batches of ten, so the stopping sample is rounded up to a multiple of ten.
///
/// The exact stopping point is in the comment of each row: `ln((1−α)/α) / |ln(p₁/p₀)|` for a
/// constant `true` and the same with `1 − p` for a constant `false`.
#[test]
fn a_constant_outcome_stops_at_walds_boundary() {
    // (outcome, threshold, confidence, epsilon, draws)
    let rows = [
        (true, 0.5, 0.95, 0.05, 20),  // 14.67
        (false, 0.5, 0.95, 0.05, 20), // 14.67
        (true, 0.5, 0.99, 0.05, 30),  // 22.90
        (false, 0.5, 0.99, 0.05, 30), // 22.90
        (true, 0.5, 0.95, 0.1, 10),   // 7.26
        (true, 0.8, 0.95, 0.05, 30),  // 23.52
        (false, 0.8, 0.95, 0.05, 10), // 5.76
        (true, 0.2, 0.95, 0.05, 10),  // 5.76
        (false, 0.2, 0.95, 0.05, 30), // 23.52
        (true, 0.5, 0.8, 0.01, 40),   // 34.65
        (false, 0.5, 0.8, 0.01, 40),  // 34.65
        (true, 0.5, 0.7, 0.01, 30),   // 21.18
        (false, 0.5, 0.7, 0.01, 30),  // 21.18
    ];
    for (outcome, threshold, confidence, epsilon, draws) in rows {
        assert_eq!(
            decide(&counted(outcome), threshold, confidence, epsilon, 1000),
            (outcome, draws),
            "constant {outcome}, threshold {threshold}, confidence {confidence}, epsilon {epsilon}"
        );
    }
}

/// A band that would leave `[0, 1]` ends at the bound: `p₀ = 0` for a threshold of 0.03 and an
/// epsilon of 0.05, `p₁ = 1` for its mirror. Both stop at 35.31 rounded up.
#[test]
fn a_band_is_cut_at_the_ends_of_the_unit_interval() {
    assert_eq!(decide(&counted(false), 0.03, 0.95, 0.05, 1000), (false, 40));
    assert_eq!(decide(&counted(true), 0.97, 0.95, 0.05, 1000), (true, 40));
}

/// With `p₁ = 1` a single `false` has probability zero under the alternative, and with `p₀ = 0` a
/// single `true` has probability zero under the null. Either decides in the first batch.
#[test]
fn an_impossible_outcome_decides_in_the_first_batch() {
    assert_eq!(decide(&counted(false), 0.95, 0.95, 0.05, 1000), (false, 10));
    assert_eq!(decide(&counted(true), 0.05, 0.95, 0.05, 1000), (true, 10));

    // Without a band both hypotheses sit on the bound, and the same outcome refutes them at once.
    assert_eq!(decide(&counted(false), 1.0, 0.95, 0.0, 1000), (false, 10));
    assert_eq!(decide(&counted(true), 0.0, 0.95, 0.0, 1000), (true, 10));

    let session = SampleSession::seeded(SEED);
    let rare = UncertainBool::<f64>::bernoulli(0.035);
    let likely = UncertainBool::<f64>::bernoulli(0.965);
    assert!(!sprt_eval::evaluate_hypothesis(&rare, &session, 0.95, 0.95, 0.05, 1000, 0).unwrap());
    assert!(sprt_eval::evaluate_hypothesis(&likely, &session, 0.05, 0.95, 0.05, 1000, 0).unwrap());
}

/// An outcome split evenly around a threshold of one half keeps the ratio at zero. The test then
/// uses its whole budget, and the frequency decides.
#[test]
fn an_undecided_test_draws_exactly_its_budget() {
    let alternating = Uncertain::<f64>::point(0.0).map_to_bool(|_| count_draw().is_multiple_of(2));

    for budget in [0, 1, 9, 10, 11, 25, 200] {
        let (decision, draws) = decide(&alternating, 0.5, 0.95, 0.05, budget);
        assert_eq!(draws, budget, "budget {budget}");
        // `true` comes first, so an odd budget holds one more `true` than `false`.
        assert_eq!(decision, budget % 2 == 1, "budget {budget}");
    }
}

/// Full confidence leaves no error to spend, so only an impossible outcome or the budget ends the
/// test, and the frequency decides.
#[test]
fn full_confidence_uses_the_whole_budget() {
    assert_eq!(decide(&counted(true), 0.5, 1.0, 0.05, 300), (true, 300));
    assert_eq!(decide(&counted(false), 0.5, 1.0, 0.05, 300), (false, 300));
}

/// The frequency must exceed the threshold: a certain event does not exceed a threshold of one, an
/// impossible one does not exceed zero.
#[test]
fn the_ends_of_the_threshold_range_are_strict() {
    for epsilon in [0.0, 0.01] {
        assert!(!decide(&counted(false), 0.0, 0.95, epsilon, 100).0);
        assert!(decide(&counted(true), 0.0, 0.95, epsilon, 100).0);
        assert!(!decide(&counted(false), 1.0, 0.95, epsilon, 100).0);
        assert!(!decide(&counted(true), 1.0, 0.95, epsilon, 100).0);
    }
}

/// A budget of one or three draws cannot reach a boundary at an epsilon of `1e-4`, so the decision
/// is the majority of the draws at the indices the test visited.
#[test]
fn the_draws_start_at_the_initial_index() {
    let session = SampleSession::seeded(SEED);
    let coin = UncertainBool::<f64>::bernoulli(0.5);
    let at = |index: u64| coin.sample_at(&session, index).expect("draw");
    let decided = |budget: usize, start: u64| {
        sprt_eval::evaluate_hypothesis(&coin, &session, 0.5, 0.95, 1e-4, budget, start)
            .expect("decide")
    };

    for start in (0..64).chain([u64::MAX - 1, u64::MAX]) {
        assert_eq!(decided(1, start), at(start), "one draw at {start}");

        let hits = (0..3).filter(|&i| at(start.wrapping_add(i))).count();
        assert_eq!(decided(3, start), hits >= 2, "three draws from {start}");
    }
}

/// How often the test decides `verdict` over `runs` independent sessions.
fn frequency_of(verdict: bool, p: f64, confidence: f64, runs: u64) -> f64 {
    let event = UncertainBool::<f64>::bernoulli(p);
    let hits = (0..runs)
        .filter(|&seed| {
            let session = SampleSession::seeded(seed);
            sprt_eval::evaluate_hypothesis(&event, &session, 0.5, confidence, 0.1, 5000, 0)
                .expect("decide")
                == verdict
        })
        .count();
    hits as f64 / runs as f64
}

/// Wald bounds the type I error at `p₀` by `α/(1−β)` and the type II error at `p₁` by `β/(1−α)`.
/// The allowance above the bound is five standard errors of the observed frequency.
#[test]
fn the_error_rates_stay_below_walds_bound() {
    const RUNS: u64 = 1000;
    for confidence in [0.9, 0.95, 0.99] {
        let bound = (1.0 - confidence) / confidence;
        let allowed = bound + 5.0 * (bound * (1.0 - bound) / RUNS as f64).sqrt();

        let type_1 = frequency_of(true, 0.4, confidence, RUNS);
        let type_2 = frequency_of(false, 0.6, confidence, RUNS);
        assert!(type_1 <= allowed, "type I at {confidence}: {type_1}");
        assert!(type_2 <= allowed, "type II at {confidence}: {type_2}");
    }
}

/// A test asked for less confidence spends the error it is given.
///
/// At a confidence of 0.6 one batch of ten decides unless it splits evenly, so at `p = 0.6` the
/// error is at least `P(Binomial(10, 0.6) ≤ 4) = 0.166`.
#[test]
fn a_lower_confidence_errs_more_often() {
    const RUNS: u64 = 1000;
    let error = frequency_of(false, 0.6, 0.6, RUNS);
    let slack = 5.0 * (0.166_f64 * 0.834 / RUNS as f64).sqrt();
    assert!(error >= 0.166 - slack, "error at confidence 0.6: {error}");
}

/// A fair coin against thresholds near the two ends of the range, at every scalar.
///
/// At `BFloat16` the lower edge of the first band and the distance of the upper edge of the second
/// from one are both smaller than the scalar's epsilon, and both outcomes still have to count.
fn a_coin_is_placed_against_extreme_thresholds<R: RandScalar>(scalar: &str) {
    let at = |v: f64| R::from_f64(v).expect("a literal converts");
    let session = SampleSession::seeded(SEED);
    let coin = UncertainBool::<R>::bernoulli(at(0.5));
    let exceeds = |threshold: f64, epsilon: f64| {
        coin.to_bool(&session, at(threshold), at(0.95), at(epsilon), 2000)
            .expect("decide")
    };

    assert!(exceeds(0.01, 0.005), "{scalar}: 0.5 exceeds 0.01");
    assert!(exceeds(0.004, 0.001), "{scalar}: 0.5 exceeds 0.004");
    assert!(!exceeds(0.99, 0.005), "{scalar}: 0.5 does not exceed 0.99");
    assert!(exceeds(0.3, 0.05), "{scalar}: 0.5 exceeds 0.3");
    assert!(!exceeds(0.7, 0.05), "{scalar}: 0.5 does not exceed 0.7");
}

#[test]
fn extreme_thresholds_are_decided_at_every_scalar() {
    a_coin_is_placed_against_extreme_thresholds::<BFloat16>("BFloat16");
    a_coin_is_placed_against_extreme_thresholds::<f32>("f32");
    a_coin_is_placed_against_extreme_thresholds::<f64>("f64");
    a_coin_is_placed_against_extreme_thresholds::<Float106>("Float106");
}

#[test]
fn a_failing_draw_is_reported() {
    let session = SampleSession::seeded(SEED);
    let invalid = UncertainBool::<f64>::bernoulli(2.0);
    assert!(matches!(
        sprt_eval::evaluate_hypothesis(&invalid, &session, 0.5, 0.95, 0.01, 10, 0),
        Err(UncertainError::BernoulliDistributionError(_))
    ));
}

fn check_confidence_range<R: RandScalar + Debug>(scalar: &str) {
    let at = |percent: u32| {
        R::from_u32(percent).expect("a percentage") / R::from_u32(100).expect("a hundred")
    };
    let (half, epsilon) = (at(50), at(5));
    let certain = UncertainBool::<R>::point(true);
    let session = SampleSession::seeded(SEED);
    let decide = |confidence: R| certain.to_bool(&session, half, confidence, epsilon, 100);

    for accepted in [at(51), at(95), at(100)] {
        assert!(
            matches!(decide(accepted), Ok(true)),
            "{scalar}: {accepted:?}"
        );
    }
    for refused in [at(50), at(5), at(0), -at(95), at(101), R::nan()] {
        assert!(
            matches!(decide(refused), Err(UncertainError::ConfidenceError(_))),
            "{scalar}: {refused:?}"
        );
    }
}

/// At a confidence of 0.5 or less the two boundaries meet or swap, and a certain event would be
/// reported as not exceeding one half.
#[test]
fn a_confidence_outside_its_range_is_refused() {
    check_confidence_range::<BFloat16>("BFloat16");
    check_confidence_range::<f32>("f32");
    check_confidence_range::<f64>("f64");
    check_confidence_range::<Float106>("Float106");
}

fn check_threshold_and_epsilon<R: RandScalar + Debug>(scalar: &str) {
    let at = |percent: u32| {
        R::from_u32(percent).expect("a percentage") / R::from_u32(100).expect("a hundred")
    };
    let certain = UncertainBool::<R>::point(true);
    let session = SampleSession::seeded(SEED);
    let decide =
        |threshold: R, epsilon: R| certain.to_bool(&session, threshold, at(95), epsilon, 100);

    assert!(matches!(decide(at(50), at(0)), Ok(true)), "{scalar}");
    for (threshold, epsilon) in [(R::nan(), at(5)), (at(50), R::nan()), (at(50), -at(5))] {
        assert!(
            matches!(
                decide(threshold, epsilon),
                Err(UncertainError::ConfidenceError(_))
            ),
            "{scalar}: threshold {threshold:?}, epsilon {epsilon:?}"
        );
    }
}

/// A NaN threshold is exceeded by nothing, and a negative epsilon swaps the two hypotheses: a
/// certain event would be reported as not exceeding one half.
#[test]
fn a_threshold_or_epsilon_without_meaning_is_refused() {
    check_threshold_and_epsilon::<BFloat16>("BFloat16");
    check_threshold_and_epsilon::<f32>("f32");
    check_threshold_and_epsilon::<f64>("f64");
    check_threshold_and_epsilon::<Float106>("Float106");
}
