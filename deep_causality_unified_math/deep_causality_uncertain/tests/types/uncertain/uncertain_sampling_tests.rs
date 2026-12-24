/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_num::{Float, Float106};
use deep_causality_stats::utils_tests::sampling::{ks_bound, ks_distance};
use deep_causality_uncertain::{LeafOrdinals, SampleSession, Uncertain, UncertainBool};

/// Every test below draws under this seed.
const SEED: u64 = 0x5EED_2026;

//
// Tests for Uncertain<f64>
//

#[test]
fn test_f64_sample_at_point() {
    let session = SampleSession::seeded(SEED);
    let u = Uncertain::<f64>::point(42.0);
    assert_eq!(u.sample_at(&session, 0).unwrap(), 42.0);
}

#[test]
fn test_from_sample() {
    // Mean 3 and sum of squared deviations 10, over n - 1 = 4.
    let u = Uncertain::<f64>::from_samples(&[1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(u, Uncertain::normal(3.0, 2.5_f64.sqrt()));
}

#[test]
fn test_from_sample_empty() {
    let session = SampleSession::seeded(SEED);
    // An empty sample is a point at zero, where `deep_causality_stats::mean` refuses.
    let u = Uncertain::<f64>::from_samples(&[]);
    assert_eq!(u.sample_at(&session, 0).unwrap(), 0.0);
    assert_eq!(
        u.sample_at(&session, 7).unwrap(),
        0.0,
        "a point does not vary"
    );
}

#[test]
fn test_from_sample_single_observation_has_zero_spread() {
    let session = SampleSession::seeded(SEED);
    // One observation has no dispersion to estimate: `std_dev` says so with `InsufficientSamples`
    // and this crate answers zero, because a summary must summarise whatever it is handed.
    //
    // Pinned by *variation*, not by `is_ok()`: a normal with zero standard deviation returns its
    // mean at every index, so a non-zero sentinel would show up as two different draws.
    let u = Uncertain::from_samples(&[7.0]);
    assert_eq!(
        u.sample_at(&session, 0).unwrap(),
        7.0,
        "the single observation is the mean"
    );
    assert_eq!(
        u.sample_at(&session, 11).unwrap(),
        7.0,
        "zero spread means every draw is the mean"
    );
}

#[test]
fn test_f64_draw_is_stable_at_an_index() {
    let session = SampleSession::seeded(SEED);
    let u = Uncertain::uniform(0.0, 100.0);

    let first = u.sample_at(&session, 123).unwrap();
    let second = u.sample_at(&session, 123).unwrap();

    assert_eq!(first, second, "one address, one value");
    assert!((0.0..100.0).contains(&first), "and it lies in the support");
}

#[test]
fn test_f64_draw_differs_by_index() {
    // The other half of the same property: stability at an index would be worthless if every
    // index gave the same value.
    let session = SampleSession::seeded(SEED);
    let u = Uncertain::uniform(0.0, 100.0);

    assert_ne!(
        u.sample_at(&session, 123).unwrap(),
        u.sample_at(&session, 124).unwrap()
    );
}

#[test]
fn test_f64_sample_from_entropy() {
    let u = Uncertain::<f64>::point(7.0);
    // The seedless path: the index is not the caller's to choose, but a point distribution is the
    // same at every one.
    assert_eq!(u.sample_from_entropy().unwrap(), 7.0);
}

#[test]
fn test_f64_take_samples() {
    let mut session = SampleSession::seeded(SEED);
    let u = Uncertain::<f64>::point(88.0);
    let samples = u.take_samples(&mut session, 10).unwrap();
    assert_eq!(samples.len(), 10);
    assert!(samples.iter().all(|&s| s == 88.0));
    assert_eq!(
        session.position(),
        10,
        "the session advanced by one per draw"
    );
}

#[test]
fn test_f64_take_zero_samples() {
    let mut session = SampleSession::seeded(SEED);
    let u = Uncertain::<f64>::point(88.0);
    assert!(u.take_samples(&mut session, 0).unwrap().is_empty());
    assert_eq!(session.position(), 0, "no draw, no advance");
}

#[test]
fn test_estimate_probability_exceeds_normal() {
    const N: usize = 10_000;
    let session = SampleSession::seeded(SEED);
    let u = Uncertain::<f64>::normal(3.0, 2.0);

    // P(X > 3 + 2z) = 1 - phi(z), from the standard normal table.
    for (threshold, expected) in [
        (3.0, 0.5),
        (5.0, 0.158_655),
        (7.0, 0.022_750),
        (1.0, 0.841_345),
    ] {
        let p = u
            .estimate_probability_exceeds(&session, threshold, N)
            .unwrap();
        let standard_error = (expected * (1.0 - expected) / N as f64).sqrt();
        assert!(
            (p - expected).abs() <= 5.0 * standard_error,
            "P(X > {threshold}) = {p}, expected {expected}"
        );
    }
}

/// The draws of a leaf have the leaf's distribution, not only its first moments.
#[test]
fn test_draws_have_the_shape_of_their_distribution() {
    const N: usize = 20_000;
    let sorted = |u: Uncertain<f64>| {
        let mut drawn = u
            .take_samples(&mut SampleSession::seeded(SEED), N)
            .expect("draws");
        drawn.sort_by(f64::total_cmp);
        drawn
    };
    let phi = |x: f64| {
        (Float106::from(0.5) * (-Float106::from(x) / Float106::from(2.0).sqrt()).erfc()).to_f64()
    };

    let cdf = |x: f64| phi((x + 4.0) / 0.5);
    let distance = ks_distance(&sorted(Uncertain::normal(-4.0, 0.5)), cdf, cdf);
    assert!(distance <= ks_bound(N), "normal: {distance}");

    let cdf = |x: f64| (x - 2.0) / 6.0;
    let distance = ks_distance(&sorted(Uncertain::uniform(2.0, 8.0)), cdf, cdf);
    assert!(distance <= ks_bound(N), "uniform: {distance}");
}

/// A session belongs to its holder: four threads drawing from one graph and one session, each in
/// its own order, read the values one thread reads.
#[test]
fn test_draws_do_not_depend_on_the_thread_or_the_order() {
    let session = SampleSession::seeded(SEED);
    let graph = Uncertain::<f64>::normal(0.0, 1.0) * Uncertain::uniform(1.0, 2.0);
    let expected: Vec<f64> = (0..256)
        .map(|i| graph.sample_at(&session, i).expect("draw"))
        .collect();

    std::thread::scope(|scope| {
        for stride in [1_u64, 3, 85, 255] {
            let (graph, session, expected) = (&graph, &session, &expected);
            scope.spawn(move || {
                for step in 0..256_u64 {
                    // An odd stride visits every index modulo 256.
                    let index = step * stride % 256;
                    let drawn = graph.sample_at(session, index).expect("draw");
                    assert_eq!(drawn, expected[index as usize], "index {index}");
                }
            });
        }
    });
}

/// Var(x + x) = 4 var(x) for one leaf used twice, and var(x + y) = 2 var(x) for two leaves.
#[test]
fn test_a_repeated_leaf_is_one_variable_and_two_leaves_are_two() {
    const N: usize = 20_000;
    let session = SampleSession::seeded(SEED);
    let x = Uncertain::<f64>::normal(1.0, 3.0);
    let y = Uncertain::<f64>::normal(1.0, 3.0);

    // The standard error of a normal's standard deviation is sd / sqrt(2n).
    for (graph, sd) in [
        (x.clone() + x.clone(), 6.0),
        (x.clone() + y.clone(), 18.0_f64.sqrt()),
        (x.clone() - y, 18.0_f64.sqrt()),
        (x.clone() - x, 0.0),
    ] {
        let measured = graph.standard_deviation(&session, N).expect("sd");
        assert!(
            (measured - sd).abs() <= 5.0 * sd / (2.0 * N as f64).sqrt(),
            "standard deviation {measured}, expected {sd}"
        );
    }
}

/// A chain of two hundred operations evaluates to the closed form at every index.
#[test]
fn test_a_long_chain_evaluates() {
    let session = SampleSession::seeded(SEED);
    let x = Uncertain::<f64>::uniform(0.0, 1.0);
    let chain = (0..200).fold(x.clone(), |sum, _| sum + Uncertain::point(1.0));

    assert_eq!(LeafOrdinals::new(&chain).len(), 1);
    for index in 0..4 {
        let expected = x.sample_at(&session, index).expect("draw") + 200.0;
        let drawn = chain.sample_at(&session, index).expect("draw");
        // 201 roundings at a magnitude below 256, each at most half of 2^-45.
        assert!((drawn - expected).abs() <= 201.0 * 2.0_f64.powi(-46));
    }
}

/// The session advances by one index per draw, and the draws continue where the last call stopped.
#[test]
fn test_take_samples_continues_the_session() {
    let u = Uncertain::<f64>::normal(0.0, 1.0);
    let fixed = SampleSession::seeded(SEED);
    let mut walking = SampleSession::seeded(SEED);

    let mut drawn = u.take_samples(&mut walking, 5).expect("draws");
    drawn.push(u.sample_next(&mut walking).expect("draw"));
    drawn.extend(u.take_samples(&mut walking, 4).expect("draws"));

    let by_index: Vec<f64> = (0..10)
        .map(|i| u.sample_at(&fixed, i).expect("draw"))
        .collect();
    assert_eq!(drawn, by_index);
    assert_eq!(walking.position(), 10);
}

//
// Tests for UncertainBool<f64>
//

#[test]
fn test_bool_sample_at_point() {
    let session = SampleSession::seeded(SEED);
    assert!(
        UncertainBool::<f64>::point(true)
            .sample_at(&session, 0)
            .unwrap()
    );
    assert!(
        !UncertainBool::<f64>::point(false)
            .sample_at(&session, 1)
            .unwrap()
    );
}

#[test]
fn test_bool_draw_is_stable_at_an_index() {
    let session = SampleSession::seeded(SEED);
    let u = UncertainBool::<f64>::bernoulli(0.5);

    let first = u.sample_at(&session, 456).unwrap();
    let second = u.sample_at(&session, 456).unwrap();

    assert_eq!(first, second, "one address, one value");
}

#[test]
fn test_bool_varies_across_indices() {
    // A fair coin that returned one face at every index would satisfy stability and be useless.
    let session = SampleSession::seeded(SEED);
    let u = UncertainBool::<f64>::bernoulli(0.5);
    let drawn: Vec<bool> = (0..64).map(|i| u.sample_at(&session, i).unwrap()).collect();

    assert!(drawn.iter().any(|&b| b) && drawn.iter().any(|&b| !b));
}

#[test]
fn test_bool_sample_from_entropy() {
    assert!(
        UncertainBool::<f64>::point(true)
            .sample_from_entropy()
            .unwrap()
    );
}

#[test]
fn test_bool_take_samples() {
    let u = UncertainBool::<f64>::bernoulli(0.5);
    let fixed = SampleSession::seeded(SEED);
    let mut walking = SampleSession::seeded(SEED);

    let mut drawn = u.take_samples(&mut walking, 20).unwrap();
    drawn.push(u.sample_next(&mut walking).unwrap());

    let by_index: Vec<bool> = (0..21).map(|i| u.sample_at(&fixed, i).unwrap()).collect();
    assert_eq!(drawn, by_index);
    assert_eq!(walking.position(), 21);
}

#[test]
fn test_bool_draws_differ_by_seed() {
    let u = UncertainBool::<f64>::bernoulli(0.5);
    let drawn = |seed| {
        u.take_samples(&mut SampleSession::seeded(seed), 64)
            .unwrap()
    };
    assert_eq!(drawn(1), drawn(1));
    assert_ne!(drawn(1), drawn(2));
}

#[test]
fn test_bool_take_zero_samples() {
    let mut session = SampleSession::seeded(SEED);
    let u = UncertainBool::<f64>::point(true);
    assert!(u.take_samples(&mut session, 0).unwrap().is_empty());
}
