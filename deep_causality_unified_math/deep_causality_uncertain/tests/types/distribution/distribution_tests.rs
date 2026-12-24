/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_num::{Float, Float106};
use deep_causality_rand::{Xoshiro256, rng};
use deep_causality_stats::utils_tests::sampling::{ks_bound, ks_distance};
use deep_causality_uncertain::{
    BernoulliParams, DistributionEnum, LeafOrdinals, NormalDistributionParams, Sample, Uncertain,
    UncertainBool, UncertainError, UniformDistributionParams,
};

#[test]
fn test_distribution_enum_debug() {
    let normal: DistributionEnum<f64> =
        DistributionEnum::Normal(NormalDistributionParams::new(0.0, 1.0));
    let uniform: DistributionEnum<f64> =
        DistributionEnum::Uniform(UniformDistributionParams::new(0.0, 1.0));
    let bernoulli: DistributionEnum<f64> = DistributionEnum::Bernoulli(BernoulliParams::new(0.5));

    assert_eq!(format!("{:?}", DistributionEnum::Point(1.0)), "Point(1.0)");
    assert_eq!(
        format!("{:?}", normal),
        "Normal(NormalDistributionParams { mean: 0.0, std_dev: 1.0 })"
    );
    assert_eq!(
        format!("{:?}", uniform),
        "Uniform(UniformDistributionParams { low: 0.0, high: 1.0 })"
    );
    assert_eq!(
        format!("{:?}", bernoulli),
        "Bernoulli(BernoulliParams { p: 0.5 })"
    );
}

#[test]
fn test_distribution_enum_f64_sample_point() {
    let dist = DistributionEnum::Point(42.0);
    let mut rng = rng();
    let sample = dist.sample(&mut rng).unwrap();
    assert_eq!(sample, Sample::Real(42.0));
}

/// `n` draws from one generator, sorted.
fn sorted_draws(dist: DistributionEnum<f64>, n: usize) -> Vec<f64> {
    let mut rng = Xoshiro256::from_seed(0x5EED_2026);
    let mut drawn: Vec<f64> = (0..n)
        .map(|_| real(dist.sample(&mut rng).unwrap()))
        .collect();
    drawn.sort_by(f64::total_cmp);
    drawn
}

#[test]
fn test_distribution_enum_f64_sample_normal() {
    const N: usize = 10_000;
    let drawn = sorted_draws(
        DistributionEnum::Normal(NormalDistributionParams::new(10.0, 2.0)),
        N,
    );
    let cdf = |x: f64| {
        let z = (Float106::from(x) - Float106::from(10.0)) / Float106::from(8.0).sqrt();
        (Float106::from(0.5) * (-z).erfc()).to_f64()
    };
    let distance = ks_distance(&drawn, cdf, cdf);
    assert!(distance <= ks_bound(N), "distance {distance}");
}

#[test]
fn test_distribution_enum_f64_sample_uniform() {
    const N: usize = 10_000;
    let drawn = sorted_draws(
        DistributionEnum::Uniform(UniformDistributionParams::new(-1.0, 3.0)),
        N,
    );
    assert!(drawn[0] >= -1.0 && drawn[N - 1] < 3.0);

    let cdf = |x: f64| (x + 1.0) / 4.0;
    let distance = ks_distance(&drawn, cdf, cdf);
    assert!(distance <= ks_bound(N), "distance {distance}");
}

/// A Bernoulli draws a truth value out of a distribution enum carrying a real scalar.
///
/// `bool` is not a scalar: a Bernoulli is parameterised by a probability, and what it produces is a
/// `Sample::Bool` from a graph of any scalar.
#[test]
fn test_distribution_enum_bernoulli_draws_a_boolean_at_a_real_scalar() {
    const N: usize = 10_000;
    let mut rng = Xoshiro256::from_seed(0x5EED_2026);
    let dist: DistributionEnum<f64> = DistributionEnum::Bernoulli(BernoulliParams::new(0.8));
    let hits = (0..N)
        .filter(|_| dist.sample(&mut rng).unwrap() == Sample::Bool(true))
        .count();
    // Five standard errors of sqrt(0.16 / n).
    assert!(
        (hits as f64 / N as f64 - 0.8).abs() <= 0.02,
        "{hits} of {N}"
    );

    // The endpoints are exact, which is what holding `p` as fixed point buys.
    let never: DistributionEnum<f64> = DistributionEnum::Bernoulli(BernoulliParams::new(0.0));
    let always: DistributionEnum<f64> = DistributionEnum::Bernoulli(BernoulliParams::new(1.0));
    for _ in 0..64 {
        assert_eq!(never.sample(&mut rng).unwrap(), Sample::Bool(false));
        assert_eq!(always.sample(&mut rng).unwrap(), Sample::Bool(true));
    }
}

/// Only `Point` draws nothing, and both pre-passes ask this one question.
#[test]
fn test_only_point_draws_nothing() {
    // `draws()` is crate-internal; what it decides is observable as the leaf-ordinal count.
    assert!(LeafOrdinals::new(&Uncertain::<f64>::point(1.0)).is_empty());
    assert_eq!(
        LeafOrdinals::new(&Uncertain::<f64>::normal(0.0, 1.0)).len(),
        1
    );
    assert_eq!(
        LeafOrdinals::new(&Uncertain::<f64>::uniform(0.0, 1.0)).len(),
        1
    );
    assert_eq!(
        LeafOrdinals::for_bool(&UncertainBool::<f64>::bernoulli(0.5)).len(),
        1
    );
}

#[test]
fn test_distribution_enum_display() {
    let point_f64 = DistributionEnum::Point(1.23);
    let normal: DistributionEnum<f64> =
        DistributionEnum::Normal(NormalDistributionParams::new(4.56, 0.1));
    let uniform: DistributionEnum<f64> =
        DistributionEnum::Uniform(UniformDistributionParams::new(7.89, 9.01));
    let bernoulli: DistributionEnum<f64> = DistributionEnum::Bernoulli(BernoulliParams::new(0.7));

    assert_eq!(format!("{}", point_f64), "Distribution: Point { D: 1.23 }");
    assert_eq!(
        format!("{}", normal),
        "Distribution: Normal { D: NormalDistributionParams { mean:  4.5600 , std_dev:  0.1000  } }"
    );
    assert_eq!(
        format!("{}", uniform),
        "Distribution: Uniform { D: UniformDistributionParams { low: 7.8900 , high: 9.0100 } }"
    );
    assert_eq!(
        format!("{}", bernoulli),
        "Distribution: Bernoulli { D: BernoulliParams { p: 0.70 } }"
    );
}

/// A construction refusal still reports, and says which parameter it refused.
#[test]
fn test_construction_refusals_are_carried_through() {
    let mut rng = rng();

    // `Normal::new` requires a *finite* standard deviation, not a positive one: a negative sigma
    // is the same symmetric distribution reflected, so it is accepted and draws normally.
    let non_finite_sd: DistributionEnum<f64> =
        DistributionEnum::Normal(NormalDistributionParams::new(0.0, f64::INFINITY));
    assert!(matches!(
        non_finite_sd.sample(&mut rng),
        Err(UncertainError::NormalDistributionError(_))
    ));

    let negative_sd: DistributionEnum<f64> =
        DistributionEnum::Normal(NormalDistributionParams::new(0.0, -1.0));
    assert!(matches!(
        negative_sd.sample(&mut rng).unwrap(),
        Sample::Real(_)
    ));

    let empty_range: DistributionEnum<f64> =
        DistributionEnum::Uniform(UniformDistributionParams::new(1.0, 1.0));
    assert!(matches!(
        empty_range.sample(&mut rng),
        Err(UncertainError::UniformDistributionError(_))
    ));

    let bad_p: DistributionEnum<f64> = DistributionEnum::Bernoulli(BernoulliParams::new(2.0));
    assert!(matches!(
        bad_p.sample(&mut rng),
        Err(UncertainError::BernoulliDistributionError(_))
    ));
}

/// The real half of a sample, for an assertion that wants a number.
fn real(sample: Sample<f64>) -> f64 {
    match sample {
        Sample::Real(v) => v,
        Sample::Bool(b) => panic!("expected a real sample, found Bool({b})"),
    }
}
