/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::{
    BicScorer, BossConfig, BrcdError, BrcdErrorEnum, FamilyScorer, Gst, best_order_search,
};
use deep_causality_rand::Xoshiro256;
use deep_causality_stats::RandomExt;
use deep_causality_tensor::{CausalTensor, CausalTensorStatsExt};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// One standard-normal draw via Box-Muller from two uniforms.
fn next_normal(rng: &mut Xoshiro256) -> f64 {
    // Guard u1 away from 0 so ln is finite.
    let u1: f64 = (rng.random::<f64>()).max(1e-12);
    let u2: f64 = rng.random::<f64>();
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

/// `n × 3` samples from a genuine linear-Gaussian chain X(0) → Y(1) → Z(2) with
/// unit-scale independent noise, so the chain skeleton is identifiable (the
/// variables are not near-collinear). Seeded for reproducibility.
fn chain_data(n: usize, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let mut flat = Vec::with_capacity(n * 3);
    for _ in 0..n {
        let x = next_normal(&mut rng);
        let y = x + next_normal(&mut rng);
        let z = y + next_normal(&mut rng);
        flat.push(x);
        flat.push(y);
        flat.push(z);
    }
    CausalTensor::from_slice(&flat, &[n, 3])
}

/// Undirected skeleton {min,max} edges implied by the per-variable parent sets.
fn skeleton(parents: &[Vec<usize>]) -> BTreeSet<(usize, usize)> {
    let mut s = BTreeSet::new();
    for (v, ps) in parents.iter().enumerate() {
        for &p in ps {
            s.insert((p.min(v), p.max(v)));
        }
    }
    s
}

#[test]
fn recovers_the_chain_skeleton() {
    let data = chain_data(600, 11);
    let cov = data.sample_covariance().unwrap();
    let cfg = BossConfig::<f64>::default();
    let scorer = BicScorer::new(&cov, 600, &cfg).unwrap();

    let res = best_order_search(&scorer, cfg.seed).unwrap();
    let sk = skeleton(&res.parents);
    // The chain's Markov equivalence class has skeleton X–Y–Z and no v-structure;
    // the learned DAG must share that skeleton (no spurious X–Z edge).
    assert!(sk.contains(&(0, 1)), "X–Y edge missing: {sk:?}");
    assert!(sk.contains(&(1, 2)), "Y–Z edge missing: {sk:?}");
    assert!(!sk.contains(&(0, 2)), "spurious X–Z edge: {sk:?}");

    let mut sorted = res.order.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, vec![0, 1, 2]);
}

#[test]
fn is_deterministic_for_a_fixed_seed() {
    let data = chain_data(400, 3);
    let cov = data.sample_covariance().unwrap();
    let cfg = BossConfig::<f64>::default();
    let scorer = BicScorer::new(&cov, 400, &cfg).unwrap();

    let a = best_order_search(&scorer, 42).unwrap();
    let b = best_order_search(&scorer, 42).unwrap();
    assert_eq!(a, b, "same seed + data must give the same result");
}

#[test]
fn single_variable_has_no_parents() {
    let col = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let n = col.len();
    let mut flat = Vec::new();
    for v in col {
        flat.push(v);
    }
    let data = CausalTensor::from_slice(&flat, &[n, 1]);
    let cov = data.sample_covariance().unwrap(); // 1 × 1
    let cfg = BossConfig::<f64>::default();
    let scorer = BicScorer::new(&cov, n, &cfg).unwrap();

    let res = best_order_search(&scorer, 0).unwrap();
    assert_eq!(res.order, vec![0]);
    assert_eq!(res.parents, vec![Vec::<usize>::new()]);
}

#[test]
fn two_correlated_variables_share_one_edge() {
    // Y = X + noise over a real Gaussian sample: a single, clear edge.
    let mut rng = Xoshiro256::from_seed(5);
    let n = 300;
    let mut flat = Vec::with_capacity(n * 2);
    for _ in 0..n {
        let x = next_normal(&mut rng);
        let y = x + 0.3 * next_normal(&mut rng);
        flat.push(x);
        flat.push(y);
    }
    let data = CausalTensor::from_slice(&flat, &[n, 2]);
    let cov = data.sample_covariance().unwrap();
    let cfg = BossConfig::<f64>::default();
    let scorer = BicScorer::new(&cov, n, &cfg).unwrap();

    let res = best_order_search(&scorer, 1).unwrap();
    assert_eq!(skeleton(&res.parents), BTreeSet::from([(0, 1)]));
}

/// A scorer that always errors, to exercise error propagation through the search.
struct FailingScorer {
    n: usize,
}
impl FamilyScorer<f64> for FailingScorer {
    fn score(&self, _node: usize, _parents: &[usize]) -> Result<f64, BrcdError> {
        Err(BrcdError(BrcdErrorEnum::NodeOutOfBounds))
    }
    fn num_vars(&self) -> usize {
        self.n
    }
}

#[test]
fn propagates_scorer_errors() {
    let scorer = FailingScorer { n: 3 };
    match best_order_search(&scorer, 0) {
        Err(e) => assert_eq!(*e.kind(), BrcdErrorEnum::NodeOutOfBounds),
        Ok(_) => panic!("expected the scorer error to propagate"),
    }
}

/// A scorer whose target vertex 0 always scores `−∞` (every parent set, including
/// the empty one). All other vertices score a fixed finite value. This drives the
/// non-finite handling in `total_score` and `better_mutation`.
struct NonFiniteScorer {
    n: usize,
}
impl FamilyScorer<f64> for NonFiniteScorer {
    fn score(&self, node: usize, _parents: &[usize]) -> Result<f64, BrcdError> {
        if node == 0 {
            Ok(f64::NEG_INFINITY)
        } else {
            Ok(1.0)
        }
    }
    fn num_vars(&self) -> usize {
        self.n
    }
}

#[test]
fn non_finite_family_score_yields_a_non_finite_total() {
    // Vertex 0 always scores −∞, so the total score over any order is −∞ (the
    // `total_score` non-finite short-circuit) and `better_mutation`'s prefix
    // accumulation hits its non-finite branch. The search must still terminate and
    // return a valid permutation of {0, 1, 2}.
    let scorer = NonFiniteScorer { n: 3 };
    let res = best_order_search(&scorer, 4).unwrap();
    let mut order = res.order.clone();
    order.sort_unstable();
    assert_eq!(order, vec![0, 1, 2]);
    assert_eq!(res.parents.len(), 3);
    // Vertex 0 can never improve any fit, so it takes no parents.
    assert!(res.parents[0].is_empty());
}

/// `n × 5` samples of a linear-Gaussian model over a random DAG, in units of `scale`.
fn random_sem_data(n: usize, scale: f64, seed: u64) -> CausalTensor<f64> {
    let mut rng = Xoshiro256::from_seed(seed);
    let mut weights = [[0.0_f64; 5]; 5];
    for (i, row) in weights.iter_mut().enumerate() {
        for w in row.iter_mut().take(i) {
            if rng.random::<f64>() < 0.5 {
                *w = 0.5 + rng.random::<f64>();
            }
        }
    }
    let mut flat = Vec::with_capacity(n * 5);
    for _ in 0..n {
        let mut x = [0.0_f64; 5];
        for i in 0..5 {
            let mean: f64 = (0..i).map(|j| weights[i][j] * x[j]).sum();
            x[i] = mean + next_normal(&mut rng);
        }
        flat.extend(x.iter().map(|v| v * scale));
    }
    CausalTensor::from_slice(&flat, &[n, 5])
}

/// The total score of `order`: each variable's best score given its predecessors.
fn order_score(order: &[usize], scorer: &BicScorer<'_, f64>) -> f64 {
    (0..order.len())
        .map(|i| {
            let mut tree = Gst::new(order[i], scorer).unwrap();
            tree.trace(&order[..i], scorer).unwrap().1
        })
        .sum()
}

/// No move of a single variable to another position improves the total score of the result. The last
/// three seeds need more than one sweep.
#[test]
fn the_final_order_is_optimal_under_single_moves() {
    let cfg = BossConfig::<f64>::default();
    for seed in (0..10).chain([113, 123, 186]) {
        let n = 300;
        let cov = random_sem_data(n, 10.0, seed).sample_covariance().unwrap();
        let scorer = BicScorer::new(&cov, n, &cfg).unwrap();
        let found = best_order_search(&scorer, seed).unwrap().order;
        let best = order_score(&found, &scorer);
        for from in 0..found.len() {
            for to in 0..found.len() {
                let mut moved = found.clone();
                let v = moved.remove(from);
                moved.insert(to, v);
                let score = order_score(&moved, &scorer);
                assert!(
                    score <= best + 1e-6,
                    "seed {seed}: {moved:?} scores {score}, the result {found:?} scores {best}"
                );
            }
        }
    }
}

/// A change of unit shifts every score by the same constant, so the skeleton stays.
#[test]
fn the_chain_skeleton_does_not_depend_on_the_unit() {
    let cfg = BossConfig::<f64>::default();
    let n = 600;
    let data = chain_data(n, 11);
    for scale in [1.0, 10.0, 1e3, 1e6] {
        let flat: Vec<f64> = data.as_slice().iter().map(|v| v * scale).collect();
        let cov = CausalTensor::from_slice(&flat, &[n, 3])
            .sample_covariance()
            .unwrap();
        let scorer = BicScorer::new(&cov, n, &cfg).unwrap();
        let res = best_order_search(&scorer, cfg.seed).unwrap();
        assert_eq!(
            skeleton(&res.parents),
            BTreeSet::from([(0, 1), (1, 2)]),
            "scale {scale}"
        );
    }
}

/// A family score of `+∞` counts as `−∞` wherever its variable stands, so it does not attract a move.
/// Vertex 0 has that score exactly when vertex 1 precedes it.
#[test]
fn a_positive_infinite_score_does_not_win_a_position() {
    struct Diverging;
    impl FamilyScorer<f64> for Diverging {
        fn score(&self, node: usize, parents: &[usize]) -> Result<f64, BrcdError> {
            Ok(if node == 0 && parents.contains(&1) {
                f64::INFINITY
            } else {
                1.0
            })
        }
        fn num_vars(&self) -> usize {
            3
        }
    }
    for seed in 0..8 {
        let found = best_order_search(&Diverging, seed).unwrap();
        assert!(
            found.parents[0].is_empty(),
            "seed {seed}: {:?}",
            found.order
        );
    }
}

/// Every position scores alike, so no variable moves: only a strict improvement moves one.
#[test]
fn a_tie_keeps_the_order() {
    struct Constant;
    impl FamilyScorer<f64> for Constant {
        fn score(&self, _node: usize, _parents: &[usize]) -> Result<f64, BrcdError> {
            Ok(1.0)
        }
        fn num_vars(&self) -> usize {
            4
        }
    }
    for seed in 0..4 {
        let found = best_order_search(&Constant, seed).unwrap();
        assert_eq!(found.order, vec![0, 1, 2, 3], "seed {seed}");
    }
}

/// Scores a family of one of three vertices by a function of the node and its parents.
struct Table(fn(usize, &[usize]) -> f64);

impl FamilyScorer<f64> for Table {
    fn score(&self, node: usize, parents: &[usize]) -> Result<f64, BrcdError> {
        Ok((self.0)(node, parents))
    }
    fn num_vars(&self) -> usize {
        3
    }
}

/// The order `0, 1, 2` scores 4. Vertex 1 or 2 in front gives 3, and vertex 0 at the end gives 12, so
/// the search has to try the later positions.
#[test]
fn a_variable_can_move_to_the_end() {
    let scorer = Table(|node, parents| {
        let has = |v: usize| parents.contains(&v);
        match node {
            0 if has(1) && has(2) => 10.0,
            0 if has(1) || has(2) => 1.0,
            1 if has(0) => 2.0,
            2 if has(1) => 2.0,
            _ => 0.0,
        }
    });
    for seed in 0..8 {
        let found = best_order_search(&scorer, seed).unwrap();
        assert_eq!(found.order, vec![1, 2, 0], "seed {seed}");
    }
}

/// Vertex 0 scores the same directly after vertex 1 and at the end. The first of the two is taken.
#[test]
fn the_first_of_equal_positions_is_taken() {
    let scorer = Table(|node, parents| match node {
        0 if parents.contains(&1) => 10.0,
        _ => 0.0,
    });
    for seed in 0..8 {
        let found = best_order_search(&scorer, seed).unwrap();
        assert_eq!(found.order, vec![1, 0, 2], "seed {seed}");
    }
}

/// Vertices 0 and 1 both gain from vertex 2, so `2, 0, 1` and `2, 1, 0` are equally good. The one
/// found depends on which vertex the sweep visits first. Only a sweep that starts with vertex 0 finds
/// the second, and a shuffle can leave it there.
#[test]
fn the_seed_selects_the_sweep_order() {
    let scorer = Table(|node, parents| {
        if node != 2 && parents.contains(&2) {
            10.0
        } else {
            0.0
        }
    });
    let found: BTreeSet<Vec<usize>> = (0..32)
        .map(|seed| best_order_search(&scorer, seed).unwrap().order)
        .collect();
    assert_eq!(found, BTreeSet::from([vec![2, 0, 1], vec![2, 1, 0]]));
}

/// Finite scores whose sum exceeds `f64` count as `−∞`, so that position does not attract a move.
/// Variables 1 and 2 each gain most of the range from 0 as a parent, which both cannot have.
#[test]
fn an_overflowing_total_does_not_win_a_position() {
    struct Huge;
    impl FamilyScorer<f64> for Huge {
        fn score(&self, node: usize, parents: &[usize]) -> Result<f64, BrcdError> {
            Ok(if node != 0 && parents.contains(&0) {
                1.5e308
            } else {
                1.0
            })
        }
        fn num_vars(&self) -> usize {
            3
        }
    }
    for seed in 0..8 {
        let found = best_order_search(&Huge, seed).unwrap();
        let children = [1, 2].map(|v| found.parents[v].contains(&0));
        assert_ne!(children, [true, true], "seed {seed}: {:?}", found.order);
    }
}
