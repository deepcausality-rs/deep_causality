/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::brcd_config::BrcdConfig;
use deep_causality_algorithms::brcd::brcd_error::{BrcdError, BrcdErrorEnum};
use deep_causality_algorithms::brcd::brcd_gaussian::{
    GaussianFamilyConfig, gaussian_family_logdensity,
};
use deep_causality_algorithms::brcd::{BootstrapConfig, brcd_run, brcd_run_bootstrap};
use deep_causality_rand::{Distribution, Xoshiro256};
use deep_causality_stats::Normal;
use deep_causality_tensor::{CausalTensor, Tensor};
use deep_causality_topology::MixedGraph;

/// Linear-Gaussian chain X → Y → Z: `X=εx`, `Y=y_intercept+1.5X+εy`, `Z=2Y+εz`.
/// Columns are [X, Y, Z]; `n` rows.
fn chain_data(n: usize, y_intercept: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut data = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = dist.sample(&mut rng);
        let y = y_intercept + 1.5 * x + dist.sample(&mut rng);
        let z = 2.0 * y + dist.sample(&mut rng);
        data.push(x);
        data.push(y);
        data.push(z);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

/// A discrete chain X → Y → Z with integer states in `{0, 1, 2}`. `shift`
/// perturbs Y's mechanism between the two regimes.
fn discrete_chain(n: usize, shift: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let bucket = |v: f64| -> f64 {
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
        data.push(x);
        data.push(y);
        data.push(z);
    }
    CausalTensor::new(data, vec![n, 3]).unwrap()
}

/// The undirected chain CPDAG X — Y — Z (arcs = [], edges = {(X,Y),(Y,Z)}).
fn chain_cpdag() -> MixedGraph<()> {
    let data = CausalTensor::new(vec![(); 3], vec![3]).unwrap();
    let mut g = MixedGraph::new(3, data, 0).unwrap();
    g.add_undirected(0, 1).unwrap();
    g.add_undirected(1, 2).unwrap();
    g
}

#[test]
fn recovers_the_perturbed_mechanism() {
    // The anomaly perturbs p(Y | X) (Y's intercept jumps), so BRCD should rank
    // Y (index 1) as the top root cause.
    let normal = chain_data(120, 0.0, 1);
    let anomalous = chain_data(120, 4.0, 2);
    let cpdag = chain_cpdag();
    let config = BrcdConfig::continuous(7);

    let result = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();
    assert_eq!(result.top(), Some(&[1][..]), "ranks: {:?}", result.ranks());
}

#[test]
fn produces_a_normalized_ranking_over_all_candidates() {
    let normal = chain_data(80, 0.0, 11);
    let anomalous = chain_data(80, 3.0, 12);
    let cpdag = chain_cpdag();
    let result = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(3),
    )
    .unwrap();

    // k = 1 over 3 variables → 3 single-element candidate sets.
    assert_eq!(result.ranks().len(), 3);
    assert!(result.ranks().iter().all(|c| c.len() == 1));
    // The three variables each appear exactly once.
    let mut seen: Vec<usize> = result.ranks().iter().map(|c| c[0]).collect();
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2]);
    // Posterior is in descending order and finite.
    let post = result.posterior();
    assert!(post.iter().all(|p| p.is_finite()));
    assert!(post.windows(2).all(|w| w[0] >= w[1]));
}

#[test]
fn is_deterministic_under_a_fixed_seed() {
    let normal = chain_data(60, 0.0, 21);
    let anomalous = chain_data(60, 3.0, 22);
    let cpdag = chain_cpdag();
    let a = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(9),
    )
    .unwrap();
    let b = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(9),
    )
    .unwrap();
    assert_eq!(a, b);
}

#[test]
fn display_renders_the_ranking() {
    let normal = chain_data(40, 0.0, 31);
    let anomalous = chain_data(40, 3.0, 32);
    let cpdag = chain_cpdag();
    let result = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(1),
    )
    .unwrap();
    let text = format!("{result}");
    assert!(text.contains("BRCD Root-Cause Ranking"));
    assert!(text.contains("posterior="));
}

#[test]
fn misaligned_datasets_are_rejected() {
    let normal = chain_data(20, 0.0, 41);
    // Anomalous with only 2 columns → mismatch.
    let anomalous = CausalTensor::new(vec![0.0_f64; 20 * 2], vec![20, 2]).unwrap();
    let cpdag = chain_cpdag();
    assert_eq!(
        brcd_run(
            &normal,
            &anomalous,
            Some(&cpdag),
            &BrcdConfig::continuous(0)
        )
        .err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn too_many_root_causes_is_rejected() {
    let normal = chain_data(20, 0.0, 51);
    let anomalous = chain_data(20, 3.0, 52);
    let cpdag = chain_cpdag();
    let mut config = BrcdConfig::continuous(0);
    config.num_root_causes = 4; // > 3 variables
    assert_eq!(
        brcd_run(&normal, &anomalous, Some(&cpdag), &config).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn zero_root_causes_is_rejected() {
    let normal = chain_data(20, 0.0, 61);
    let anomalous = chain_data(20, 3.0, 62);
    let cpdag = chain_cpdag();
    let mut config = BrcdConfig::continuous(0);
    config.num_root_causes = 0; // k must be >= 1
    assert_eq!(
        brcd_run(&normal, &anomalous, Some(&cpdag), &config).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

/// Without rows on one side there is no change of regime to rank by.
#[test]
fn empty_datasets_are_rejected() {
    let empty = CausalTensor::new(Vec::<f64>::new(), vec![0, 3]).unwrap();
    let filled = chain_data(20, 0.0, 63);
    let cpdag = chain_cpdag();
    for (normal, anomalous) in [(&empty, &empty), (&filled, &empty), (&empty, &filled)] {
        assert_eq!(
            brcd_run(normal, anomalous, Some(&cpdag), &BrcdConfig::continuous(0)).err(),
            Some(BrcdError(BrcdErrorEnum::EmptyData))
        );
    }
}

#[test]
fn scores_the_discrete_family() {
    // Exercises the FamilyKind::Discrete branch: state binning, the Dirichlet
    // likelihood, and the full structural + posterior pipeline on discrete data.
    let normal = discrete_chain(120, 0.0, 71);
    let anomalous = discrete_chain(120, 1.5, 72);
    let cpdag = chain_cpdag();

    let result = brcd_run(&normal, &anomalous, Some(&cpdag), &BrcdConfig::discrete(7)).unwrap();

    // k = 1 over 3 variables → 3 single-element candidate sets, each variable once.
    assert_eq!(result.ranks().len(), 3);
    assert!(result.ranks().iter().all(|c| c.len() == 1));
    let mut seen: Vec<usize> = result.ranks().iter().map(|c| c[0]).collect();
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2]);

    // The shift is in p(Y | X), so Y (index 1) ranks first.
    assert_eq!(result.top(), Some(&[1][..]), "ranks: {:?}", result.ranks());

    // Posterior is finite and ranked descending.
    let post = result.posterior();
    assert!(post.iter().all(|p| p.is_finite()));
    assert!(post.windows(2).all(|w| w[0] >= w[1]));
}

#[test]
fn discrete_family_is_deterministic_under_a_fixed_seed() {
    let normal = discrete_chain(60, 0.0, 81);
    let anomalous = discrete_chain(60, 1.5, 82);
    let cpdag = chain_cpdag();
    let a = brcd_run(&normal, &anomalous, Some(&cpdag), &BrcdConfig::discrete(9)).unwrap();
    let b = brcd_run(&normal, &anomalous, Some(&cpdag), &BrcdConfig::discrete(9)).unwrap();
    assert_eq!(a, b);
}

#[test]
fn absent_cpdag_triggers_boss_and_returns_a_ranking() {
    // `None` makes brcd_run learn the CPDAG from the normal data via BOSS, then
    // rank. The anomaly perturbs p(Y | X), so Y (index 1) should rank first.
    let normal = chain_data(400, 0.0, 91);
    let anomalous = chain_data(400, 4.0, 92);
    let config = BrcdConfig::continuous(7);

    // `None` needs an explicit node type, since there is no graph to infer it.
    let result = brcd_run::<f64, ()>(&normal, &anomalous, None, &config).unwrap();

    assert_eq!(result.ranks().len(), 3, "k=1 over 3 vars");
    let mut seen: Vec<usize> = result.ranks().iter().map(|c| c[0]).collect();
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2]);
    assert!(result.posterior().iter().all(|p| p.is_finite()));
    assert_eq!(result.top(), Some(&[1][..]), "ranks: {:?}", result.ranks());
}

#[test]
fn supplied_cpdag_is_used_directly_without_structure_learning() {
    // With `Some(cpdag)` the supplied graph is used verbatim — the result is
    // identical to the pre-Option behaviour and independent of any BOSS run.
    let normal = chain_data(120, 0.0, 1);
    let anomalous = chain_data(120, 4.0, 2);
    let cpdag = chain_cpdag();
    let config = BrcdConfig::continuous(7);

    let a = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();
    let b = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.top(), Some(&[1][..]));
}

#[test]
fn absent_cpdag_still_rejects_empty_data() {
    // The `None` path validates the data too: no rows → EmptyData (BOSS cannot
    // learn from an empty sample).
    let normal = CausalTensor::new(Vec::<f64>::new(), vec![0, 3]).unwrap();
    let anomalous = CausalTensor::new(Vec::<f64>::new(), vec![0, 3]).unwrap();
    assert_eq!(
        brcd_run::<f64, ()>(&normal, &anomalous, None, &BrcdConfig::continuous(0)).err(),
        Some(BrcdError(BrcdErrorEnum::EmptyData))
    );
}

/// Four-variable linear-Gaussian data, columns [X0, X1, X2, X3]. The mechanism
/// is arbitrary but full-rank so every family scores finitely.
fn data4(n: usize, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut data = Vec::with_capacity(n * 4);
    for _ in 0..n {
        let x0 = dist.sample(&mut rng);
        let x1 = 0.7 * x0 + dist.sample(&mut rng);
        let x2 = 1.3 * x1 + dist.sample(&mut rng);
        let x3 = 0.5 * x2 + dist.sample(&mut rng);
        data.push(x0);
        data.push(x1);
        data.push(x2);
        data.push(x3);
    }
    CausalTensor::new(data, vec![n, 4]).unwrap()
}

/// A 4-vertex CPDAG in which candidate {0} has NO valid cut configuration:
/// arcs 1→2, 2→0, 3→0 and undirected 0—1. (See augment_tests for the proof that
/// both orientations of 0—1 are invalid.) Candidate {0} therefore scores as −∞
/// (the None-plan branch); the other single-element candidates score normally.
fn no_config_cpdag() -> MixedGraph<()> {
    let data = CausalTensor::new(vec![(); 4], vec![4]).unwrap();
    let mut g = MixedGraph::new(4, data, 0).unwrap();
    g.add_arc(1, 2).unwrap();
    g.add_arc(2, 0).unwrap();
    g.add_arc(3, 0).unwrap();
    g.add_undirected(0, 1).unwrap();
    g
}

#[test]
fn candidate_without_a_valid_configuration_scores_neg_inf() {
    // brcd_run must still return a full ranking: candidate {0} has no valid cut
    // configuration, so its plan is None and its log-posterior is −∞ (it sorts
    // last), while the remaining candidates rank normally. This exercises the
    // None-plan branch of the posterior assembly.
    let normal = data4(120, 101);
    let anomalous = data4(120, 102);
    let cpdag = no_config_cpdag();
    let result = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(7),
    )
    .unwrap();

    // k = 1 over 4 variables → 4 single-element candidates.
    assert_eq!(result.ranks().len(), 4);
    // Candidate {0} has no valid configuration → its plan is None and its
    // posterior weight collapses to 0.0 (−∞ log-posterior, exp-shifted).
    let idx0 = result
        .ranks()
        .iter()
        .position(|c| c == &vec![0])
        .expect("candidate {0} is present");
    assert_eq!(
        result.posterior()[idx0],
        0.0,
        "candidate {{0}} (no valid config) carries zero posterior; ranks: {:?}, post: {:?}",
        result.ranks(),
        result.posterior()
    );
    // The reported posterior weights are descending.
    let post = result.posterior();
    assert!(post.windows(2).all(|w| w[0] >= w[1]));
}

#[test]
fn multiple_root_causes_enumerate_pairwise_candidates() {
    // num_root_causes = 2 over 4 variables → C(4,2) = 6 candidate pairs. This
    // drives the k ≥ 2 path of the candidate combinations (the inner index-fill
    // loop), and every returned candidate is a sorted 2-element set.
    let normal = data4(120, 111);
    let anomalous = data4(120, 112);
    let cpdag = chain_cpdag4();
    let mut config = BrcdConfig::continuous(7);
    config.num_root_causes = 2;
    let result = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();

    assert_eq!(result.ranks().len(), 6, "C(4,2) = 6 pairs");
    for cand in result.ranks() {
        assert_eq!(cand.len(), 2);
        assert!(cand[0] < cand[1], "each pair is sorted ascending");
    }
    // All six unordered pairs over {0,1,2,3} appear exactly once.
    let mut seen: Vec<Vec<usize>> = result.ranks().to_vec();
    seen.sort();
    assert_eq!(
        seen,
        vec![
            vec![0, 1],
            vec![0, 2],
            vec![0, 3],
            vec![1, 2],
            vec![1, 3],
            vec![2, 3],
        ]
    );
}

/// The undirected chain CPDAG X0 — X1 — X2 — X3 over four vertices.
fn chain_cpdag4() -> MixedGraph<()> {
    let data = CausalTensor::new(vec![(); 4], vec![4]).unwrap();
    let mut g = MixedGraph::new(4, data, 0).unwrap();
    g.add_undirected(0, 1).unwrap();
    g.add_undirected(1, 2).unwrap();
    g.add_undirected(2, 3).unwrap();
    g
}

#[test]
fn non_2d_normal_tensor_is_rejected() {
    // A 1-D (non-matrix) normal tensor fails the shape_2d guard → DimensionMismatch.
    let normal = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![3]).unwrap();
    let anomalous = chain_data(20, 3.0, 121);
    let cpdag = chain_cpdag();
    assert_eq!(
        brcd_run(
            &normal,
            &anomalous,
            Some(&cpdag),
            &BrcdConfig::continuous(0)
        )
        .err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn non_2d_anomalous_tensor_is_rejected() {
    // A 3-D anomalous tensor fails the shape_2d guard → DimensionMismatch.
    let normal = chain_data(20, 0.0, 131);
    let anomalous = CausalTensor::new(vec![0.0_f64; 8], vec![2, 2, 2]).unwrap();
    let cpdag = chain_cpdag();
    assert_eq!(
        brcd_run(
            &normal,
            &anomalous,
            Some(&cpdag),
            &BrcdConfig::continuous(0)
        )
        .err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn discrete_family_rejects_negative_states() {
    // The discrete family rounds each value to a non-negative integer state; a
    // negative value (here -1.0) is outside the 0..K range and must be rejected.
    let normal = CausalTensor::new(vec![-1.0_f64, 0.0, 1.0, 0.0, 1.0, 2.0], vec![2, 3]).unwrap();
    let anomalous = CausalTensor::new(vec![0.0_f64, 1.0, 2.0, 1.0, 2.0, 0.0], vec![2, 3]).unwrap();
    let cpdag = chain_cpdag();
    assert_eq!(
        brcd_run(&normal, &anomalous, Some(&cpdag), &BrcdConfig::discrete(0)).err(),
        Some(BrcdError(BrcdErrorEnum::StateOutOfRange))
    );
}

/// One cell that is not a number spoils every candidate's likelihood, so the data are refused.
#[test]
fn non_finite_data_is_an_error() {
    let cpdag = chain_cpdag();
    let clean = chain_data(20, 0.0, 141);
    for bad in [f64::NAN, f64::INFINITY] {
        let mut flat = clean.as_slice().to_vec();
        flat[4] = bad;
        let dirty = CausalTensor::new(flat, vec![20, 3]).unwrap();
        for (normal, anomalous) in [(&dirty, &clean), (&clean, &dirty)] {
            let config = BrcdConfig::continuous(0);
            assert_eq!(
                brcd_run(normal, anomalous, Some(&cpdag), &config).err(),
                Some(BrcdError(BrcdErrorEnum::NonFiniteInput))
            );
            assert_eq!(
                brcd_run(normal, anomalous, Some(&cpdag), &BrcdConfig::discrete(0)).err(),
                Some(BrcdError(BrcdErrorEnum::StateOutOfRange))
            );
        }
    }
}

/// On a fully directed graph every candidate has one configuration of class size one, so the
/// log-posterior differences are those of the family likelihoods that gain the F-node as a parent.
#[test]
fn posterior_ratios_are_the_likelihood_gains_of_the_intervened_family() {
    let mut cpdag =
        MixedGraph::new(3, CausalTensor::new(vec![(); 3], vec![3]).unwrap(), 0).unwrap();
    cpdag.add_arc(0, 2).unwrap();
    cpdag.add_arc(1, 2).unwrap();
    let normal = chain_data(12, 0.0, 151);
    let anomalous = chain_data(12, 0.6, 152);
    let result = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(0),
    )
    .unwrap();

    let rows = combined_rows(&normal, &anomalous);
    let f: Vec<bool> = (0..24).map(|i| i >= 12).collect();
    let config = GaussianFamilyConfig::default();
    let gain = |node: usize| {
        let y: Vec<f64> = rows.iter().map(|r| r[node]).collect();
        let parents: Vec<Vec<f64>> = if node == 2 {
            rows.iter().map(|r| r[..2].to_vec()).collect()
        } else {
            Vec::new()
        };
        let sum = |f| -> f64 {
            gaussian_family_logdensity(&y, &parents, f, true, &config)
                .unwrap()
                .iter()
                .sum()
        };
        sum(Some(&f[..])) - sum(None)
    };
    let gains: Vec<f64> = (0..3).map(gain).collect();
    let best = gains.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(result.ranks().len(), 3);
    for (cand, p) in result.ranks().iter().zip(result.posterior()) {
        let expect = (gains[cand[0]] - best).exp();
        assert!((p - expect).abs() < 1e-9, "{cand:?}: {p} vs {expect}");
    }
}

/// A family of the augmented graph: the node, its parents, and whether the F-node is one of them.
type Family<'a> = (usize, &'a [usize], bool);

/// The rows of two tables of three columns, the normal ones first.
fn combined_rows<'a>(
    normal: &'a CausalTensor<f64>,
    anomalous: &'a CausalTensor<f64>,
) -> Vec<&'a [f64]> {
    let anomalous = anomalous.as_slice().chunks(3);
    normal.as_slice().chunks(3).chain(anomalous).collect()
}

/// The log-likelihood of each row under a DAG given by its families, without a ridge penalty. The
/// first `n_normal` rows are normal.
fn row_log_likelihood(rows: &[&[f64]], n_normal: usize, dag: &[Family]) -> Vec<f64> {
    let f: Vec<bool> = (0..rows.len()).map(|i| i >= n_normal).collect();
    let config = GaussianFamilyConfig {
        ridge: 0.0,
        ..GaussianFamilyConfig::default()
    };
    let mut total = vec![0.0; rows.len()];
    for &(node, parents, f_is_parent) in dag {
        let y: Vec<f64> = rows.iter().map(|r| r[node]).collect();
        let x: Vec<Vec<f64>> = if parents.is_empty() {
            Vec::new()
        } else {
            rows.iter()
                .map(|r| parents.iter().map(|&p| r[p]).collect())
                .collect()
        };
        let f = f_is_parent.then_some(&f[..]);
        let family = gaussian_family_logdensity(&y, &x, f, f_is_parent, &config).unwrap();
        total.iter_mut().zip(family).for_each(|(t, v)| *t += v);
    }
    total
}

/// `Σ_row ln Σ_config w_config · p(row | config)`.
fn mixture_log_likelihood(configs: &[(f64, Vec<f64>)]) -> f64 {
    (0..configs[0].1.len())
        .map(|r| {
            configs
                .iter()
                .map(|(w, l)| w * l[r].exp())
                .sum::<f64>()
                .ln()
        })
        .sum()
}

/// On 0 — 1 — 2 every candidate has several cut configurations. Each row mixes their likelihoods,
/// weighted by the share of the configuration's class size.
#[test]
fn each_row_mixes_the_cut_configurations_by_their_class_size() {
    let normal = chain_data(12, 0.0, 161);
    let anomalous = chain_data(12, 0.6, 162);
    let mut config = BrcdConfig::continuous(5);
    config.ridge = 0.0;
    let result = brcd_run(&normal, &anomalous, Some(&chain_cpdag()), &config).unwrap();

    let rows = combined_rows(&normal, &anomalous);
    let row = |dag: &[Family]| row_log_likelihood(&rows, 12, dag);

    // Candidate {0}. 0 → 1 compels 1 → 2 (one member); 1 → 0 leaves 1 — 2 free (two members, either
    // of which may be the sampled one). Candidate {2} mirrors it.
    let end = |a: usize, b: usize| -> Vec<f64> {
        let out = row(&[(a, &[], true), (1, &[a], false), (b, &[1], false)]);
        [
            row(&[(a, &[1], true), (1, &[], false), (b, &[1], false)]),
            row(&[(a, &[1], true), (1, &[b], false), (b, &[], false)]),
        ]
        .into_iter()
        .map(|into| mixture_log_likelihood(&[(1.0 / 3.0, out.clone()), (2.0 / 3.0, into)]))
        .collect()
    };
    // Candidate {1}: the fork and the two chains, one member each; the collider is excluded.
    let third = 1.0 / 3.0;
    let middle = mixture_log_likelihood(&[
        (
            third,
            row(&[(1, &[], true), (0, &[1], false), (2, &[1], false)]),
        ),
        (
            third,
            row(&[(0, &[], false), (1, &[0], true), (2, &[1], false)]),
        ),
        (
            third,
            row(&[(2, &[], false), (1, &[2], true), (0, &[1], false)]),
        ),
    ]);
    let expected = [end(0, 2), vec![middle], end(2, 0)];

    let posterior = |v: usize| {
        let at = result.ranks().iter().position(|c| c == &[v]).unwrap();
        result.posterior()[at].ln()
    };
    for v in [0, 2] {
        let got = posterior(v) - posterior(1);
        assert!(
            expected[v]
                .iter()
                .any(|e| (got - (e - middle)).abs() < 1e-8),
            "candidate {v}: {got} vs {:?} less {middle}",
            expected[v]
        );
    }
}

/// Vertex 2 is isolated, so candidate {2} has one configuration and is compared with candidates that
/// mix two.
#[test]
fn a_single_configuration_ranks_on_the_same_scale_as_a_mixture() {
    let normal = chain_data(12, 0.0, 171);
    let anomalous = chain_data(12, 0.6, 172);
    let mut cpdag =
        MixedGraph::new(3, CausalTensor::new(vec![(); 3], vec![3]).unwrap(), 0).unwrap();
    cpdag.add_undirected(0, 1).unwrap();
    let mut config = BrcdConfig::continuous(5);
    config.ridge = 0.0;
    let result = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();

    let rows = combined_rows(&normal, &anomalous);
    let row = |dag: &[Family]| row_log_likelihood(&rows, 12, dag);
    let pair = |a: usize, b: usize| {
        mixture_log_likelihood(&[
            (
                0.5,
                row(&[(a, &[], true), (b, &[a], false), (2, &[], false)]),
            ),
            (
                0.5,
                row(&[(a, &[b], true), (b, &[], false), (2, &[], false)]),
            ),
        ])
    };
    // Without a penalty both orientations of 0 — 1 have the same total likelihood.
    let isolated: f64 = row(&[(0, &[], false), (1, &[0], false), (2, &[], true)])
        .iter()
        .sum();
    let expected = [pair(0, 1), pair(1, 0), isolated];
    let best = expected.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    for (cand, p) in result.ranks().iter().zip(result.posterior()) {
        let expect = (expected[cand[0]] - best).exp();
        assert!((p - expect).abs() < 1e-8, "{cand:?}: {p} vs {expect}");
    }
}

/// `k` may equal the number of variables: the one candidate is the set of all of them.
#[test]
fn all_variables_may_be_the_candidate() {
    let mut config = BrcdConfig::continuous(0);
    config.num_root_causes = 3;
    let result = brcd_run(
        &chain_data(20, 0.0, 181),
        &chain_data(20, 3.0, 182),
        Some(&chain_cpdag()),
        &config,
    )
    .unwrap();
    assert_eq!(result.ranks(), &[vec![0, 1, 2]]);
    assert_eq!(result.posterior(), &[1.0]);
}

/// The candidates are the ten three-element subsets of five variables.
#[test]
fn triples_of_five_variables_are_all_candidates() {
    let mut rng = Xoshiro256::from_seed(191);
    let dist = Normal::new(0.0_f64, 1.0).unwrap();
    let mut noise = || {
        let flat: Vec<f64> = (0..100).map(|_| dist.sample(&mut rng)).collect();
        CausalTensor::new(flat, vec![20, 5]).unwrap()
    };
    let (normal, anomalous) = (noise(), noise());
    let cpdag: MixedGraph<()> =
        MixedGraph::new(5, CausalTensor::new(vec![(); 5], vec![5]).unwrap(), 0).unwrap();
    let mut config = BrcdConfig::continuous(0);
    config.num_root_causes = 3;
    let result = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();

    let mut seen = result.ranks().to_vec();
    seen.sort();
    let mut expected = Vec::new();
    for a in 0..5 {
        for b in (a + 1)..5 {
            for c in (b + 1)..5 {
                expected.push(vec![a, b, c]);
            }
        }
    }
    assert_eq!(seen, expected);
}

/// The ranking and the posterior weights at `f32` are those at `f64`, up to rounding.
#[test]
fn ranks_at_f32_as_at_f64() {
    let (normal, anomalous) = (chain_data(12, 0.0, 81), chain_data(12, 0.5, 82));
    let narrow = |t: &CausalTensor<f64>| {
        let cells: Vec<f32> = t.as_slice().iter().map(|&v| v as f32).collect();
        CausalTensor::new(cells, t.shape().to_vec()).unwrap()
    };
    let cpdag = chain_cpdag();
    let wide = brcd_run(
        &normal,
        &anomalous,
        Some(&cpdag),
        &BrcdConfig::continuous(0),
    )
    .unwrap();
    let single = brcd_run(
        &narrow(&normal),
        &narrow(&anomalous),
        Some(&cpdag),
        &BrcdConfig::continuous(0),
    )
    .unwrap();
    assert_eq!(single.ranks(), wide.ranks());
    for (a, b) in single.posterior().iter().zip(wide.posterior()) {
        assert!((f64::from(*a) - b).abs() < 1e-3, "{a} vs {b}");
    }
}

/// Data stored by variable and turned with `permute_axes` rank as the same data stored by row.
#[test]
fn transposed_storage_gives_the_same_ranking() {
    let (normal, anomalous) = (chain_data(20, 0.0, 83), chain_data(15, 0.6, 84));
    let by_variable = |t: &CausalTensor<f64>| {
        let rows = t.shape()[0];
        let cells: Vec<f64> = (0..3)
            .flat_map(|v| (0..rows).map(move |r| t.as_slice()[r * 3 + v]))
            .collect();
        let stored = CausalTensor::new(cells, vec![3, rows]).unwrap();
        stored.permute_axes(&[1, 0]).unwrap()
    };
    let cpdag = chain_cpdag();
    let config = BrcdConfig::continuous(0);
    let expect = brcd_run(&normal, &anomalous, Some(&cpdag), &config).unwrap();
    let (normal_t, anomalous_t) = (by_variable(&normal), by_variable(&anomalous));
    let turned = brcd_run(&normal_t, &anomalous_t, Some(&cpdag), &config).unwrap();
    assert_eq!(turned, expect);

    let bootstrap = BootstrapConfig::new(4, 2);
    assert_eq!(
        brcd_run_bootstrap(&normal_t, &anomalous_t, &config, &bootstrap).unwrap(),
        brcd_run_bootstrap(&normal, &anomalous, &config, &bootstrap).unwrap()
    );
}
