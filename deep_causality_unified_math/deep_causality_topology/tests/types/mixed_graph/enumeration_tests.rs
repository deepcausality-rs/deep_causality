/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Exhaustive checks of the causal-discovery queries on every small graph.
//!
//! Each expectation comes from the definition of the quantity, evaluated by enumeration on plain
//! adjacency bitmasks, and shares no code with `MixedGraph`. The enumerations are themselves
//! checked against published counts:
//!
//! - labelled DAGs: Robinson, *Counting labeled acyclic digraphs* (1973); OEIS A003024,
//! - Markov equivalence classes: Gillispie & Perlman, *Enumerating Markov equivalence classes of
//!   acyclic digraph models* (2001); OEIS A007984,
//! - labelled chordal graphs: OEIS A058862.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::MixedGraph;
use std::collections::{BTreeMap, BTreeSet};

/// `parents[v]` is the bitmask of the vertices with an arc into `v`.
type Parents = [u8; 6];

/// Ordered vertex pairs: undirected edges as `(min, max)`, arcs as `(from, to)`.
type Pairs = Vec<(usize, usize)>;

/// The colliders `a → v ← b` with `a` and `b` non-adjacent, as `(a, v, b)` with `a < b`.
type Colliders = Vec<(usize, usize, usize)>;

fn vertex_pairs(n: usize) -> Pairs {
    (0..n)
        .flat_map(|a| (a + 1..n).map(move |b| (a, b)))
        .collect()
}

fn empty_graph(n: usize) -> MixedGraph<()> {
    let data = CausalTensor::new(vec![(); n], vec![n]).expect("one unit per vertex");
    MixedGraph::new(n, data, 0).expect("at least one vertex")
}

/// Strips parentless vertices until none is left. What remains lies on or behind a cycle.
fn is_acyclic(n: usize, parents: &Parents) -> bool {
    let mut left = (1u8 << n) - 1;
    while let Some(v) = (0..n).find(|&v| left & (1 << v) != 0 && parents[v] & left == 0) {
        left &= !(1 << v);
    }
    left == 0
}

fn has_arc(parents: &Parents, from: usize, to: usize) -> bool {
    parents[to] & (1 << from) != 0
}

/// The unshielded colliders of `parents` in the skeleton `edges`.
fn unshielded_colliders(n: usize, edges: &[(usize, usize)], parents: &Parents) -> Colliders {
    let mut out = Vec::new();
    for v in 0..n {
        for (a, b) in vertex_pairs(n) {
            if has_arc(parents, a, v) && has_arc(parents, b, v) && !edges.contains(&(a, b)) {
                out.push((a, v, b));
            }
        }
    }
    out
}

/// Every acyclic orientation of the skeleton `edges`.
fn acyclic_orientations(n: usize, edges: &[(usize, usize)]) -> Vec<Parents> {
    (0..1u32 << edges.len())
        .map(|code| {
            let mut parents = Parents::default();
            for (i, &(a, b)) in edges.iter().enumerate() {
                if code & (1 << i) == 0 {
                    parents[b] |= 1 << a;
                } else {
                    parents[a] |= 1 << b;
                }
            }
            parents
        })
        .filter(|parents| is_acyclic(n, parents))
        .collect()
}

/// The arcs every member of `dags` shares, ascending.
fn shared_arcs(edges: &[(usize, usize)], dags: &[Parents]) -> Pairs {
    let mut out: Pairs = edges
        .iter()
        .flat_map(|&(a, b)| [(a, b), (b, a)])
        .filter(|&(from, to)| dags.iter().all(|d| has_arc(d, from, to)))
        .collect();
    out.sort_unstable();
    out
}

/// Builds the graph with skeleton `edges` whose arcs are `arcs` and whose other edges are
/// undirected.
fn partially_directed(
    n: usize,
    edges: &[(usize, usize)],
    arcs: &[(usize, usize)],
) -> MixedGraph<()> {
    let mut g = empty_graph(n);
    for &(a, b) in edges {
        if arcs.contains(&(a, b)) {
            g.add_arc(a, b).expect("a fresh pair");
        } else if arcs.contains(&(b, a)) {
            g.add_arc(b, a).expect("a fresh pair");
        } else {
            g.add_undirected(a, b).expect("a fresh pair");
        }
    }
    g
}

/// The skeleton and the arcs that `code` spells in base four, one digit per vertex pair: absent,
/// ascending arc, descending arc, undirected.
fn decode_pdag(n: usize, code: usize) -> (Pairs, Pairs) {
    let mut edges = Vec::new();
    let mut arcs = Vec::new();
    for (i, (a, b)) in vertex_pairs(n).into_iter().enumerate() {
        match (code >> (2 * i)) & 3 {
            0 => continue,
            1 => arcs.push((a, b)),
            2 => arcs.push((b, a)),
            _ => {}
        }
        edges.push((a, b));
    }
    (edges, arcs)
}

/// Compares both closures of one PDAG with the arcs its consistent extensions share. Returns
/// `false` when the PDAG has no consistent extension, where the closures promise nothing.
fn check_closures(n: usize, edges: &[(usize, usize)], arcs: &[(usize, usize)]) -> bool {
    let mut given = Parents::default();
    for &(from, to) in arcs {
        given[to] |= 1 << from;
    }
    let colliders = unshielded_colliders(n, edges, &given);
    // A consistent extension keeps the skeleton and the arcs, and adds no unshielded collider.
    let extensions: Vec<Parents> = acyclic_orientations(n, edges)
        .into_iter()
        .filter(|d| arcs.iter().all(|&(from, to)| has_arc(d, from, to)))
        .filter(|d| unshielded_colliders(n, edges, d) == colliders)
        .collect();
    if extensions.is_empty() {
        return false;
    }
    let compelled = shared_arcs(edges, &extensions);

    let mut full = partially_directed(n, edges, arcs);
    full.meek_complete();
    assert_eq!(full.arcs(), compelled, "skeleton {edges:?}, arcs {arcs:?}");
    assert_eq!(full.num_edges(), edges.len(), "the skeleton is kept");
    assert_eq!(
        full.undirected_edges().len(),
        edges.len() - compelled.len(),
        "an edge that is not compelled stays undirected"
    );

    let mut restricted = partially_directed(n, edges, arcs);
    restricted.meek_complete_r1_r3();
    assert!(
        restricted.arcs().iter().all(|arc| compelled.contains(arc)),
        "R1-R3 orient only compelled edges: skeleton {edges:?}, arcs {arcs:?}"
    );
    true
}

// ---------------------------------------------------------------------------------------------
// Meek closures
// ---------------------------------------------------------------------------------------------

// Meek (1995), Theorem 4: R1-R4 orient exactly the edges that point the same way in every
// consistent DAG extension, for any arcs that admit one.
#[test]
fn the_complete_closure_orients_exactly_the_compelled_edges_of_every_small_pdag() {
    for n in 2..=4 {
        let codes = 1usize << (2 * vertex_pairs(n).len());
        let extendable = (0..codes)
            .filter(|&code| {
                let (edges, arcs) = decode_pdag(n, code);
                check_closures(n, &edges, &arcs)
            })
            .count();
        assert!(extendable > 0, "the sweep at n={n} reached no closure");
    }
}

// Every 997th of the 4^10 PDAGs on five vertices. 997 is odd, so the stride meets every digit at
// every vertex pair.
#[test]
fn the_complete_closure_orients_exactly_the_compelled_edges_of_five_vertex_pdags() {
    let n = 5;
    let codes = 1usize << (2 * vertex_pairs(n).len());
    let extendable = (0..codes)
        .step_by(997)
        .filter(|&code| {
            let (edges, arcs) = decode_pdag(n, code);
            check_closures(n, &edges, &arcs)
        })
        .count();
    assert!(extendable > 0, "the sweep reached no closure");
}

// Meek (1995), Theorem 3: from the pattern of a DAG, R1-R3 reach the essential graph, whose arcs
// are those every member of the Markov equivalence class shares.
#[test]
fn both_closures_reach_the_essential_graph_of_every_markov_equivalence_class() {
    for (n, dag_count, class_count) in [(2, 3, 2), (3, 25, 11), (4, 543, 185), (5, 29_281, 8_782)] {
        let pairs = vertex_pairs(n);
        let mut dags = 0;
        let mut classes = 0;
        for skeleton in 0..1usize << pairs.len() {
            let edges: Pairs = (0..pairs.len())
                .filter(|i| skeleton & (1 << i) != 0)
                .map(|i| pairs[i])
                .collect();
            // Verma & Pearl (1990): equivalent DAGs share skeleton and unshielded colliders.
            let mut by_colliders: BTreeMap<Colliders, Vec<Parents>> = BTreeMap::new();
            for d in acyclic_orientations(n, &edges) {
                dags += 1;
                by_colliders
                    .entry(unshielded_colliders(n, &edges, &d))
                    .or_default()
                    .push(d);
            }
            classes += by_colliders.len();
            for (colliders, members) in by_colliders {
                let pattern: BTreeSet<(usize, usize)> = colliders
                    .iter()
                    .flat_map(|&(a, v, b)| [(a, v), (b, v)])
                    .collect();
                let pattern: Pairs = pattern.into_iter().collect();
                let essential = shared_arcs(&edges, &members);

                let mut restricted = partially_directed(n, &edges, &pattern);
                restricted.meek_complete_r1_r3();
                assert_eq!(restricted.arcs(), essential, "R1-R3 from {colliders:?}");

                let mut full = partially_directed(n, &edges, &pattern);
                full.meek_complete();
                assert_eq!(full.arcs(), essential, "R1-R4 from {colliders:?}");
            }
        }
        assert_eq!(dags, dag_count, "labelled DAGs on {n} vertices");
        assert_eq!(classes, class_count, "equivalence classes on {n} vertices");
    }
}

// Holds for every input, extendable or not: a closure only turns undirected edges into arcs, and
// a second application finds nothing left to orient.
#[test]
fn a_closure_keeps_the_skeleton_and_the_arcs_and_is_idempotent() {
    let n = 4;
    for code in 0..1usize << (2 * vertex_pairs(n).len()) {
        let (edges, arcs) = decode_pdag(n, code);
        for with_r4 in [true, false] {
            let close = |g: &mut MixedGraph<()>| {
                if with_r4 {
                    g.meek_complete()
                } else {
                    g.meek_complete_r1_r3()
                }
            };
            let mut g = partially_directed(n, &edges, &arcs);
            close(&mut g);
            let skeleton: Pairs = g.edges().keys().copied().collect();
            assert_eq!(skeleton, edges, "code {code}");
            let closed = g.arcs();
            assert!(arcs.iter().all(|a| closed.contains(a)), "code {code}");
            assert_eq!(
                closed.len() + g.undirected_edges().len(),
                edges.len(),
                "code {code}"
            );
            close(&mut g);
            assert_eq!(g.arcs(), closed, "code {code}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Chordality
// ---------------------------------------------------------------------------------------------

/// The length of a shortest induced cycle of four or more vertices, by testing every vertex
/// subset: a subset induces a cycle when it is connected and each member has two neighbours in it.
fn shortest_hole(n: usize, edges: &[(usize, usize)]) -> Option<usize> {
    let mut neighbours = [0u8; 6];
    for &(a, b) in edges {
        neighbours[a] |= 1 << b;
        neighbours[b] |= 1 << a;
    }
    (0..1u8 << n)
        .filter(|s| s.count_ones() >= 4)
        .filter(|&s| {
            let members = || (0..n).filter(move |&v| s & (1 << v) != 0);
            if members().any(|v| (neighbours[v] & s).count_ones() != 2) {
                return false;
            }
            let mut reached = 1u8 << s.trailing_zeros();
            for _ in 0..n {
                for v in members() {
                    if reached & (1 << v) != 0 {
                        reached |= neighbours[v] & s;
                    }
                }
            }
            reached == s
        })
        .map(|s| s.count_ones() as usize)
        .min()
}

#[test]
fn chordality_matches_the_induced_cycle_definition_on_every_small_graph() {
    for (n, chordal_count) in [(1, 1), (2, 2), (3, 8), (4, 61), (5, 822), (6, 18_154)] {
        let pairs = vertex_pairs(n);
        let mut chordal = 0;
        for code in 0..1usize << pairs.len() {
            let edges: Pairs = (0..pairs.len())
                .filter(|i| code & (1 << i) != 0)
                .map(|i| pairs[i])
                .collect();
            let g = partially_directed(n, &edges, &[]);
            let witness = g.find_chordless_cycle();
            assert_eq!(
                witness.as_ref().map(Vec::len),
                shortest_hole(n, &edges),
                "edges {edges:?}"
            );
            assert_eq!(
                g.undirected_projection_is_chordal().is_ok(),
                witness.is_none(),
                "edges {edges:?}"
            );
            let Some(cycle) = witness else {
                chordal += 1;
                continue;
            };
            // Two cycle positions are joined exactly when they are neighbours on the cycle.
            let k = cycle.len();
            for (i, j) in vertex_pairs(k) {
                assert_ne!(cycle[i], cycle[j], "{cycle:?} repeats a vertex");
                let on_cycle = j == i + 1 || (i == 0 && j == k - 1);
                assert_eq!(
                    g.has_edge(cycle[i], cycle[j]),
                    on_cycle,
                    "{cycle:?} in {edges:?}"
                );
            }
        }
        assert_eq!(chordal, chordal_count, "labelled chordal graphs, n={n}");
    }
}

// ---------------------------------------------------------------------------------------------
// Acyclicity
// ---------------------------------------------------------------------------------------------

/// Every permutation of `0..n` in ascending lexicographic order.
fn permutations(n: usize) -> Vec<Vec<usize>> {
    (0..n).fold(vec![Vec::new()], |prefixes, _| {
        prefixes
            .into_iter()
            .flat_map(|p| {
                (0..n)
                    .filter(|v| !p.contains(v))
                    .map(|v| p.iter().copied().chain([v]).collect())
                    .collect::<Vec<Vec<usize>>>()
            })
            .collect()
    })
}

/// Calls `check` on every graph over `n` vertices whose edges are all arcs.
fn for_each_digraph(n: usize, mut check: impl FnMut(&MixedGraph<()>, &[(usize, usize)])) {
    let pairs = vertex_pairs(n);
    for code in 0..3usize.pow(pairs.len() as u32) {
        let mut rest = code;
        let mut arcs = Vec::new();
        for &(a, b) in &pairs {
            match rest % 3 {
                0 => {}
                1 => arcs.push((a, b)),
                _ => arcs.push((b, a)),
            }
            rest /= 3;
        }
        let mut g = empty_graph(n);
        for &(from, to) in &arcs {
            g.add_arc(from, to).expect("a fresh pair");
        }
        check(&g, &arcs);
    }
}

// "Smallest index first among the ready vertices" is the lexicographically least order that puts
// every parent before its children, so the first valid permutation is the answer.
#[test]
fn the_topological_order_is_the_least_valid_permutation() {
    for n in 1..=4 {
        let orders = permutations(n);
        for_each_digraph(n, |g, arcs| {
            let least = orders.iter().find(|order| {
                let place = |v: usize| order.iter().position(|&x| x == v);
                arcs.iter().all(|&(from, to)| place(from) < place(to))
            });
            assert_eq!(g.topological_sort().as_ref(), least, "arcs {arcs:?}");
        });
    }
}

#[test]
fn a_cycle_is_reported_exactly_when_the_arcs_are_not_a_dag() {
    for (n, dag_count) in [(1, 1), (2, 3), (3, 25), (4, 543), (5, 29_281)] {
        let mut dags = 0;
        for_each_digraph(n, |g, arcs| match g.find_cycle() {
            None => {
                dags += 1;
                assert!(!g.has_cycle(), "arcs {arcs:?}");
            }
            Some(cycle) => {
                assert!(g.has_cycle(), "arcs {arcs:?}");
                let distinct: BTreeSet<usize> = cycle.iter().copied().collect();
                assert_eq!(distinct.len(), cycle.len(), "{cycle:?} repeats a vertex");
                for (i, &from) in cycle.iter().enumerate() {
                    let to = cycle[(i + 1) % cycle.len()];
                    assert!(arcs.contains(&(from, to)), "{cycle:?} in {arcs:?}");
                }
            }
        });
        assert_eq!(dags, dag_count, "labelled DAGs on {n} vertices");
    }
}
