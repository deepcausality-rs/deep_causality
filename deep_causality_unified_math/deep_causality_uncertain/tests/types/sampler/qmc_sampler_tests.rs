/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the Quasi-Monte-Carlo sampler and its opt-in batch estimators.

use deep_causality_ast::ConstTree;
use deep_causality_num::{BFloat16, Float, Float106};
use deep_causality_rand::SobolSequence;
use deep_causality_stats::standard_normal_inverse_cdf;
use deep_causality_stats::utils_tests::sampling::ks_distance;
use deep_causality_uncertain::{
    LogicalOperator, Node, QmcSampler, RandScalar, Sample, SampleSession, Sampler,
    SequentialSampler, Uncertain, UncertainBool, UncertainError,
};

const SEED: u64 = 0x5EED_2026;

fn f106(x: f64) -> Float106 {
    Float106::from(x)
}

// =============================================================================
// Dimension assignment and static-structure validation
// =============================================================================

#[test]
fn test_dimension_equals_stochastic_leaf_count() {
    let u = Uncertain::normal(0.0, 1.0) + Uncertain::normal(0.0, 1.0) + Uncertain::normal(0.0, 1.0);
    let sampler = QmcSampler::new(&u, None).unwrap();
    assert_eq!(sampler.dimension(), 3);
}

#[test]
fn test_point_only_tree_has_zero_dimensions() {
    let u = Uncertain::<f64>::point(5.0);
    let sampler = QmcSampler::new(&u, None).unwrap();
    assert_eq!(sampler.dimension(), 0);
    // A point tree samples to its constant regardless of index.
    let v = u.sample_with_index_qmc(0, &sampler).unwrap();
    assert_eq!(v, 5.0);
}

#[test]
fn test_same_index_is_reproducible_distinct_index_differs() {
    let u = Uncertain::normal(0.0, 1.0) + Uncertain::uniform(0.0, 1.0);
    let sampler = QmcSampler::new(&u, None).unwrap();
    let a0 = u.sample_with_index_qmc(4, &sampler).unwrap();
    let a0_again = u.sample_with_index_qmc(4, &sampler).unwrap();
    let a1 = u.sample_with_index_qmc(5, &sampler).unwrap();
    assert_eq!(a0, a0_again, "same index must reproduce the same sample");
    assert_ne!(a0, a1, "distinct indices must give distinct Sobol points");
}

#[test]
fn test_reject_branch_divergent_conditional() {
    let cond = UncertainBool::<f64>::bernoulli(0.5);
    let if_true = Uncertain::normal(0.0, 1.0);
    let if_false = Uncertain::normal(5.0, 1.0); // different leaf → divergent
    let u = Uncertain::conditional(cond, if_true, if_false);

    let err = QmcSampler::new(&u, None).unwrap_err();
    assert!(matches!(err, UncertainError::SamplingError(_)));
}

#[test]
fn test_accept_conditional_sharing_leaves() {
    // Both branches reference the same leaf node → identical distribution sets → accepted.
    let cond = UncertainBool::<f64>::bernoulli(0.5);
    let shared = Uncertain::normal(0.0, 1.0);
    let u = Uncertain::conditional(cond, shared.clone(), shared);
    assert!(QmcSampler::new(&u, None).is_ok());
}

/// The direction-number table holds 16 dimensions: a sum of 16 independent leaves is served and one
/// of 17 is refused.
#[test]
fn test_over_dimension_tree_is_rejected() {
    let sum_of = |leaves: usize| {
        (1..leaves).fold(Uncertain::<f64>::normal(0.0, 1.0), |sum, _| {
            sum + Uncertain::normal(0.0, 1.0)
        })
    };

    let served = QmcSampler::new(&sum_of(16), None).expect("16 dimensions are served");
    assert_eq!(served.dimension(), 16);

    match QmcSampler::new(&sum_of(17), None) {
        Err(UncertainError::SamplingError(message)) => assert!(message.contains("17"), "{message}"),
        other => panic!("17 dimensions must be refused, got {other:?}"),
    }
}

/// A leaf reached along `2^64` paths is visited once, by the dimension pre-pass, by the check that
/// compares the branches of a conditional, and by the evaluation.
#[test]
fn test_a_deeply_shared_graph_is_visited_once_per_node() {
    let x = Uncertain::<f64>::normal(3.0, 2.0);
    let scaled = (0..64).fold(x.clone(), |sum, _| sum.clone() + sum);
    let factor = 2.0_f64.powi(64);

    let sampler = QmcSampler::new(&scaled, Some(SEED)).expect("one leaf");
    assert_eq!(sampler.dimension(), 1);

    let alone = QmcSampler::new(&x, Some(SEED)).expect("one leaf");
    let selected = Uncertain::conditional(x.greater_than(3.0), scaled.clone(), -scaled.clone());
    let selecting = QmcSampler::new(&selected, Some(SEED)).expect("both branches draw x");
    for index in 0..16 {
        let once = x.sample_with_index_qmc(index, &alone).expect("draw");
        let expected = once * factor;
        assert_eq!(
            scaled.sample_with_index_qmc(index, &sampler).expect("draw"),
            expected
        );
        assert_eq!(
            selected
                .sample_with_index_qmc(index, &selecting)
                .expect("draw"),
            if once > 3.0 { expected } else { -expected }
        );
    }
}

/// Leaves take dimensions in traversal order: left operand first, then right.
#[test]
fn test_each_leaf_reads_its_own_sobol_dimension() {
    let graph = Uncertain::<f64>::normal(10.0, 2.0) - Uncertain::uniform(4.0, 8.0);
    let sampler = QmcSampler::new(&graph, Some(SEED)).expect("two leaves");
    let sobol = SobolSequence::new_shifted(2, SEED).expect("two dimensions");

    for index in 0..64 {
        let z = standard_normal_inverse_cdf(sobol.coordinate(index, 0));
        let u: f64 = sobol.coordinate(index, 1);
        let expected = (10.0 + 2.0 * z) - (4.0 + 4.0 * u);
        let drawn = graph.sample_with_index_qmc(index, &sampler).expect("draw");
        assert!(
            (drawn - expected).abs() <= 1e-14 * expected.abs().max(1.0),
            "index {index}: {drawn} against {expected}"
        );
    }
}

#[test]
fn test_dimension_assignment_walks_every_static_node_kind() {
    // One graph touching the arithmetic, negation, comparison, logical, function, and conditional
    // arms of `assign_dimensions` / `collect_stochastic_leaves`. Both conditional branches share
    // the exact same leaves, so the branch-divergence guard accepts it.
    let n = Uncertain::normal(0.0, 1.0);
    let uni = Uncertain::uniform(0.0, 1.0);
    // A rich numeric branch: negation, arithmetic, an f64 `map` (FunctionOpReal).
    let branch = ((-n.clone()) + uni.clone()).map(|x| x + 1.0);
    // A boolean condition mixing a comparison and a logical `&` over the same leaves.
    let cond = n.clone().greater_than(0.0) & uni.clone().less_than(0.5);
    let u = Uncertain::conditional(cond, branch.clone(), branch);

    let sampler = QmcSampler::new(&u, None).expect("static structure with shared leaves is valid");
    // Two distinct stochastic leaves (the normal and the uniform).
    assert_eq!(sampler.dimension(), 2);
}

#[test]
fn test_f106_dimension_assignment() {
    let u = Uncertain::<Float106>::normal(f106(0.0), f106(1.0))
        + Uncertain::<Float106>::uniform(f106(0.0), f106(1.0));
    let sampler = QmcSampler::new(&u, None).unwrap();
    assert_eq!(sampler.dimension(), 2);
}

#[test]
fn test_branch_leaf_collection_walks_nested_conditional_and_bool_logical() {
    // A numeric branch containing a *nested* conditional whose boolean condition mixes a
    // comparison and a logical `&` over a Bernoulli leaf. `collect_stochastic_leaves` recurses
    // through the conditional / comparison / logical / bool-leaf arms while validating the outer
    // conditional's branches. Both outer branches share the identical subtree, so it is accepted.
    let b = UncertainBool::<f64>::bernoulli(0.5);
    let n = Uncertain::normal(0.0, 1.0);
    let inner_cond = n.clone().greater_than(0.0) & b;
    let inner = Uncertain::conditional(inner_cond, n.clone(), n);
    let outer_cond = UncertainBool::<f64>::bernoulli(0.5);
    let u = Uncertain::conditional(outer_cond, inner.clone(), inner);

    assert!(QmcSampler::new(&u, None).is_ok());
}

#[test]
fn test_f106_branch_leaf_collection() {
    // The `Float106` arm of `collect_stochastic_leaves`, reached by validating an f106 conditional.
    let cond = UncertainBool::<Float106>::bernoulli(f106(0.5));
    let shared = Uncertain::<Float106>::normal(f106(0.0), f106(1.0));
    let u = Uncertain::conditional(cond, shared.clone(), shared);
    assert!(QmcSampler::new(&u, None).is_ok());
}

// =============================================================================
// Batch estimators
// =============================================================================

/// The first 1024 points of one Sobol dimension put one point in each of the 1024 equal cells, so
/// the empirical distribution of a leaf is within one cell of its CDF everywhere, and any
/// probability is within one cell of its value.
#[test]
fn test_a_leaf_fills_its_distribution_evenly() {
    const N: usize = 1024;
    let cell = 1.0 / N as f64 + 1e-12;
    let sorted = |u: &Uncertain<f64>, seed: Option<u64>| {
        let sampler = QmcSampler::new(u, seed).expect("one leaf");
        let mut drawn: Vec<f64> = (0..N as u64)
            .map(|i| u.sample_with_index_qmc(i, &sampler).expect("draw"))
            .collect();
        drawn.sort_by(f64::total_cmp);
        drawn
    };
    let phi = |x: f64| (f106(0.5) * (-f106(x) / f106(2.0).sqrt()).erfc()).to_f64();

    for seed in [None, Some(42)] {
        let normal = sorted(&Uncertain::normal(5.0, 2.0), seed);
        let cdf = |x: f64| phi((x - 5.0) / 2.0);
        assert!(ks_distance(&normal, cdf, cdf) <= cell, "normal, {seed:?}");

        let uniform = sorted(&Uncertain::uniform(-3.0, 5.0), seed);
        let cdf = |x: f64| (x + 3.0) / 8.0;
        assert!(ks_distance(&uniform, cdf, cdf) <= cell, "uniform, {seed:?}");
    }

    for p in [0.1, 0.3, 0.8] {
        let estimate = UncertainBool::<f64>::bernoulli(p)
            .estimate_probability_qmc(N, 99)
            .expect("estimate");
        assert!((estimate - p).abs() <= cell, "{estimate} against {p}");
    }
}

#[test]
fn test_expected_value_qmc_matches_mean() {
    // One point per cell bounds the error of the mean of uniform(2, 8) by the cell width 6/512.
    let mean = Uncertain::<f64>::uniform(2.0, 8.0)
        .expected_value_qmc(512, 0xABCD)
        .unwrap();
    assert!((mean - 5.0).abs() <= 6.0 / 512.0, "QMC mean {mean}");

    // The tails of a normal are unbounded; 0.02 is a quarter of the Monte-Carlo standard error.
    let mean = Uncertain::<f64>::normal(5.0, 2.0)
        .expected_value_qmc(512, 0xABCD)
        .unwrap();
    assert!((mean - 5.0).abs() < 0.02, "QMC mean {mean}");
}

#[test]
fn test_qmc_is_a_function_of_its_seed() {
    let u = Uncertain::<f64>::normal(1.0, 3.0);
    let mean = |seed| u.expected_value_qmc(256, seed).unwrap();
    let spread = |seed| u.standard_deviation_qmc(256, seed).unwrap();

    assert_eq!(mean(42), mean(42));
    assert_ne!(mean(42), mean(43));
    assert_eq!(spread(42), spread(42));
    assert_ne!(spread(42), spread(43));
}

/// Root-mean-square error of an estimator of `E[x·y + x] = 3/4`, for independent uniforms on
/// `[0, 1)`, over 64 seeds.
fn rms_error(estimate: impl Fn(&Uncertain<f64>, u64) -> f64) -> f64 {
    let x = Uncertain::<f64>::uniform(0.0, 1.0);
    let y = Uncertain::<f64>::uniform(0.0, 1.0);
    let graph = x.clone() * y + x;
    let total: f64 = (0..64)
        .map(|seed| (estimate(&graph, seed) - 0.75).powi(2))
        .sum();
    (total / 64.0).sqrt()
}

/// Sixteen times the points divides a Monte-Carlo error by 4 and a quasi-Monte-Carlo error by
/// nearly 16. An RMS over 64 seeds has a relative standard error of 9 %, so a ratio of two of them
/// has 12.5 %: 4 stays below 6.5 and the quasi-Monte-Carlo ratio, whose logarithmic factor costs
/// less than two, stays above 8.
#[test]
fn test_qmc_converges_at_a_higher_order_than_mc() {
    let mc = |n: usize| {
        rms_error(|graph, seed| {
            graph
                .expected_value(&SampleSession::seeded(seed), n)
                .expect("mean")
        })
    };
    let qmc = |n: usize| rms_error(|graph, seed| graph.expected_value_qmc(n, seed).expect("mean"));

    let (mc_coarse, mc_fine) = (mc(64), mc(1024));
    let (qmc_coarse, qmc_fine) = (qmc(64), qmc(1024));

    let mc_ratio = mc_coarse / mc_fine;
    let qmc_ratio = qmc_coarse / qmc_fine;
    assert!((2.5..6.5).contains(&mc_ratio), "MC ratio {mc_ratio}");
    assert!(qmc_ratio > 8.0, "QMC ratio {qmc_ratio}");
    assert!(qmc_fine < mc_fine / 10.0, "QMC {qmc_fine}, MC {mc_fine}");
}

/// Two leaves are two variables and one leaf is one, by the second moment:
/// `E[x·y] = 1/4` and `E[x·x] = 1/3` for uniforms on `[0, 1)`.
#[test]
fn test_independent_leaves_are_independent_and_a_shared_leaf_is_one_variable() {
    let x = Uncertain::<f64>::uniform(0.0, 1.0);
    let y = Uncertain::<f64>::uniform(0.0, 1.0);

    let apart = (x.clone() * y).expected_value_qmc(4096, 7).expect("mean");
    let shared = (x.clone() * x.clone())
        .expected_value_qmc(4096, 7)
        .expect("mean");
    assert!((apart - 0.25).abs() < 1e-3, "E[xy] = {apart}");
    assert!((shared - 1.0 / 3.0).abs() < 1e-3, "E[xx] = {shared}");

    let nothing = x.clone() - x;
    assert_eq!(nothing.standard_deviation_qmc(64, 7).expect("sd"), 0.0);
    assert_eq!(nothing.expected_value_qmc(64, 7).expect("mean"), 0.0);
}

#[test]
fn test_standard_deviation_qmc_matches_the_closed_form() {
    // uniform(2, 8) has standard deviation 6/sqrt(12) = sqrt(3).
    let sd = Uncertain::<f64>::uniform(2.0, 8.0)
        .standard_deviation_qmc(1024, 7)
        .unwrap();
    assert!((sd - 3.0_f64.sqrt()).abs() < 0.005, "QMC sd {sd}");

    let sd = Uncertain::<f64>::normal(0.0, 2.0)
        .standard_deviation_qmc(4096, 7)
        .unwrap();
    assert!((sd - 2.0).abs() < 0.02, "QMC sd {sd}");
}

/// Two points have the standard deviation `|a − b|/√2`, with the `n − 1` denominator.
#[test]
fn test_standard_deviation_qmc_of_two_points() {
    let u = Uncertain::<f64>::uniform(0.0, 1.0);
    let sampler = QmcSampler::new(&u, Some(7)).unwrap();
    let a = u.sample_with_index_qmc(0, &sampler).unwrap();
    let b = u.sample_with_index_qmc(1, &sampler).unwrap();

    let sd = u.standard_deviation_qmc(2, 7).unwrap();
    let expected = (a - b).abs() / 2.0_f64.sqrt();
    assert!((sd - expected).abs() < 1e-15, "{sd} against {expected}");
}

#[test]
fn test_qmc_batch_rejects_dynamic_tree() {
    let coin = || UncertainBool::<f64>::bernoulli(0.5);
    let u = Uncertain::conditional(
        coin(),
        Uncertain::<f64>::normal(0.0, 1.0),
        Uncertain::normal(9.0, 1.0),
    );
    assert!(matches!(
        u.expected_value_qmc(64, 1),
        Err(UncertainError::SamplingError(_))
    ));
    assert!(matches!(
        u.standard_deviation_qmc(64, 1),
        Err(UncertainError::SamplingError(_))
    ));
    assert!(matches!(
        UncertainBool::conditional(coin(), coin(), coin()).estimate_probability_qmc(64, 1),
        Err(UncertainError::SamplingError(_))
    ));
}

/// Every parameter the Monte-Carlo path refuses is refused here, with the same error.
#[test]
fn test_qmc_refuses_the_parameters_monte_carlo_refuses() {
    let session = SampleSession::seeded(SEED);

    for sd in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let u = Uncertain::<f64>::normal(0.0, sd);
        let quasi = u.expected_value_qmc(8, 1);
        assert!(
            matches!(quasi, Err(UncertainError::NormalDistributionError(_))),
            "sd {sd}: {quasi:?}"
        );
        assert!(matches!(
            u.sample_at(&session, 0),
            Err(UncertainError::NormalDistributionError(_))
        ));
    }
    for (low, high) in [
        (5.0, 1.0),
        (1.0, 1.0),
        (f64::NAN, 1.0),
        (0.0, f64::INFINITY),
        (f64::MIN, f64::MAX),
    ] {
        let u = Uncertain::<f64>::uniform(low, high);
        let quasi = u.expected_value_qmc(8, 1);
        assert!(
            matches!(quasi, Err(UncertainError::UniformDistributionError(_))),
            "[{low}, {high}): {quasi:?}"
        );
        assert!(matches!(
            u.sample_at(&session, 0),
            Err(UncertainError::UniformDistributionError(_))
        ));
    }
    for p in [-0.1, 1.1, f64::NAN] {
        let u = UncertainBool::<f64>::bernoulli(p);
        let quasi = u.estimate_probability_qmc(8, 1);
        assert!(
            matches!(quasi, Err(UncertainError::BernoulliDistributionError(_))),
            "p {p}: {quasi:?}"
        );
        assert!(matches!(
            u.sample_at(&session, 0),
            Err(UncertainError::BernoulliDistributionError(_))
        ));
    }
}

/// The interval of a uniform is half-open: no draw rounds onto `high`, whatever the scalar.
fn uniform_draws_stay_below_high<R: RandScalar>(scalar: &str) {
    let at = |v: f64| R::from_f64(v).expect("a literal converts");
    for (low, high) in [
        (0.0, 1.0),
        (-3.0, 4.0),
        (-1.0, 0.0),
        (100.0, 101.0),
        (-8.0, -4.0),
    ] {
        let u = Uncertain::<R>::uniform(at(low), at(high));
        let sampler = QmcSampler::new(&u, None).expect("one leaf");
        for index in 0..4096 {
            let drawn = u.sample_with_index_qmc(index, &sampler).expect("draw");
            assert!(
                drawn >= at(low) && drawn < at(high),
                "{scalar}: index {index} left [{low}, {high})"
            );
        }
    }
}

#[test]
fn test_qmc_uniform_draws_stay_in_the_half_open_interval() {
    uniform_draws_stay_below_high::<BFloat16>("BFloat16");
    uniform_draws_stay_below_high::<f32>("f32");
    uniform_draws_stay_below_high::<f64>("f64");
    uniform_draws_stay_below_high::<Float106>("Float106");
}

/// An interval whose only value is `low` gives `low` at every index.
#[test]
fn test_qmc_uniform_over_one_value() {
    let one_value = [
        (0.0, f64::from_bits(1)),
        (1.0, 1.0 + f64::EPSILON),
        (-1.0 - f64::EPSILON, -1.0),
    ];
    for (low, high) in one_value {
        let u = Uncertain::<f64>::uniform(low, high);
        let sampler = QmcSampler::new(&u, None).expect("one leaf");
        for index in 0..32 {
            assert_eq!(u.sample_with_index_qmc(index, &sampler).expect("draw"), low);
        }
    }
}

/// A quantile that rounds onto `high` gives the scalar next below it.
///
/// The spacing of BFloat16 is `2^-1` on `[64, 128)`, `2^-7` on `[1, 2)` and `2^-5` on `[4, 8)`,
/// which is the side of `-4` the draws come from.
#[test]
fn test_qmc_uniform_reaches_the_value_next_to_high() {
    for (low, high, top) in [
        (100.0, 101.0, 100.5),
        (1.0, 1.0625, 1.0625 - 0.0078125),
        (-8.0, -4.0, -4.03125),
    ] {
        let u = Uncertain::<BFloat16>::uniform(BFloat16::from(low), BFloat16::from(high));
        let sampler = QmcSampler::new(&u, None).expect("one leaf");
        let sobol = SobolSequence::new(1).expect("one dimension");
        let mut drawn: Vec<(f64, f64)> = (0..4096)
            .map(|i| {
                let value = u.sample_with_index_qmc(i, &sampler).expect("draw");
                (sobol.coordinate(i, 0), value.to_f64())
            })
            .collect();
        drawn.sort_by(|a, b| a.0.total_cmp(&b.0));

        assert_eq!(drawn[drawn.len() - 1].1, top, "[{low}, {high})");
        assert!(
            drawn.is_sorted_by(|a, b| a.1 <= b.1),
            "[{low}, {high}): a larger coordinate gives a value at least as large"
        );
    }
}

/// The sequence has `2^32` points and no more.
#[test]
fn test_qmc_refuses_an_index_beyond_the_sequence() {
    let u = Uncertain::<f64>::uniform(0.0, 1.0);
    let sampler = QmcSampler::new(&u, None).expect("one leaf");

    let last = u64::from(u32::MAX);
    assert!((0.0..1.0).contains(&u.sample_with_index_qmc(last, &sampler).expect("draw")));
    for index in [last + 1, u64::MAX] {
        match u.sample_with_index_qmc(index, &sampler) {
            Err(UncertainError::SamplingError(message)) => {
                assert!(message.contains(&index.to_string()), "{message}")
            }
            other => panic!("index {index} must be refused, got {other:?}"),
        }
    }
}

// --- evaluate_node arm coverage (each draws through the QMC sampler) ---

#[test]
fn test_qmc_samples_f64_uniform_leaf() {
    let u = Uncertain::uniform(2.0, 4.0);
    let sampler = QmcSampler::new(&u, None).unwrap();
    let v = u.sample_with_index_qmc(0, &sampler).unwrap();
    assert!((2.0..4.0).contains(&v), "uniform draw {v} out of [2,4)");
}

#[test]
fn test_qmc_samples_bool_bernoulli_leaf() {
    let u = UncertainBool::<f64>::bernoulli(1.0); // certainly true
    let sampler = QmcSampler::for_bool(&u, None).unwrap();
    assert!(u.sample_with_index_qmc(0, &sampler).unwrap());
}

#[test]
fn test_qmc_samples_f64_negation_and_map_and_function_bool() {
    let base = Uncertain::normal(5.0, 0.0); // a degenerate normal: always its mean
    let neg = -base.clone();
    let neg_sampler = QmcSampler::new(&neg, None).unwrap();
    let nv: f64 = neg.sample_with_index_qmc(0, &neg_sampler).unwrap();
    assert!((nv + 5.0).abs() < 1e-9, "negation gave {nv}");

    let mapped = base.clone().map(|x: f64| x * 2.0);
    let mapped_sampler = QmcSampler::new(&mapped, None).unwrap();
    let mv: f64 = mapped.sample_with_index_qmc(0, &mapped_sampler).unwrap();
    assert!((mv - 10.0).abs() < 1e-9, "map gave {mv}");

    let to_bool = base.map_to_bool(|x: f64| x > 0.0);
    let tb_sampler = QmcSampler::for_bool(&to_bool, None).unwrap();
    assert!(to_bool.sample_with_index_qmc(0, &tb_sampler).unwrap());
}

#[test]
fn test_qmc_samples_comparison_and_logical_ops() {
    let n = Uncertain::normal(1.0, 0.0); // always 1.0
    let gt = n.greater_than(0.0);
    let s = QmcSampler::for_bool(&gt, None).unwrap();
    assert!(gt.sample_with_index_qmc(0, &s).unwrap());

    let a = UncertainBool::<f64>::bernoulli(1.0);
    let b = UncertainBool::<f64>::bernoulli(0.0);
    let and = a.clone() & b.clone();
    let or = a.clone() | b.clone();
    let xor = a.clone() ^ b.clone();
    let not = !a;
    for (u, want) in [(and, false), (or, true), (xor, true), (not, false)] {
        let s = QmcSampler::for_bool(&u, None).unwrap();
        assert_eq!(u.sample_with_index_qmc(0, &s).unwrap(), want);
    }
}

/// The condition selects the branch, and shares its leaf with both.
#[test]
fn test_qmc_samples_conditional_both_branches() {
    let x = Uncertain::<f64>::normal(0.0, 1.0);
    let magnitude = Uncertain::conditional(x.greater_than(0.0), x.clone(), -x.clone());
    let sampler = QmcSampler::new(&magnitude, None).unwrap();
    assert_eq!(sampler.dimension(), 1);

    let alone = QmcSampler::new(&x, None).unwrap();
    let mut signs = [0, 0];
    for i in 0..64 {
        let drawn = x.sample_with_index_qmc(i, &alone).unwrap();
        signs[usize::from(drawn > 0.0)] += 1;
        assert_eq!(
            magnitude.sample_with_index_qmc(i, &sampler).unwrap(),
            drawn.abs()
        );
    }
    assert!(signs[0] > 0 && signs[1] > 0, "both branches: {signs:?}");
}

/// The two samplers evaluate one graph alike. A graph that draws nothing has one answer, and an
/// operand of the wrong kind has one error.
#[test]
fn test_both_samplers_evaluate_operators_alike() {
    let real = |v: f64| ConstTree::new(Node::Value(Sample::Real(v)));
    let truth = |v: bool| ConstTree::new(Node::<f64>::Value(Sample::Bool(v)));
    let logic = |op, operands| ConstTree::new(Node::LogicalOp { op, operands });
    let select = |condition, if_true, if_false| {
        ConstTree::new(Node::ConditionalOp {
            condition,
            if_true,
            if_false,
        })
    };
    let nothing_drawn = QmcSampler::new(&Uncertain::<f64>::point(0.0), None).expect("no leaf");
    let both = |graph: &ConstTree<Node<f64>>| {
        [
            Sampler::<f64>::sample(&SequentialSampler, graph, 0),
            Sampler::<f64>::sample(&nothing_drawn, graph, 0),
        ]
    };

    use LogicalOperator::{And, NOR, Not, Or, XOR};
    let mut answers = vec![
        (logic(Not, vec![truth(true)]), Sample::Bool(false)),
        (logic(Not, vec![truth(false)]), Sample::Bool(true)),
        (select(truth(true), real(1.0), real(2.0)), Sample::Real(1.0)),
        (
            select(truth(false), real(1.0), real(2.0)),
            Sample::Real(2.0),
        ),
        (
            select(truth(false), truth(true), truth(false)),
            Sample::Bool(false),
        ),
    ];
    for (a, b) in [(false, false), (false, true), (true, false), (true, true)] {
        for op in [And, Or, NOR, XOR] {
            let expected = match op {
                And => a && b,
                Or => a || b,
                NOR => !a && !b,
                _ => a != b,
            };
            answers.push((logic(op, vec![truth(a), truth(b)]), Sample::Bool(expected)));
        }
    }
    for (graph, expected) in answers {
        for answer in both(&graph) {
            assert_eq!(answer.expect("a certain graph"), expected, "{graph:?}");
        }
    }

    let refused = [
        logic(Not, vec![]),
        logic(Not, vec![truth(true), truth(true)]),
        logic(And, vec![truth(true)]),
        logic(XOR, vec![truth(true), truth(true), truth(true)]),
        logic(Or, vec![truth(true), real(1.0)]),
        select(real(1.0), real(1.0), real(2.0)),
        ConstTree::new(Node::NegationOp {
            operand: truth(true),
        }),
    ];
    for graph in refused {
        for answer in both(&graph) {
            assert!(
                matches!(answer, Err(UncertainError::UnsupportedTypeError(_))),
                "{graph:?} gave {answer:?}"
            );
        }
    }
}

#[test]
fn test_qmc_samples_f106_distributions_arithmetic_and_negation() {
    let normal = Uncertain::<Float106>::normal(f106(3.0), f106(0.0)); // always 3.0
    let uniform = Uncertain::<Float106>::uniform(f106(0.0), f106(2.0));

    let sum = normal.clone() + uniform.clone();
    let s = QmcSampler::new(&sum, None).unwrap();
    let v = sum.sample_with_index_qmc(0, &s).unwrap();
    assert!(v.to_f64().is_finite() && v.to_f64() >= 3.0 && v.to_f64() < 5.0);

    let neg = -normal;
    let s2 = QmcSampler::new(&neg, None).unwrap();
    let nv = neg.sample_with_index_qmc(0, &s2).unwrap();
    assert!(
        (nv.to_f64() + 3.0).abs() < 1e-9,
        "f106 negation gave {}",
        nv.to_f64()
    );

    let s3 = QmcSampler::new(&uniform, None).unwrap();
    let uv = uniform.sample_with_index_qmc(0, &s3).unwrap();
    assert!((0.0..2.0).contains(&uv.to_f64()));
}

#[test]
fn test_qmc_memoizes_a_shared_leaf() {
    // `n` feeds both operands of the sum, so the second visit to its node id hits the per-sample
    // memoization cache (one draw per shared leaf, matching SequentialSampler semantics).
    let n = Uncertain::normal(2.0, 0.0); // degenerate: always 2.0
    let u = n.clone() + n;
    let sampler = QmcSampler::new(&u, None).unwrap();
    let v: f64 = u.sample_with_index_qmc(0, &sampler).unwrap();
    assert!(
        (v - 4.0).abs() < 1e-9,
        "shared leaf summed to {v}, expected 4.0"
    );
}

#[test]
fn test_qmc_samples_point_leaf_inside_a_tree() {
    // A `point` leaf combined with a stochastic leaf exercises the Point distribution arm.
    let u = Uncertain::<f64>::point(10.0) + Uncertain::normal(0.0, 0.0);
    let sampler = QmcSampler::new(&u, None).unwrap();
    let v = u.sample_with_index_qmc(0, &sampler).unwrap();
    assert!((v - 10.0).abs() < 1e-9);
}

#[test]
fn test_qmc_coordinate_errors_on_a_foreign_leaf() {
    // A sampler built for tree A has no dimension for tree B's distinct stochastic leaf, so
    // sampling B with A's sampler hits the `coordinate` "no assigned dimension" guard.
    let a = Uncertain::normal(0.0, 1.0);
    let b = Uncertain::normal(0.0, 1.0); // a different node id, not in A's dims
    let sampler_a = QmcSampler::new(&a, None).unwrap();
    let err = b.sample_with_index_qmc(0, &sampler_a).unwrap_err();
    assert!(matches!(err, UncertainError::SamplingError(_)));
}

/// Bounds among the smallest magnitudes, where a relative step below `high` underflows. The quantile
/// of a coordinate above the last half step rounds onto `high`, and the draw is then the value next
/// below it, so `k` equal steps of the type are drawn with the masses of their rounding intervals:
/// `1/(2k)` for `low`, `1/k` in between, and `3/(2k)` for the last.
#[test]
fn test_qmc_uniform_over_the_smallest_subnormals() {
    let u = f64::from_bits(1);
    for (low, high, steps) in [(0.0, 4.0 * u, 4usize), (-4.0 * u, 0.0, 4), (-u, u, 2)] {
        let uniform = Uncertain::<f64>::uniform(low, high);
        let sampler = QmcSampler::new(&uniform, None).unwrap();
        let mut counts = vec![0usize; steps];
        for index in 0..1024 {
            let x = uniform.sample_with_index_qmc(index, &sampler).unwrap();
            assert!(x >= low && x < high, "[{low:e}, {high:e}): {x:e}");
            counts[((x - low) / u) as usize] += 1;
        }
        // Ties of the rounding are single points of the sequence.
        let eighth = 1024 / (2 * steps);
        for (step, &count) in counts.iter().enumerate() {
            let want = match step {
                0 => eighth,
                s if s + 1 == steps => 3 * eighth,
                _ => 2 * eighth,
            };
            assert!(count.abs_diff(want) <= 2, "[{low:e}, {high:e}): {counts:?}");
        }
    }
}
