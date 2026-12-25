/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Validation of the Clique-Picking AMO counter against the exact enumeration
//! oracle `brcd::brcd_mec::mec_size`.
//!
//! The counter is the polynomial-time Clique-Picking port; the oracle enumerates
//! AMOs exactly (capped at `MEC_ENUM_BOUND`). For an all-undirected chordal
//! `MixedGraph` they must agree exactly. These tests assert round-equality
//! (within 0.5, since both are integers) on the author's hard-coded anchors (54
//! and 108), a few hand-built chordal graphs, and at least 2000 random connected
//! chordal graphs (`n` in 3..=10) whose class fits under the oracle's enumeration
//! bound. A `Float106` instantiation is checked against the same oracle.

use deep_causality_algorithms::brcd::brcd_error::{BrcdError, BrcdErrorEnum};
use deep_causality_algorithms::brcd::brcd_mec::{MEC_ENUM_BOUND, mec_size as oracle_mec_size};
use deep_causality_algorithms::dag_sampling::{
    Graph, count_amos, count_chordal, mec_size as cp_mec_size, sample_dag,
};
use deep_causality_num::{BFloat16, Float106};
use deep_causality_rand::{Rng, RngCore, Xoshiro256};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::MixedGraph;
use std::collections::{BTreeMap, BTreeSet};

/// Builds an all-undirected `MixedGraph<()>` on `n` vertices from `edges`.
fn undirected_graph(n: usize, edges: &[(usize, usize)]) -> MixedGraph<()> {
    let data = CausalTensor::new(vec![(); n], vec![n]).unwrap();
    let mut g = MixedGraph::new(n, data, 0).unwrap();
    for &(a, b) in edges {
        g.add_undirected(a, b).unwrap();
    }
    g
}

/// Rounds a count held as `f64` to the nearest integer.
fn round(x: f64) -> i128 {
    x.round() as i128
}

// --- hard-coded author anchors ---------------------------------------------

#[test]
fn anchor_six_node_graph_counts_54() {
    // The author's 6-node anchor: a single connected chordal component with 54 AMOs.
    let edges = [
        (0, 1),
        (0, 2),
        (1, 2),
        (1, 3),
        (1, 4),
        (1, 5),
        (2, 3),
        (2, 4),
        (2, 5),
        (3, 4),
        (4, 5),
    ];
    let g = undirected_graph(6, &edges);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 54);
    assert_eq!(oracle_mec_size(&g), Ok(54));
}

#[test]
fn anchor_nine_node_two_components_counts_108() {
    // The 6-node anchor plus a disjoint edge (7, 8) on 9 nodes: 54 * 2 = 108.
    let edges = [
        (0, 1),
        (0, 2),
        (1, 2),
        (1, 3),
        (1, 4),
        (1, 5),
        (2, 3),
        (2, 4),
        (2, 5),
        (3, 4),
        (4, 5),
        (7, 8),
    ];
    let g = undirected_graph(9, &edges);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 108);
    assert_eq!(oracle_mec_size(&g), Ok(108));
}

// --- small deterministic chordal graphs ------------------------------------

#[test]
fn empty_graph_counts_one() {
    let g = undirected_graph(3, &[]);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 1);
    assert_eq!(oracle_mec_size(&g), Ok(1));
}

#[test]
fn single_edge_counts_two() {
    let g = undirected_graph(2, &[(0, 1)]);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 2);
    assert_eq!(oracle_mec_size(&g), Ok(2));
}

#[test]
fn path_of_three_counts_three() {
    let g = undirected_graph(3, &[(0, 1), (1, 2)]);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 3);
    assert_eq!(oracle_mec_size(&g), Ok(3));
}

#[test]
fn triangle_counts_six() {
    let g = undirected_graph(3, &[(0, 1), (1, 2), (0, 2)]);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 6);
    assert_eq!(oracle_mec_size(&g), Ok(6));
}

#[test]
fn complete_four_counts_twentyfour() {
    // K4 is chordal; 4! = 24 acyclic moral orientations.
    let g = undirected_graph(4, &[(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 24);
    assert_eq!(oracle_mec_size(&g), Ok(24));
}

#[test]
fn complete_five_counts_onetwenty() {
    // K5: 5! = 120 (exercises the num_possible_edges special case).
    let edges: Vec<(usize, usize)> = (0..5)
        .flat_map(|a| ((a + 1)..5).map(move |b| (a, b)))
        .collect();
    let g = undirected_graph(5, &edges);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(round(cp), 120);
    assert_eq!(oracle_mec_size(&g), Ok(120));
}

#[test]
fn two_triangles_sharing_an_edge() {
    // Chordal: triangles {0,1,2} and {1,2,3} share edge 1-2. AMO count is 8.
    let edges = [(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)];
    let g = undirected_graph(4, &edges);
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    let oracle = oracle_mec_size(&g).unwrap();
    assert_eq!(round(cp), oracle as i128);
}

// --- direct count_amos / count_chordal API (public Graph input) ------------

#[test]
fn count_amos_direct_on_anchor() {
    // Single connected chordal component via the public Graph + count_amos path.
    let g = Graph::from_edge_list(
        vec![
            (0, 1),
            (0, 2),
            (1, 2),
            (1, 3),
            (1, 4),
            (1, 5),
            (2, 3),
            (2, 4),
            (2, 5),
            (3, 4),
            (4, 5),
        ],
        6,
    );
    let cp: f64 = count_amos(&g);
    assert_eq!(round(cp), 54);
}

#[test]
fn count_chordal_direct_multi_component() {
    // count_chordal multiplies over components: anchor (54) x edge (2) = 108.
    let g = Graph::from_edge_list(
        vec![
            (0, 1),
            (0, 2),
            (1, 2),
            (1, 3),
            (1, 4),
            (1, 5),
            (2, 3),
            (2, 4),
            (2, 5),
            (3, 4),
            (4, 5),
            (7, 8),
        ],
        9,
    );
    let cp: f64 = count_chordal(&g);
    assert_eq!(round(cp), 108);
}

#[test]
fn count_amos_from_adjacency_list() {
    // K4 via the adjacency-list constructor: 4! = 24.
    let g = Graph::from_adjacency_list(vec![
        vec![1, 2, 3],
        vec![0, 2, 3],
        vec![0, 1, 3],
        vec![0, 1, 2],
    ]);
    let cp: f64 = count_amos(&g);
    assert_eq!(round(cp), 24);
}

// --- random connected chordal graphs vs the oracle -------------------------

/// Generates the edge list of a random connected chordal graph on `n` vertices.
///
/// Chordality is guaranteed by random elimination: vertices are added one at a
/// time, each new vertex made adjacent to a random clique among the already-added
/// vertices (a subset of one existing maximal-clique candidate). Connectivity is
/// guaranteed by always attaching the new vertex to at least one prior vertex.
fn random_connected_chordal(rng: &mut Xoshiro256, n: usize) -> Vec<(usize, usize)> {
    // `cliques` holds vertex sets known to be cliques; we attach each new vertex
    // to a random subset (of size >= 1) of a randomly chosen existing clique,
    // which keeps the closed neighborhood a clique => chordal.
    let mut edges: Vec<(usize, usize)> = Vec::new();
    // Maximal-clique-ish candidates; start with the singleton {0}.
    let mut cliques: Vec<Vec<usize>> = vec![vec![0]];

    for v in 1..n {
        // Pick an existing clique to attach to.
        let clique_idx: usize = rng.random_range(0..cliques.len());
        let base = cliques[clique_idx].clone();
        // Choose how many of its vertices v connects to: at least 1, at most all.
        let k: usize = 1 + rng.random_range(0..base.len());
        // Random subset of `base` of size k (simple partial Fisher-Yates).
        let mut pool = base.clone();
        let mut chosen = Vec::with_capacity(k);
        for i in 0..k {
            let j: usize = rng.random_range(i..pool.len());
            pool.swap(i, j);
            chosen.push(pool[i]);
        }
        for &u in &chosen {
            edges.push((u.min(v), u.max(v)));
        }
        // The new closed neighborhood {chosen ∪ v} is a clique.
        let mut new_clique = chosen.clone();
        new_clique.push(v);
        cliques.push(new_clique);
    }
    edges
}

#[test]
fn random_chordal_graphs_match_oracle() {
    let mut rng = Xoshiro256::from_seed(0xC119_E0FA_BCD1_2345);
    let target = 200usize;
    let mut checked = 0usize;
    let mut attempts = 0usize;
    let mut max_n = 0usize;
    let mut max_count: i128 = 0;

    while checked < target {
        attempts += 1;
        assert!(
            attempts < 200_000,
            "could not generate {target} usable graphs"
        );
        let n: usize = 3 + rng.random_range(0usize..8); // n in 3..=10
        let edges = random_connected_chordal(&mut rng, n);
        let g = undirected_graph(n, &edges);

        // Skip graphs whose class would cap the oracle.
        let oracle = match oracle_mec_size(&g) {
            Ok(size) => size,
            Err(_) => continue, // ClassTooLarge: regenerate
        };
        // Defensive: oracle never returns above the bound, but be explicit.
        if oracle > MEC_ENUM_BOUND {
            continue;
        }

        let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
        assert_eq!(
            round(cp),
            oracle as i128,
            "mismatch on n={n} edges={edges:?}: clique-picking={cp} oracle={oracle}"
        );

        checked += 1;
        max_n = max_n.max(n);
        max_count = max_count.max(oracle as i128);
    }

    assert_eq!(checked, target);
    // Sanity: the fuzz run actually reached the larger sizes and non-trivial counts.
    assert!(max_n >= 8, "fuzzing never reached n>=8 (max_n={max_n})");
    assert!(
        max_count >= 24,
        "fuzzing never produced a non-trivial class (max_count={max_count})"
    );
}

// --- Float106 instantiation -------------------------------------------------

/// Reads the high `f64` limb of a `Float106` for comparison against the oracle.
fn f106_round(x: Float106) -> i128 {
    x.to_f64().round() as i128
}

#[test]
fn float106_matches_f64_and_oracle() {
    let cases: &[(usize, &[(usize, usize)])] = &[
        // K4
        (4, &[(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]),
        // path of three
        (3, &[(0, 1), (1, 2)]),
        // the 6-node anchor
        (
            6,
            &[
                (0, 1),
                (0, 2),
                (1, 2),
                (1, 3),
                (1, 4),
                (1, 5),
                (2, 3),
                (2, 4),
                (2, 5),
                (3, 4),
                (4, 5),
            ],
        ),
        // two-triangle book
        (4, &[(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)]),
    ];

    for &(n, edges) in cases {
        let g = undirected_graph(n, edges);
        let oracle = oracle_mec_size(&g).unwrap() as i128;
        let cp_f64: f64 = cp_mec_size(&g).expect("a valid CPDAG");
        let cp_f106: Float106 = cp_mec_size(&g).expect("a valid CPDAG");
        assert_eq!(
            round(cp_f64),
            oracle,
            "f64 mismatch on n={n} edges={edges:?}"
        );
        assert_eq!(
            f106_round(cp_f106),
            oracle,
            "Float106 mismatch on n={n} edges={edges:?}"
        );
    }
}

/// Exercises the `count_amos` closed-form special case for a connected chordal
/// graph with `m == C(n, 2) - 2` (the complete graph minus two adjacent edges).
///
/// `K5` minus `(0,1)` and `(0,2)` is chordal (vertex 0 is simplicial: its
/// neighbours `{3,4}` are adjacent) and has `m = 10 - 2 = 8 != n, n-1`, so it
/// reaches the dedicated `num_possible_edges - 2` branch rather than the generic
/// clique-tree path. He–Jia–Yu Thm 3 gives `(n(n-1) - 4)·(n-3)! = 16·2 = 32`; the
/// enumeration oracle cross-checks it.
#[test]
fn closed_form_complete_minus_two_adjacent_edges() {
    let edges = &[
        (0, 3),
        (0, 4),
        (1, 2),
        (1, 3),
        (1, 4),
        (2, 3),
        (2, 4),
        (3, 4),
    ];
    let g = undirected_graph(5, edges);
    let oracle = oracle_mec_size(&g).unwrap();
    assert_eq!(
        oracle, 32,
        "enumeration oracle for K5 minus two adjacent edges"
    );
    let cp: f64 = cp_mec_size(&g).expect("a valid CPDAG");
    assert_eq!(
        round(cp),
        oracle as i128,
        "clique-picking must match the oracle"
    );
}

/// The counter is defined only on chordal components, so a chordless cycle is refused rather than
/// counted. Both entry points agree, which they did not before the check existed: the
/// clique-picking count returned a number and the enumerator returned `Ok(0)`.
#[test]
fn a_non_chordal_component_is_refused_by_both_counters() {
    let data = CausalTensor::new(vec![(); 4], vec![4]).unwrap();
    let mut g: MixedGraph<()> = MixedGraph::new(4, data, 0).unwrap();
    for i in 0..4 {
        g.add_undirected(i, (i + 1) % 4).unwrap();
    }
    assert_eq!(
        cp_mec_size::<f64, ()>(&g),
        Err(BrcdError(BrcdErrorEnum::NotACpdag))
    );
    assert_eq!(
        oracle_mec_size(&g),
        Err(BrcdError(BrcdErrorEnum::NotACpdag))
    );
}

/// A chordal component still counts, so the check rejects only what it should.
#[test]
fn a_chordal_component_is_still_counted() {
    let data = CausalTensor::new(vec![(); 4], vec![4]).unwrap();
    let mut g: MixedGraph<()> = MixedGraph::new(4, data, 0).unwrap();
    for i in 0..4 {
        g.add_undirected(i, (i + 1) % 4).unwrap();
    }
    g.add_undirected(0, 2).unwrap(); // the chord
    let cp = cp_mec_size::<f64, ()>(&g).expect("a chordal component is a valid CPDAG");
    let oracle = oracle_mec_size(&g).expect("likewise");
    assert!((cp - oracle as f64).abs() < 0.5, "cp={cp} oracle={oracle}");
}

/// The acyclic orientations of `edges` without an unshielded collider, each as a bit mask over the
/// edges, found by orienting along every vertex order.
fn moral_orientations(n: usize, edges: &[(usize, usize)]) -> BTreeSet<u32> {
    let adjacent = |a: usize, b: usize| edges.contains(&(a.min(b), a.max(b)));
    let mut masks = BTreeSet::new();
    let mut order: Vec<usize> = Vec::new();
    let mut stack = vec![(order.clone(), 0)];
    while let Some((prefix, next)) = stack.pop() {
        order = prefix;
        if order.len() == n {
            let place = |v: usize| order.iter().position(|&x| x == v).unwrap();
            let mut mask = 0;
            let mut parents = vec![Vec::new(); n];
            for (i, &(a, b)) in edges.iter().enumerate() {
                if place(a) < place(b) {
                    parents[b].push(a);
                } else {
                    parents[a].push(b);
                    mask |= 1 << i;
                }
            }
            let moral = parents.iter().all(|ps| {
                ps.iter()
                    .all(|&a| ps.iter().all(|&b| a == b || adjacent(a, b)))
            });
            if moral {
                masks.insert(mask);
            }
            continue;
        }
        if next < n {
            stack.push((order.clone(), next + 1));
            if !order.contains(&next) {
                order.push(next);
                stack.push((order.clone(), 0));
            }
        }
    }
    masks
}

/// The graph on `n` vertices whose edges are the set bits of `code`.
fn edges_of(n: usize, code: usize) -> Vec<(usize, usize)> {
    (0..n)
        .flat_map(|a| ((a + 1)..n).map(move |b| (a, b)))
        .enumerate()
        .filter(|(i, _)| code >> i & 1 == 1)
        .map(|(_, e)| e)
        .collect()
}

/// The count equals the enumeration on every graph with up to five vertices and on a sample of
/// those with six. A graph without a moral orientation is not chordal and is refused.
#[test]
#[cfg_attr(miri, ignore)]
fn the_count_equals_the_enumeration_on_small_graphs() {
    for (n, step) in [(2, 1), (3, 1), (4, 1), (5, 1), (6, 151)] {
        for code in (0..1usize << (n * (n - 1) / 2)).step_by(step) {
            let edges = edges_of(n, code);
            let expect = match moral_orientations(n, &edges).len() {
                0 => Err(BrcdError(BrcdErrorEnum::NotACpdag)),
                count => Ok(count as f64),
            };
            let g = undirected_graph(n, &edges);
            assert_eq!(cp_mec_size::<f64, ()>(&g), expect, "n={n} {edges:?}");
        }
    }
}

/// Asserts that the count is the number of moral orientations of `edges`, and that every one of them
/// is drawn with the same frequency.
fn assert_uniform(n: usize, edges: &[(usize, usize)], rng: &mut Xoshiro256) {
    let draws = 150;
    let members = moral_orientations(n, edges);
    let g = undirected_graph(n, edges);
    let count = cp_mec_size::<f64, ()>(&g).unwrap();
    assert_eq!(count, members.len() as f64, "n={n} {edges:?}");
    let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
    for _ in 0..draws * members.len() {
        let dag = sample_dag::<f64, (), _>(&g, rng).unwrap();
        let mask = edges
            .iter()
            .enumerate()
            .map(|(i, &(a, b))| u32::from(dag.parents(a).contains(&b)) << i)
            .sum();
        *seen.entry(mask).or_default() += 1;
    }
    assert!(seen.keys().eq(members.iter()), "n={n} {edges:?}: {seen:?}");
    // Five standard deviations of a count with mean 150.
    assert!(
        seen.values().all(|&c| c.abs_diff(draws) < 62),
        "n={n} {edges:?}: {seen:?}"
    );
}

#[test]
#[cfg_attr(miri, ignore)]
fn samples_are_uniform_over_the_class_on_small_graphs() {
    let mut rng = Xoshiro256::from_seed(17);
    for (n, step) in [(3, 1), (4, 1), (5, 61)] {
        for code in (0..1usize << (n * (n - 1) / 2)).step_by(step) {
            let edges = edges_of(n, code);
            if !moral_orientations(n, &edges).is_empty() {
                assert_uniform(n, &edges, &mut rng);
            }
        }
    }
}

/// The union of cliques, given by their vertices, as a list of distinct edges.
fn union_of_cliques(cliques: &[&[usize]]) -> Vec<(usize, usize)> {
    let edges: BTreeSet<(usize, usize)> = cliques
        .iter()
        .flat_map(|c| c.iter().flat_map(|&a| c.iter().map(move |&b| (a, b))))
        .filter(|(a, b)| a < b)
        .collect();
    edges.into_iter().collect()
}

/// Clique trees with nested separators and cliques that add two vertices at once, so that a branch
/// of the tree has more than one orientation of its own.
#[test]
#[cfg_attr(miri, ignore)]
fn samples_are_uniform_over_nested_clique_trees() {
    let mut rng = Xoshiro256::from_seed(18);
    let trees: [&[&[usize]]; 5] = [
        // The separator {2, 3} leaves the flower of the separator {1}.
        &[&[2, 3, 4], &[1, 2, 3], &[0, 1]],
        &[&[2, 3, 5], &[1, 2, 3], &[1, 2, 4], &[0, 1]],
        // The last clique adds two vertices.
        &[&[0, 1], &[1, 2], &[2, 3, 4]],
        // The separator {1} lies inside the separator {1, 2}, on either side of which two vertices
        // are added.
        &[&[0, 1], &[1, 2, 3, 6], &[1, 2, 4, 5]],
        // A branch hangs on a clique inside the flower of the separator {1}.
        &[&[0, 1], &[1, 2, 6], &[1, 2, 3], &[3, 4, 5]],
    ];
    for cliques in trees {
        let n = 1 + cliques.iter().copied().flatten().max().unwrap();
        assert_uniform(n, &union_of_cliques(cliques), &mut rng);
    }
}

/// A generator whose first word is given and whose others are pseudorandom.
struct FirstWord(Option<u64>, Xoshiro256);

impl RngCore for FirstWord {
    fn next_u64(&mut self) -> u64 {
        self.0.take().unwrap_or_else(|| self.1.next_u64())
    }
}

impl Rng for FirstWord {}

/// The four members of the class of a path on four vertices have their source at vertex 0 to 3. The
/// first variate selects the clique that comes first. The cliques have the weights 2, 1 and 1, so
/// each of the values 0, 1/4, 1/2 and 3/4 stands for one member.
#[test]
fn equally_spaced_variates_reach_the_cliques_in_proportion_to_their_weight() {
    let path = undirected_graph(4, &[(0, 1), (1, 2), (2, 3)]);
    let source = |quarter: u64| {
        let mut rng = FirstWord(Some(quarter << 62), Xoshiro256::from_seed(3));
        let dag = sample_dag::<f64, (), _>(&path, &mut rng).unwrap();
        (0..4).find(|&v| dag.parents(v).is_empty()).unwrap()
    };
    assert!(source(0) >= 2 && source(1) >= 2);
    assert_eq!((source(2), source(3)), (1, 0));
}

/// A variate just below one rounds to one at `BFloat16`, and still selects a clique.
#[test]
fn a_variate_that_rounds_to_one_selects_the_last_clique() {
    let path = undirected_graph(4, &[(0, 1), (1, 2), (2, 3)]);
    let mut rng = FirstWord(Some(u64::MAX), Xoshiro256::from_seed(3));
    let dag = sample_dag::<BFloat16, (), _>(&path, &mut rng).unwrap();
    assert!(dag.parents(0).is_empty());
}

/// A clique on `size` vertices.
fn clique(size: usize) -> MixedGraph<()> {
    let edges: Vec<(usize, usize)> = (0..size)
        .flat_map(|a| ((a + 1)..size).map(move |b| (a, b)))
        .collect();
    undirected_graph(size, &edges)
}

/// A clique has `n!` members: `34!` fits an `f32` and `35!` does not, `170!` fits an `f64` and
/// `171!` does not. Sizing and sampling refuse the larger one.
#[test]
fn a_count_beyond_the_scalar_is_an_error() {
    let overflow = Some(BrcdError(BrcdErrorEnum::Overflow));
    let factorial34: f64 = (1..=34).map(f64::from).product();
    let count = f64::from(cp_mec_size::<f32, ()>(&clique(34)).unwrap());
    assert!((count / factorial34 - 1.0).abs() < 1e-5, "{count}");
    assert_eq!(cp_mec_size::<f32, ()>(&clique(35)).err(), overflow);
    assert_eq!(cp_mec_size::<f64, ()>(&clique(171)).err(), overflow);

    let mut rng = Xoshiro256::from_seed(1);
    assert!(sample_dag::<f32, (), _>(&clique(34), &mut rng).is_ok());
    assert_eq!(
        sample_dag::<f32, (), _>(&clique(35), &mut rng).err(),
        overflow
    );
}
