/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use std::ops::Add;
use ultragraph::{
    EdgeKey, GraphError, GraphMut, ParallelEdges, PathfindingGraphAlgorithms, UltraGraph,
    UltraGraphWeighted,
};

use ultragraph::utils::utils_tests;
#[test]
fn test_is_reachable_on_dynamic_graph() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    g.add_node(1).unwrap();
    assert!(matches!(
        g.is_reachable(0, 1),
        Err(GraphError::GraphNotFrozen)
    ));
}

#[test]
fn test_is_reachable_on_static_graph() {
    let g = utils_tests::get_acyclic_graph();
    assert!(g.is_reachable(0, 3).unwrap());
    assert!(!g.is_reachable(3, 0).unwrap());
}

#[test]
fn test_is_reachable_invalid_node() {
    let g = utils_tests::get_acyclic_graph();
    assert_eq!(g.is_reachable(0, 99), Ok(false));
    assert_eq!(g.is_reachable(99, 0), Ok(false));
}

#[test]
fn test_shortest_path_len_on_static_graph() {
    let g = utils_tests::get_acyclic_graph();
    assert_eq!(g.shortest_path_len(0, 3).unwrap(), Some(4));
    assert_eq!(g.shortest_path_len(3, 0).unwrap(), None);
}

#[test]
fn test_shortest_path_len_is_one() {
    let g = utils_tests::get_acyclic_graph();
    assert_eq!(g.shortest_path_len(0, 0), Ok(Some(1)));
}

#[test]
fn test_shortest_path_on_dynamic_graph() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    g.add_node(1).unwrap();
    assert!(matches!(
        g.shortest_path(0, 1),
        Err(GraphError::GraphNotFrozen)
    ));
}

#[test]
fn test_shortest_path_is_one() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    g.freeze();

    assert_eq!(g.shortest_path(0, 0), Ok(Some(vec![0])));
}

#[test]
fn test_shortest_path_on_static_graph() {
    let g = utils_tests::get_acyclic_graph();
    assert_eq!(g.shortest_path(0, 3).unwrap(), Some(vec![0, 1, 2, 3]));
    assert_eq!(g.shortest_path(3, 0).unwrap(), None);
}

#[test]
fn test_shortest_weighted_path_on_static_graph() {
    let mut g = UltraGraphWeighted::new();
    g.add_node(0).unwrap();
    g.add_node(1).unwrap();
    g.add_node(2).unwrap();
    g.add_node(3).unwrap();
    g.add_node(4).unwrap();
    g.add_edge(0, 1, 1).unwrap();
    g.add_edge(0, 2, 4).unwrap();
    g.add_edge(1, 2, 2).unwrap();
    g.add_edge(1, 3, 5).unwrap();
    g.add_edge(2, 3, 1).unwrap();
    g.add_edge(3, 4, 1).unwrap();

    assert_eq!(
        g.shortest_weighted_path(0, 4),
        Err(GraphError::GraphNotFrozen)
    );

    // Freeze the graph to enable all algos.
    g.freeze();

    // Path 0 -> 1 -> 2 -> 3 -> 4, weight 1 + 2 + 1 + 1 = 5
    let result = g.shortest_weighted_path(0, 4).unwrap().unwrap();
    assert_eq!(result.0, vec![0, 1, 2, 3, 4]);
    assert_eq!(result.1, 5);

    // Path 0 -> 1 -> 2 -> 3, weight 1 + 2 + 1 = 4
    let result = g.shortest_weighted_path(0, 3).unwrap().unwrap();
    assert_eq!(result.0, vec![0, 1, 2, 3]);
    assert_eq!(result.1, 4);

    // Path 1 -> 2 -> 3, weight 2 + 1 = 3
    let result = g.shortest_weighted_path(1, 3).unwrap().unwrap();
    assert_eq!(result.0, vec![1, 2, 3]);
    assert_eq!(result.1, 3);

    // No path from 4 to 0
    assert!(g.shortest_weighted_path(4, 0).unwrap().is_none());

    // Invalid nodes
    assert!(g.shortest_weighted_path(0, 99).unwrap().is_none());
    assert!(g.shortest_weighted_path(99, 0).unwrap().is_none());

    // Start and stop are the same
    let result = g.shortest_weighted_path(0, 0).unwrap().unwrap();
    assert_eq!(result.0, vec![0]);
    assert_eq!(result.1, 0);
}

/// Row H: a position past the table at either end of a path query reads as absent and never
/// indexes a per-position array.
#[test]
fn test_path_queries_with_a_never_issued_position_answer_none() {
    let mut g = UltraGraph::new();
    for payload in 0..3 {
        g.add_node(payload).unwrap();
    }
    g.add_edge(0, 1, ()).unwrap();
    g.add_edge(1, 2, ()).unwrap();
    g.freeze();

    for (start, stop) in [(99, 0), (0, 99), (99, 99)] {
        assert_eq!(g.shortest_path(start, stop).unwrap(), None);
        assert_eq!(g.shortest_path_len(start, stop).unwrap(), None);
        assert!(!g.is_reachable(start, stop).unwrap());
    }
}

/// Dijkstra relaxes a neighbour only on a strict improvement. A zero-weight self-loop and a
/// zero-weight cycle re-enqueue a node forever under a non-strict relaxation, so this pins
/// termination as well as the path.
#[test]
fn test_shortest_weighted_path_terminates_on_zero_weight_loops() {
    let mut g: UltraGraphWeighted<u8, u64> = UltraGraphWeighted::new();
    for payload in 0..3 {
        g.add_node(payload).unwrap();
    }
    g.add_edge(0, 1, 0).unwrap();
    g.add_edge(1, 1, 0).unwrap();
    g.add_edge(1, 2, 3).unwrap();
    g.freeze();

    // The only path 0 -> 1 -> 2 weighs 0 + 3 = 3; the self-loop 1 -> 1 adds 0 and is never taken.
    assert_eq!(
        g.shortest_weighted_path(0, 2).unwrap(),
        Some((vec![0, 1, 2], 3))
    );

    let mut g: UltraGraphWeighted<u8, u64> = UltraGraphWeighted::new();
    for payload in 0..3 {
        g.add_node(payload).unwrap();
    }
    g.add_edge(0, 1, 0).unwrap();
    g.add_edge(1, 0, 0).unwrap();
    g.add_edge(1, 2, 5).unwrap();
    g.freeze();

    // The cycle 0 -> 1 -> 0 weighs 0; the path 0 -> 1 -> 2 weighs 0 + 5 = 5.
    assert_eq!(
        g.shortest_weighted_path(0, 2).unwrap(),
        Some((vec![0, 1, 2], 5))
    );
}

fn frozen_weighted<W: Clone + Default + EdgeKey>(
    nodes: usize,
    edges: &[(usize, usize, W)],
) -> UltraGraphWeighted<usize, W> {
    let mut g = UltraGraphWeighted::new();
    for position in 0..nodes {
        g.add_node(position).unwrap();
    }
    for (a, b, weight) in edges {
        g.add_edge(*a, *b, weight.clone()).unwrap();
    }
    g.freeze();
    g
}

const NEGATIVE: GraphError =
    GraphError::AlgorithmError("shortest_weighted_path requires non-negative weights");

/// The direct edge 0 -> 2 weighs 1 and the detour over node 1 weighs 5 - 10 = -5. Node 2 is
/// settled at 1 before the negative edge is met, so the query must refuse rather than answer 1.
#[test]
fn test_shortest_weighted_path_refuses_a_negative_edge() {
    let g = frozen_weighted(3, &[(0, 2, 1), (0, 1, 5), (1, 2, -10)]);
    assert_eq!(g.shortest_weighted_path(0, 2), Err(NEGATIVE));

    // The projection runs the same body; without the negative edge it answers.
    let all = g
        .project((|_: &usize| true, |_: &i32| true), ParallelEdges::Merge)
        .unwrap();
    assert_eq!(all.shortest_weighted_path(0, 2), Err(NEGATIVE));
    let non_negative = g
        .project((|_: &usize| true, |w: &i32| *w >= 0), ParallelEdges::Merge)
        .unwrap();
    assert_eq!(
        non_negative.shortest_weighted_path(0, 2),
        Ok(Some((vec![0, 2], 1)))
    );
}

/// A negative cycle has no shortest path. It is refused from every node that reaches it, also
/// when start and stop coincide or the stop is out of reach.
#[test]
fn test_shortest_weighted_path_refuses_a_negative_cycle() {
    let g = frozen_weighted(4, &[(0, 1, 1), (1, 2, 1), (2, 1, -3), (2, 3, 1)]);
    for (start, stop) in [(0, 3), (0, 0), (1, 0), (2, 2)] {
        assert_eq!(
            g.shortest_weighted_path(start, stop),
            Err(NEGATIVE),
            "{start} to {stop}"
        );
    }
}

/// A negative edge the start does not reach cannot change the answer.
#[test]
fn test_shortest_weighted_path_ignores_a_negative_edge_out_of_reach() {
    let g = frozen_weighted(4, &[(0, 1, 2), (2, 0, -4), (2, 3, -1)]);
    assert_eq!(g.shortest_weighted_path(0, 1), Ok(Some((vec![0, 1], 2))));
    assert_eq!(g.shortest_weighted_path(0, 3), Ok(None));
}

/// A weight whose sum wraps around, as `u8` does in a release build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Wrapping(u8);

impl EdgeKey for Wrapping {
    type Key = ();

    fn edge_key(&self) -> Self::Key {}
}

impl Add for Wrapping {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0.wrapping_add(rhs.0))
    }
}

#[test]
fn test_shortest_weighted_path_refuses_a_length_that_wraps_around() {
    // 200 + 55 = 255 fits in a `u8`.
    let g = frozen_weighted(3, &[(0, 1, Wrapping(200)), (1, 2, Wrapping(55))]);
    assert_eq!(
        g.shortest_weighted_path(0, 2),
        Ok(Some((vec![0, 1, 2], Wrapping(255))))
    );
    // 200 + 56 = 256 wraps to 0.
    let g = frozen_weighted(3, &[(0, 1, Wrapping(200)), (1, 2, Wrapping(56))]);
    assert_eq!(
        g.shortest_weighted_path(0, 2),
        Err(GraphError::AlgorithmError(
            "the path length overflows the weight type"
        ))
    );
}
