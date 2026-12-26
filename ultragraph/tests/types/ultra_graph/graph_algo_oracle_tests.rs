/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every algorithm against a brute-force oracle on random graphs of at most seven slots, with
//! self-loops, parallel edges and tombstones. The oracles read an edge list and never the graph:
//! they enumerate simple paths, close the reachability relation, delete nodes or edges, or test
//! every subset of nodes.

use deep_causality_rand::{Rng, Xoshiro256};
use std::collections::BTreeSet;
use ultragraph::*;

/// The live positions and the edges between them. Parallel edges appear once each.
#[derive(Debug)]
struct Model {
    slots: usize,
    live: Vec<usize>,
    edges: Vec<(usize, usize, u32)>,
}

/// A random model and the graph built by the same operations, in the Dynamic state. One graph in
/// four has a removed node.
fn random_graph(rng: &mut Xoshiro256) -> (Model, UltraGraphWeighted<usize, u32>) {
    let slots = rng.random_range(1..8usize);
    let mut g = UltraGraphWeighted::new();
    for position in 0..slots {
        assert_eq!(g.add_node(position), Ok(position));
    }
    let mut edges: Vec<(usize, usize, u32)> = Vec::new();
    for _ in 0..rng.random_range(0..2 * slots + 1) {
        let a = rng.random_range(0..slots);
        let b = rng.random_range(0..slots);
        let cost = rng.random_range(0..10u32);
        edges.push((a, b, cost));
        g.add_edge(a, b, cost).unwrap();
    }
    let mut live: Vec<usize> = (0..slots).collect();
    if rng.random_range(0..4usize) == 0 {
        let gone = rng.random_range(0..slots);
        live.retain(|&p| p != gone);
        edges.retain(|&(s, t, _)| s != gone && t != gone);
        g.remove_node(gone).unwrap();
    }
    (Model { slots, live, edges }, g)
}

impl Model {
    /// The model after a freeze: the live nodes numbered from 0 in ascending order.
    fn renumbered(&self) -> Self {
        let rank = |p: usize| self.live.iter().position(|&q| q == p).unwrap();
        Self {
            slots: self.live.len(),
            live: (0..self.live.len()).collect(),
            edges: self
                .edges
                .iter()
                .map(|&(a, b, cost)| (rank(a), rank(b), cost))
                .collect(),
        }
    }

    /// The number of edges from `a` to `b`.
    fn multiplicity(&self, a: usize, b: usize) -> usize {
        self.edges
            .iter()
            .filter(|&&(s, t, _)| (s, t) == (a, b))
            .count()
    }

    /// The cost of the lightest edge from `a` to `b`.
    fn lightest(&self, a: usize, b: usize) -> Option<u32> {
        self.edges
            .iter()
            .filter(|&&(s, t, _)| (s, t) == (a, b))
            .map(|&(_, _, cost)| cost)
            .min()
    }

    fn linked(&self, a: usize, b: usize, directed: bool) -> bool {
        self.lightest(a, b).is_some() || (!directed && self.lightest(b, a).is_some())
    }

    /// Every path without a repeated node from the end of `path` to `t`, as extensions of `path`.
    fn simple_paths(&self, path: Vec<usize>, t: usize, directed: bool) -> Vec<Vec<usize>> {
        let current = path[path.len() - 1];
        if current == t {
            return vec![path];
        }
        self.live
            .iter()
            .filter(|&&next| !path.contains(&next) && self.linked(current, next, directed))
            .flat_map(|&next| {
                let mut longer = path.clone();
                longer.push(next);
                self.simple_paths(longer, t, directed)
            })
            .collect()
    }

    /// `closure[a][b]`: a walk of one edge or more leads from `a` to `b` (Warshall).
    fn closure(&self) -> Vec<Vec<bool>> {
        let mut closure = vec![vec![false; self.slots]; self.slots];
        for &(a, b, _) in &self.edges {
            closure[a][b] = true;
        }
        for k in 0..self.slots {
            for a in 0..self.slots {
                for b in 0..self.slots {
                    closure[a][b] |= closure[a][k] && closure[k][b];
                }
            }
        }
        closure
    }

    /// The number of undirected connected components of the subgraph on `nodes`.
    fn components(&self, nodes: &[usize]) -> usize {
        let mut left: BTreeSet<usize> = nodes.iter().copied().collect();
        let mut count = 0;
        while let Some(seed) = left.pop_first() {
            count += 1;
            let mut pending = vec![seed];
            while let Some(u) = pending.pop() {
                let next: Vec<usize> = left
                    .iter()
                    .copied()
                    .filter(|&v| self.linked(u, v, false))
                    .collect();
                for v in next {
                    left.remove(&v);
                    pending.push(v);
                }
            }
        }
        count
    }

    fn without(nodes: &[usize], gone: usize) -> Vec<usize> {
        nodes.iter().copied().filter(|&p| p != gone).collect()
    }

    /// The unordered pairs joined by one undirected edge whose deletion raises the number of
    /// components. Two edges of opposite direction make one undirected edge, two edges of the
    /// same direction make two.
    fn bridges(&self) -> Vec<(usize, usize)> {
        let before = self.components(&self.live);
        self.live
            .iter()
            .flat_map(|&a| self.live.iter().map(move |&b| (a, b)))
            .filter(|&(a, b)| a < b)
            .filter(|&(a, b)| self.multiplicity(a, b).max(self.multiplicity(b, a)) == 1)
            .filter(|&(a, b)| {
                let mut edges = self.edges.clone();
                edges.retain(|&(s, t, _)| (s, t) != (a, b) && (s, t) != (b, a));
                let without = Self {
                    slots: self.slots,
                    live: self.live.clone(),
                    edges,
                };
                without.components(&self.live) > before
            })
            .collect()
    }

    /// The live nodes whose deletion raises the number of components.
    fn cut_vertices(&self, nodes: &[usize]) -> Vec<usize> {
        let before = self.components(nodes);
        nodes
            .iter()
            .copied()
            .filter(|&p| self.components(&Self::without(nodes, p)) > before)
            .collect()
    }

    /// The maximal sets of two or more nodes that are connected and have no cut vertex.
    fn blocks(&self) -> Vec<Vec<usize>> {
        let inseparable: Vec<Vec<usize>> = (0..1usize << self.live.len())
            .map(|mask| {
                self.live
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| mask >> bit & 1 == 1)
                    .map(|(_, &p)| p)
                    .collect::<Vec<usize>>()
            })
            .filter(|set| set.len() >= 2)
            .filter(|set| self.components(set) == 1 && self.cut_vertices(set).is_empty())
            .collect();
        let mut maximal: Vec<Vec<usize>> = inseparable
            .iter()
            .filter(|set| {
                !inseparable
                    .iter()
                    .any(|other| other.len() > set.len() && set.iter().all(|p| other.contains(p)))
            })
            .cloned()
            .collect();
        maximal.sort();
        maximal
    }
}

/// Runs `check` on 300 random frozen graphs with the models of their positions.
fn for_random_graphs(seed: u64, check: impl Fn(&Model, &UltraGraphWeighted<usize, u32>)) {
    let mut rng = Xoshiro256::from_seed(seed);
    for _ in 0..300 {
        let (m, mut g) = random_graph(&mut rng);
        g.freeze();
        check(&m.renumbered(), &g);
    }
}

#[test]
fn test_path_queries_agree_with_simple_path_enumeration() {
    for_random_graphs(41, |m, g| {
        // One past the table reads as absent.
        for s in 0..=m.slots {
            for t in 0..=m.slots {
                let paths = if m.live.contains(&s) && m.live.contains(&t) {
                    m.simple_paths(vec![s], t, true)
                } else {
                    Vec::new()
                };
                let what = format!("{s} to {t} in {m:?}");

                assert_eq!(g.is_reachable(s, t), Ok(!paths.is_empty()), "{what}");

                let fewest = paths.iter().map(Vec::len).min();
                assert_eq!(g.shortest_path_len(s, t), Ok(fewest), "{what}");
                let found = g.shortest_path(s, t).unwrap();
                assert_eq!(found.as_ref().map(Vec::len), fewest, "{what}");
                assert!(found.is_none_or(|path| paths.contains(&path)), "{what}");

                let cost = |path: &Vec<usize>| -> u32 {
                    path.windows(2)
                        .map(|hop| m.lightest(hop[0], hop[1]).unwrap())
                        .sum()
                };
                let cheapest = paths.iter().map(cost).min();
                let found = g.shortest_weighted_path(s, t).unwrap();
                assert_eq!(found.as_ref().map(|(_, w)| *w), cheapest, "{what}");
                assert_eq!(found.as_ref().map(|(p, _)| cost(p)), cheapest, "{what}");
                assert!(
                    found.is_none_or(|(path, _)| paths.contains(&path)),
                    "{what}"
                );
            }
        }
    });
}

#[test]
fn test_strongly_connected_components_are_the_classes_of_mutual_reachability() {
    for_random_graphs(42, |m, g| {
        let closure = m.closure();
        let mut expected: Vec<Vec<usize>> = m
            .live
            .iter()
            .map(|&a| {
                m.live
                    .iter()
                    .copied()
                    .filter(|&b| a == b || (closure[a][b] && closure[b][a]))
                    .collect()
            })
            .collect();
        expected.sort();
        expected.dedup();

        let mut found = g.strongly_connected_components().unwrap();
        found.iter_mut().for_each(|scc| scc.sort_unstable());
        found.sort();
        assert_eq!(found, expected, "{m:?}");
    });
}

#[test]
fn test_cycle_detection_and_topological_order_agree_with_the_closure() {
    for_random_graphs(43, |m, g| {
        let closure = m.closure();
        let cyclic = m.live.iter().any(|&p| closure[p][p]);
        assert_eq!(g.has_cycle(), Ok(cyclic), "{m:?}");

        let cycle = g.find_cycle().unwrap();
        assert_eq!(cycle.is_some(), cyclic, "{m:?}");
        if let Some(walk) = cycle {
            // Closed, along edges, and no node repeats before the end.
            assert!(walk.len() >= 2, "{walk:?} in {m:?}");
            assert_eq!(walk.first(), walk.last(), "{m:?}");
            assert!(
                walk.windows(2).all(|hop| m.linked(hop[0], hop[1], true)),
                "{walk:?} in {m:?}"
            );
            let distinct: BTreeSet<usize> = walk.iter().copied().collect();
            assert_eq!(distinct.len(), walk.len() - 1, "{walk:?} in {m:?}");
        }

        let order = g.topological_sort().unwrap();
        assert_eq!(order.is_none(), cyclic, "{m:?}");
        if let Some(order) = order {
            let mut nodes = order.clone();
            nodes.sort_unstable();
            assert_eq!(nodes, m.live, "{m:?}");
            let rank = |p: usize| order.iter().position(|&q| q == p);
            assert!(
                m.edges.iter().all(|&(a, b, _)| rank(a) < rank(b)),
                "{order:?} in {m:?}"
            );
        }
    });
}

#[test]
fn test_cut_vertices_blocks_and_bridges_agree_with_deletion() {
    for_random_graphs(44, |m, g| {
        assert_eq!(
            g.articulation_points().unwrap(),
            m.cut_vertices(&m.live),
            "{m:?}"
        );
        let mut found = g.biconnected_components().unwrap();
        found.sort();
        assert_eq!(found, m.blocks(), "{m:?}");
        assert_eq!(g.bridges().unwrap(), m.bridges(), "{m:?}");
    });
}

/// The share of the shortest paths from `s` to `t` that pass through each slot, the ends
/// excluded, or `None` when `t` is out of reach. Directed, a hop over parallel edges makes one path
/// per edge; undirected, it makes one path.
fn path_shares(m: &Model, s: usize, t: usize, directed: bool) -> Option<Vec<f64>> {
    let mut paths = m.simple_paths(vec![s], t, directed);
    let fewest = paths.iter().map(Vec::len).min()?;
    paths.retain(|path| path.len() == fewest);
    let count = |path: &Vec<usize>| -> usize {
        path.windows(2)
            .map(|hop| {
                if directed {
                    m.multiplicity(hop[0], hop[1])
                } else {
                    1
                }
            })
            .product()
    };
    let total: usize = paths.iter().map(count).sum();
    let mut shares = vec![0.0; m.slots];
    for path in &paths {
        for &v in path.iter().skip(1).take(fewest.saturating_sub(2)) {
            shares[v] += count(path) as f64 / total as f64;
        }
    }
    Some(shares)
}

fn assert_scores(found: Vec<(usize, f64)>, m: &Model, expected: &[f64], what: &str) {
    let nodes: Vec<usize> = found.iter().map(|&(p, _)| p).collect();
    assert_eq!(nodes, m.live, "{what}: {m:?}");
    for (p, score) in found {
        assert!(
            (score - expected[p]).abs() < 1e-12,
            "{what}: node {p} scores {score}, expected {}: {m:?}",
            expected[p]
        );
    }
}

/// Betweenness is the share of shortest paths through a node summed over the ordered (directed) or
/// unordered (undirected) pairs of the other nodes; normalised, it is the mean over those pairs.
/// Both are taken over ordered pairs here, since an undirected pair has the same share in both
/// orders.
#[test]
fn test_betweenness_is_the_sum_or_the_mean_of_the_shares_over_the_other_pairs() {
    for_random_graphs(45, |m, g| {
        for directed in [true, false] {
            let mut sum = vec![0.0; m.slots];
            let mut mean = vec![0.0; m.slots];
            for &v in &m.live {
                let others = Model::without(&m.live, v);
                let shares: Vec<f64> = others
                    .iter()
                    .flat_map(|&s| others.iter().map(move |&t| (s, t)))
                    .filter(|(s, t)| s != t)
                    .map(|(s, t)| path_shares(m, s, t, directed).map_or(0.0, |share| share[v]))
                    .collect();
                if !shares.is_empty() {
                    let total = shares.iter().sum::<f64>();
                    sum[v] = if directed { total } else { total / 2.0 };
                    mean[v] = total / shares.len() as f64;
                }
            }
            for (normalized, expected) in [(false, &sum), (true, &mean)] {
                assert_scores(
                    g.betweenness_centrality(directed, normalized).unwrap(),
                    m,
                    expected,
                    &format!("directed {directed}, normalized {normalized}"),
                );
            }
        }
    });
}

/// Unnormalised pathway betweenness is the sum of the shares over the pathways given; a pathway
/// given twice counts twice.
#[test]
fn test_pathway_betweenness_sums_the_shares_of_the_pathways() {
    for_random_graphs(46, |m, g| {
        let pathways: Vec<(usize, usize)> = m
            .live
            .iter()
            .flat_map(|&s| m.live.iter().map(move |&t| (s, t)))
            .filter(|(s, t)| (s + 2 * t) % 3 != 0)
            .flat_map(|(s, t)| std::iter::repeat_n((s, t), 1 + (s + t) % 2))
            .collect();
        for directed in [true, false] {
            let mut sum = vec![0.0; m.slots];
            for &(s, t) in &pathways {
                for (total, share) in sum
                    .iter_mut()
                    .zip(path_shares(m, s, t, directed).unwrap_or_default())
                {
                    *total += share;
                }
            }
            assert_scores(
                g.pathway_betweenness_centrality(&pathways, directed, false)
                    .unwrap(),
                m,
                &sum,
                &format!("pathways, directed {directed}"),
            );
        }
    });
}

/// Every read answers the model in the Dynamic state, after a freeze, after the unfreeze that
/// follows, and after a second freeze. From the first freeze on, the live nodes are numbered from
/// 0. The payloads travel with their nodes and edges. Inbound traversal needs a frozen graph.
#[test]
fn test_every_state_of_a_round_trip_lists_the_same_edges() {
    let mut rng = Xoshiro256::from_seed(47);
    for _ in 0..300 {
        let (built, mut g) = random_graph(&mut rng);
        // The payload of a node is the position it was added at.
        let payloads = built.live.clone();
        let renumbered = built.renumbered();
        for stage in ["dynamic", "frozen", "unfrozen", "refrozen"] {
            match stage {
                "dynamic" => {}
                "unfrozen" => g.unfreeze(),
                _ => g.freeze(),
            }
            let m = if stage == "dynamic" {
                &built
            } else {
                &renumbered
            };
            assert_eq!(g.is_frozen(), matches!(stage, "frozen" | "refrozen"));
            assert_eq!(g.number_nodes(), m.live.len(), "{stage}: {m:?}");
            assert_eq!(g.number_edges(), m.edges.len(), "{stage}: {m:?}");
            assert_eq!(g.get_last_index(), m.live.last().copied(), "{stage}: {m:?}");

            for p in 0..=built.slots {
                let rank = m.live.iter().position(|&q| q == p);
                let live = rank.is_some();
                assert_eq!(
                    g.get_node(p).copied(),
                    rank.map(|r| payloads[r]),
                    "{stage}: {m:?}"
                );

                let mut out: Vec<(usize, u32)> = m
                    .edges
                    .iter()
                    .filter(|&&(s, _, _)| s == p)
                    .map(|&(_, t, cost)| (t, cost))
                    .collect();
                out.sort_unstable();
                let found = g.get_edges(p).map(|edges| {
                    if g.is_frozen() {
                        assert!(edges.is_sorted_by_key(|(t, _)| *t), "{stage}: {m:?}");
                    }
                    let mut edges: Vec<(usize, u32)> =
                        edges.into_iter().map(|(t, cost)| (t, *cost)).collect();
                    edges.sort_unstable();
                    edges
                });
                assert_eq!(found, live.then_some(out), "{stage}: edges of {p}: {m:?}");

                let mut into: Vec<usize> = m
                    .edges
                    .iter()
                    .filter(|&&(_, t, _)| t == p)
                    .map(|&(s, _, _)| s)
                    .collect();
                into.sort_unstable();
                let expected = if !g.is_frozen() {
                    Err(GraphError::GraphNotFrozen)
                } else if live {
                    Ok(into)
                } else {
                    Err(GraphError::NodeNotFound(p))
                };
                let found = g.inbound_edges(p).map(Iterator::collect::<Vec<_>>);
                assert_eq!(found, expected, "{stage}: into {p}: {m:?}");
            }
        }
    }
}
