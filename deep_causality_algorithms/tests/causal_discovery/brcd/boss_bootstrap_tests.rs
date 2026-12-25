/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::brcd_dirichlet::dirichlet_logdensity;
use deep_causality_algorithms::brcd::brcd_gaussian::{
    GaussianFamilyConfig, gaussian_family_logdensity,
};
use deep_causality_algorithms::brcd::brcd_mec::representative_dag;
use deep_causality_algorithms::brcd::{
    BootstrapConfig, BossConfig, BrcdConfig, BrcdErrorEnum, boss_learn, brcd_run,
    brcd_run_bootstrap,
};
use deep_causality_algorithms::dag_sampling::sample_dag;
use deep_causality_rand::{Distribution, Rng, Xoshiro256};
use deep_causality_stats::Normal;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::MixedGraph;

/// Linear-Gaussian chain X → Y → Z; `y_intercept` perturbs p(Y | X).
fn chain_data(n: usize, y_intercept: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut data = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = dist.sample(&mut rng);
        let y = y_intercept + 1.5 * x + dist.sample(&mut rng);
        let z = 2.0 * y + dist.sample(&mut rng);
        data.extend([x, y, z]);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

/// Discrete chain X → Y → Z with integer states in {0,1,2}; `shift` perturbs Y.
fn discrete_chain(n: usize, shift: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let bucket = |v: f64| {
        if v < -0.5 {
            0.0
        } else if v < 0.5 {
            1.0
        } else {
            2.0
        }
    };
    let mut data = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = bucket(dist.sample(&mut rng));
        let y = bucket(0.8 * x - 0.8 + shift + dist.sample(&mut rng));
        let z = bucket(0.8 * y - 0.8 + dist.sample(&mut rng));
        data.extend([x, y, z]);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

#[test]
fn returns_a_normalized_marginal_ranking() {
    let normal = chain_data(200, 0.0, 1);
    let anomalous = chain_data(200, 4.0, 2);
    let config = BrcdConfig::continuous(7);
    let boot = BootstrapConfig::new(10, 5);

    let result = brcd_run_bootstrap(&normal, &anomalous, &config, &boot).unwrap();

    // Every candidate appears once, and the marginal posterior is a normalized
    // distribution in descending order.
    assert_eq!(result.ranks().len(), 3);
    let mut seen: Vec<usize> = result.ranks().iter().map(|c| c[0]).collect();
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2]);

    let post = result.posterior();
    assert!(post.iter().all(|p| p.is_finite() && *p >= 0.0));
    let sum: f64 = post.iter().sum();
    assert!(
        (sum - 1.0).abs() < 1e-9,
        "marginal posterior must sum to 1: {sum}"
    );
    assert!(post.windows(2).all(|w| w[0] >= w[1]), "descending order");

    // The perturbed mechanism p(Y | X) makes Y the root cause.
    assert_eq!(result.top(), Some(&[1][..]), "ranks: {:?}", result.ranks());
}

#[test]
fn a_single_cpdag_gives_its_normalized_posterior() {
    // B = 1, k = 1: one CPDAG with weight 1. On this data it is the chain X — Y — Z, so the marginal
    // is the posterior of `brcd_run` on that graph, divided by its sum.
    let normal = chain_data(150, 0.0, 11);
    let anomalous = chain_data(150, 0.4, 12);
    let config = BrcdConfig::continuous(3);
    let result =
        brcd_run_bootstrap(&normal, &anomalous, &config, &BootstrapConfig::new(1, 1)).unwrap();

    let mut chain =
        MixedGraph::new(3, CausalTensor::new(vec![(); 3], vec![3]).unwrap(), 0).unwrap();
    chain.add_undirected(0, 1).unwrap();
    chain.add_undirected(1, 2).unwrap();
    let single = brcd_run(&normal, &anomalous, Some(&chain), &config).unwrap();
    let sum: f64 = single.posterior().iter().sum();

    assert_eq!(result.ranks(), single.ranks());
    for (p, q) in result.posterior().iter().zip(single.posterior()) {
        assert!((p - q / sum).abs() < 1e-12, "{p} vs {}", q / sum);
    }
}

#[test]
fn is_deterministic_for_a_fixed_seed() {
    let normal = chain_data(120, 0.0, 21);
    let anomalous = chain_data(120, 4.0, 22);
    let config = BrcdConfig::continuous(9);
    let boot = BootstrapConfig::new(8, 4);

    let a = brcd_run_bootstrap(&normal, &anomalous, &config, &boot).unwrap();
    let b = brcd_run_bootstrap(&normal, &anomalous, &config, &boot).unwrap();
    assert_eq!(a, b);
}

#[test]
fn marginalizes_the_discrete_family() {
    // Exercises the Dirichlet joint-likelihood branch of the CPDAG weight.
    let normal = discrete_chain(200, 0.0, 31);
    let anomalous = discrete_chain(200, 1.5, 32);
    let config = BrcdConfig::discrete(7);
    let boot = BootstrapConfig::new(6, 3);

    let result = brcd_run_bootstrap(&normal, &anomalous, &config, &boot).unwrap();
    assert_eq!(result.ranks().len(), 3);
    let sum: f64 = result.posterior().iter().sum();
    assert!((sum - 1.0).abs() < 1e-9);
    assert!(result.posterior().iter().all(|p| p.is_finite()));
}

/// Linear-Gaussian v-structure X → Z ← Y (Z = X + Y + ε): the collider compels
/// both arcs, so the learned CPDAG carries directed arcs. `shift` perturbs Z.
fn vstructure_data(n: usize, shift: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut data = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = dist.sample(&mut rng);
        let y = dist.sample(&mut rng);
        let z = shift + x + y + 0.2 * dist.sample(&mut rng);
        data.extend([x, y, z]);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

#[test]
fn marginalizes_over_a_cpdag_with_directed_arcs() {
    // The v-structure forces compelled arcs into the learned CPDAG, exercising the
    // arc-collection branch of the structural key (deduplicating CPDAGs by their
    // directed arcs as well as their undirected edges).
    let normal = vstructure_data(200, 0.0, 61);
    let anomalous = vstructure_data(200, 5.0, 62);
    let config = BrcdConfig::continuous(13);
    let boot = BootstrapConfig::new(8, 4);

    let result = brcd_run_bootstrap(&normal, &anomalous, &config, &boot).unwrap();
    assert_eq!(result.ranks().len(), 3);
    let sum: f64 = result.posterior().iter().sum();
    assert!((sum - 1.0).abs() < 1e-9, "marginal must normalize: {sum}");
    assert!(result.posterior().iter().all(|p| p.is_finite()));
}

#[test]
fn negative_discrete_state_is_out_of_range() {
    // With the discrete family, a negative value cannot be a categorical state, so
    // `build_discrete` (reached through the bootstrap's per-CPDAG joint likelihood)
    // rejects it as StateOutOfRange.
    let mut data = vec![0.0_f64; 4 * 3];
    data[5] = -1.0; // a negative entry in row 1, column 2
    let normal = CausalTensor::new(data.clone(), vec![4, 3]).unwrap();
    let anomalous = CausalTensor::new(data, vec![4, 3]).unwrap();
    let err = brcd_run_bootstrap(
        &normal,
        &anomalous,
        &BrcdConfig::discrete(71),
        &BootstrapConfig::new(2, 1),
    )
    .unwrap_err();
    assert_eq!(*err.kind(), BrcdErrorEnum::StateOutOfRange);
}

/// A genuine collider X(0) → Z(2) ← Y(1) with large noise (std 3) so BOSS
/// cleanly orients the unshielded collider into directed arcs. `shift` perturbs Z.
fn collider_data(n: usize, shift: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut data = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = dist.sample(&mut rng);
        let y = dist.sample(&mut rng);
        let z = shift + x + y + 3.0 * dist.sample(&mut rng);
        data.extend([x, y, z]);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

#[test]
fn marginalizes_over_a_cpdag_whose_structural_key_has_directed_arcs() {
    // Large-noise collider data makes BOSS learn a CPDAG with compelled directed
    // arcs (0→2, 1→2). Deduplicating those CPDAGs by their structural key walks
    // each vertex's parent set, exercising the arc-collection loop body of
    // `cpdag_key` (which the small-noise v-structure case does not reliably hit).
    let normal = collider_data(600, 0.0, 301);
    let anomalous = collider_data(600, 6.0, 302);
    let config = BrcdConfig::continuous(7);
    let boot = BootstrapConfig::new(8, 4);

    let result = brcd_run_bootstrap(&normal, &anomalous, &config, &boot).unwrap();
    assert_eq!(result.ranks().len(), 3);
    let sum: f64 = result.posterior().iter().sum();
    assert!((sum - 1.0).abs() < 1e-9, "marginal must normalize: {sum}");
    assert!(result.posterior().iter().all(|p| p.is_finite()));
}

#[test]
fn discrete_joint_likelihood_rejects_non_positive_concentration() {
    // The discrete bootstrap weight computes each CPDAG's joint log-likelihood via
    // the Dirichlet density. A non-positive `alpha_star` makes the concentration
    // α₀ = α*/K ≤ 0, so `dirichlet_logdensity` returns NonPositiveConcentration;
    // the `?` propagates it out of `joint_log_likelihood`.
    let normal = discrete_chain(120, 0.0, 311);
    let anomalous = discrete_chain(120, 1.5, 312);
    let mut config = BrcdConfig::discrete(7);
    config.alpha_star = 0.0; // non-positive concentration
    let err =
        brcd_run_bootstrap(&normal, &anomalous, &config, &BootstrapConfig::new(4, 2)).unwrap_err();
    assert_eq!(*err.kind(), BrcdErrorEnum::NonPositiveConcentration);
}

#[test]
fn config_is_copy_and_constructible() {
    let c = BootstrapConfig::new(10, 5);
    let d = c; // Copy
    assert_eq!(c, d);
    assert_eq!(d.samples, 10);
    assert_eq!(d.top_k, 5);
}

#[test]
fn zero_samples_is_rejected() {
    let normal = chain_data(20, 0.0, 41);
    let anomalous = chain_data(20, 4.0, 42);
    let err = brcd_run_bootstrap(
        &normal,
        &anomalous,
        &BrcdConfig::continuous(0),
        &BootstrapConfig::new(0, 5),
    )
    .unwrap_err();
    assert_eq!(*err.kind(), BrcdErrorEnum::DimensionMismatch);
}

#[test]
fn zero_top_k_is_rejected() {
    let normal = chain_data(20, 0.0, 51);
    let anomalous = chain_data(20, 4.0, 52);
    let err = brcd_run_bootstrap(
        &normal,
        &anomalous,
        &BrcdConfig::continuous(0),
        &BootstrapConfig::new(5, 0),
    )
    .unwrap_err();
    assert_eq!(*err.kind(), BrcdErrorEnum::DimensionMismatch);
}

#[test]
fn fewer_than_two_rows_is_empty_data() {
    let normal = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![1, 3]).unwrap();
    let anomalous = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![1, 3]).unwrap();
    let err = brcd_run_bootstrap(
        &normal,
        &anomalous,
        &BrcdConfig::continuous(0),
        &BootstrapConfig::new(4, 2),
    )
    .unwrap_err();
    assert_eq!(*err.kind(), BrcdErrorEnum::EmptyData);
}

#[test]
fn one_dimensional_data_is_a_dimension_mismatch() {
    let normal = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![3]).unwrap();
    let anomalous = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![3]).unwrap();
    let err = brcd_run_bootstrap(
        &normal,
        &anomalous,
        &BrcdConfig::continuous(0),
        &BootstrapConfig::new(4, 2),
    )
    .unwrap_err();
    assert_eq!(*err.kind(), BrcdErrorEnum::DimensionMismatch);
}

/// Rows with a weak dependence of the second column on the first and of the third on the second, so
/// that resamples of them learn different graphs.
fn weak_chain(n: usize, shift: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut data = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = dist.sample(&mut rng);
        let y = shift + 0.6 * x + dist.sample(&mut rng);
        let z = 0.6 * y + dist.sample(&mut rng);
        data.extend([x, y, z]);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

/// A learned graph, the number of resamples that gave it, and the rows of the first of them.
type SeenGraph = (MixedGraph<()>, usize, Vec<f64>);

/// The distinct graphs learned from `samples` resamples of `normal`, most frequent first.
fn resampled_graphs(
    normal: &CausalTensor<f64>,
    n: usize,
    samples: usize,
    rng: &mut Xoshiro256,
) -> Vec<SeenGraph> {
    let mut seen: Vec<SeenGraph> = Vec::new();
    for _ in 0..samples {
        let flat: Vec<f64> = (0..n)
            .flat_map(|_| {
                let r = rng.random_range(0..n);
                normal.as_slice()[r * 3..r * 3 + 3].to_vec()
            })
            .collect();
        let sample = CausalTensor::new(flat.clone(), vec![n, 3]).unwrap();
        let graph = boss_learn(&sample, &BossConfig::with_seed(5)).unwrap();
        match seen.iter_mut().find(|(g, _, _)| g.edges() == graph.edges()) {
            Some((_, count, _)) => *count += 1,
            None => seen.push((graph, 1, flat)),
        }
    }
    seen.sort_by_key(|(_, count, _)| std::cmp::Reverse(*count));
    seen
}

/// Asserts that the bootstrap result is the mean of the normalized posteriors of the `kept` graphs
/// under the normalized weights `exp(log_weights)`.
fn assert_marginal(
    normal: &CausalTensor<f64>,
    anomalous: &CausalTensor<f64>,
    config: &BrcdConfig<f64>,
    samples: usize,
    kept: &[SeenGraph],
    log_weights: &[f64],
) {
    let max = log_weights
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<f64> = log_weights.iter().map(|w| (w - max).exp()).collect();
    let weight_sum: f64 = weights.iter().sum();
    assert!(
        weights.iter().filter(|w| **w / weight_sum > 1e-3).count() > 1,
        "one graph dominates: {weights:?}"
    );

    let mut expected = [0.0; 3];
    for ((graph, _, _), w) in kept.iter().zip(&weights) {
        let single = brcd_run(normal, anomalous, Some(graph), config).unwrap();
        let sum: f64 = single.posterior().iter().sum();
        for (cand, p) in single.ranks().iter().zip(single.posterior()) {
            expected[cand[0]] += w / weight_sum * p / sum;
        }
    }

    let bootstrap = BootstrapConfig::new(samples, kept.len());
    let result = brcd_run_bootstrap(normal, anomalous, config, &bootstrap).unwrap();
    for (cand, p) in result.ranks().iter().zip(result.posterior()) {
        let expect = expected[cand[0]];
        assert!((p - expect).abs() < 1e-9, "{cand:?}: {p} vs {expect}");
    }
}

/// A kept graph `C`, seen `count` times, weighs `p(D|C) · (1/k) / (count/Σcount)`. The result is the
/// mean of the normalized posteriors under the normalized weights.
#[test]
fn the_marginal_weighs_each_graph_by_likelihood_over_frequency() {
    let (n, samples, top_k) = (12, 12, 3);
    let normal = weak_chain(n, 0.0, 404);
    let anomalous = weak_chain(n, 0.5, 402);
    let mut config = BrcdConfig::continuous(5);
    // Without a penalty all members of a class have the same likelihood, so any of them serves.
    config.ridge = 0.0;
    let family = GaussianFamilyConfig {
        ridge: 0.0,
        ..GaussianFamilyConfig::default()
    };

    let mut rng = Xoshiro256::from_seed(5);
    let mut seen = resampled_graphs(&normal, n, samples, &mut rng);
    assert!(seen.len() > top_k, "{} graphs", seen.len());
    seen.truncate(top_k);
    assert!(seen[0].1 > seen[top_k - 1].1, "the counts differ");
    let kept: usize = seen.iter().map(|(_, count, _)| count).sum();

    let log_weights: Vec<f64> = seen
        .iter()
        .map(|(graph, count, flat)| {
            let dag = representative_dag(graph).unwrap();
            let log_lik: f64 = (0..3)
                .map(|v| {
                    let y: Vec<f64> = flat.chunks(3).map(|r| r[v]).collect();
                    let parents = dag.parents(v);
                    let x: Vec<Vec<f64>> = if parents.is_empty() {
                        Vec::new()
                    } else {
                        flat.chunks(3)
                            .map(|r| parents.iter().map(|&p| r[p]).collect())
                            .collect()
                    };
                    gaussian_family_logdensity(&y, &x, None, false, &family)
                        .unwrap()
                        .iter()
                        .sum::<f64>()
                })
                .sum();
            log_lik - (top_k as f64).ln() - (*count as f64 / kept as f64).ln()
        })
        .collect();
    assert_marginal(&normal, &anomalous, &config, samples, &seen, &log_weights);
}

/// The discrete family uses the same weight, with the Dirichlet likelihood of the resample.
#[test]
fn the_discrete_marginal_weighs_each_graph_by_likelihood_over_frequency() {
    let (n, samples, top_k) = (12, 12, 3);
    let normal = discrete_chain(n, 0.0, 404);
    let anomalous = discrete_chain(n, 0.5, 402);
    let config = BrcdConfig::discrete(5);

    // The members of a class differ slightly in this likelihood, so the test draws the same ones.
    let log_lik = |dag: &MixedGraph<()>, flat: &[f64]| -> f64 {
        let column = |v: usize| flat.chunks(3).map(|r| r[v] as usize).collect::<Vec<_>>();
        (0..3)
            .map(|v| {
                let node = column(v);
                let parents = dag.parents(v);
                let rows: Vec<Vec<usize>> = if parents.is_empty() {
                    Vec::new()
                } else {
                    flat.chunks(3)
                        .map(|r| parents.iter().map(|&p| r[p] as usize).collect())
                        .collect()
                };
                let states = node.iter().max().unwrap() + 1;
                dirichlet_logdensity(&node, &rows, states, config.alpha_star)
                    .unwrap()
                    .iter()
                    .sum::<f64>()
            })
            .sum()
    };

    let mut rng = Xoshiro256::from_seed(5);
    let mut seen = resampled_graphs(&normal, n, samples, &mut rng);
    seen.truncate(top_k);

    let logs: Vec<f64> = seen
        .iter()
        .map(|(graph, count, flat)| {
            let dag = sample_dag::<f64, (), _>(graph, &mut rng).unwrap();
            log_lik(&dag, flat) - (*count as f64).ln()
        })
        .collect();
    assert_marginal(&normal, &anomalous, &config, samples, &seen, &logs);
}

/// Two rows are enough for a covariance.
#[test]
fn two_normal_rows_are_accepted() {
    let normal = chain_data(2, 0.0, 411);
    let anomalous = chain_data(20, 4.0, 412);
    let result = brcd_run_bootstrap(
        &normal,
        &anomalous,
        &BrcdConfig::continuous(0),
        &BootstrapConfig::new(2, 1),
    );
    assert_eq!(result.unwrap().ranks().len(), 3);
}
