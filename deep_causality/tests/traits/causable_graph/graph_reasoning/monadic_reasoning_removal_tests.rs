/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Reasoning over a graph frozen after a removal, and over parallel edges.
//!
//! The freeze moves every causaloid above a removed one down. The indices read from the frozen
//! graph evaluate correctly, and no index obtained before the freeze reads out of bounds: it names
//! the causaloid now at that index, or it is `CausaloidNotFound`.

use deep_causality::{
    CausableGraph, CausalEffect, CausalityError, Causaloid, CausaloidGraph, LambdaEdges,
    MonadicCausableGraphReasoning, PropagatingEffect, StatefulMonadicCausableGraphReasoning,
};

fn add_one(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x + 1.0)
}
fn times_hundred(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x * 100.0)
}
fn double(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x * 2.0)
}
fn add_ten(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x + 10.0)
}
fn relay_to_two(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::relay_to(2, CausalEffect::value(x))
}
fn negate_lambda(v: f64) -> f64 {
    -v
}

type Graph = CausaloidGraph<Causaloid<f64, f64, (), ()>>;
type Cause = fn(f64) -> PropagatingEffect<f64>;

/// Causaloids with ids 0, 1, 2, … in the order of `causes`, and the given edges; dynamic.
fn graph(causes: &[Cause], edges: &[(usize, usize)]) -> Graph {
    let mut g = CausaloidGraph::new(0);
    for (id, cause) in causes.iter().enumerate() {
        let index = g
            .add_causaloid(Causaloid::new(id as u64, *cause, "c"))
            .unwrap();
        assert_eq!(index, id);
    }
    for &(a, b) in edges {
        g.add_edge(a, b).unwrap();
    }
    g
}

/// 0 (`+1`) → 1 (`×100`) → 2 (`×2`) → 3 (`+10`) with 0 → 2 added and 1 removed; frozen. The live
/// causaloids 0, 2 and 3 sit at 0, 1 and 2.
fn chain_with_removed_middle() -> Graph {
    let mut g = graph(
        &[add_one, times_hundred, double, add_ten],
        &[(0, 1), (1, 2), (2, 3), (0, 2)],
    );
    g.remove_causaloid(1).unwrap();
    g.freeze();
    g
}

fn ids(g: &Graph) -> Vec<Option<u64>> {
    (0..4).map(|i| g.get_causaloid(i).map(|c| c.id())).collect()
}

#[test]
fn test_the_freeze_moves_the_causaloids_above_a_removed_one_down() {
    let mut g = chain_with_removed_middle();
    assert_eq!(ids(&g), [Some(0), Some(2), Some(3), None]);
    g.unfreeze();
    assert_eq!(ids(&g), [Some(0), Some(2), Some(3), None]);
}

#[test]
fn test_evaluation_covers_every_causaloid_after_a_removal() {
    // (3 + 1) · 2 + 10 = 18. The removed causaloid would have multiplied by 100.
    let g = chain_with_removed_middle();
    let effect = PropagatingEffect::from_value(3.0);
    let whole = g.evaluate_subgraph_from_cause(0, &effect);
    assert_eq!(whole.value(), Some(&18.0), "{:?}", whole.error());
    let path = g.evaluate_shortest_path_between_causes(0, 2, &effect);
    assert_eq!(path.value(), Some(&18.0), "{:?}", path.error());
}

#[test]
fn test_an_index_from_before_the_freeze_names_another_causaloid_or_none() {
    let g = chain_with_removed_middle();
    let effect = PropagatingEffect::from_value(3.0);

    // Causaloid 3 sat at 3 and sits at 2: the old index holds none, on every entry point.
    let absent = Some(&CausalityError::CausaloidNotFound(3));
    let lambdas = LambdaEdges::new();
    assert_eq!(g.evaluate_single_cause(3, &effect).error(), absent);
    assert_eq!(g.evaluate_subgraph_from_cause(3, &effect).error(), absent);
    assert_eq!(
        g.evaluate_subgraph_from_cause_with_lambda_edges(3, &effect, &lambdas)
            .error(),
        absent
    );
    assert!(
        g.evaluate_shortest_path_between_causes(0, 3, &effect)
            .is_err()
    );
    assert!(
        g.evaluate_shortest_path_between_causes(3, 0, &effect)
            .is_err()
    );
    assert_eq!(g.evaluate_single_cause_stateful(3, &effect).error(), absent);
    assert_eq!(
        g.evaluate_subgraph_from_cause_stateful(3, &effect).error(),
        absent
    );

    // Causaloid 2 (`×2`) sat at 2, where causaloid 3 (`+10`) sits now: 3 + 10, not 3 · 2.
    let moved = g.evaluate_single_cause(2, &effect);
    assert_eq!(moved.value(), Some(&13.0));
}

#[test]
fn test_a_relay_target_from_before_the_freeze_past_the_end_is_not_found() {
    // 0 relays to index 2, the causaloid `×2`. With 1 removed the frozen graph holds indices 0
    // and 1 only.
    let mut g = graph(&[relay_to_two, add_one, double], &[(0, 1), (0, 2)]);
    let effect = PropagatingEffect::from_value(3.0);
    g.freeze();
    assert_eq!(
        g.evaluate_subgraph_from_cause(0, &effect).value(),
        Some(&6.0)
    );
    g.unfreeze();
    g.remove_causaloid(1).unwrap();
    g.freeze();
    let res = g.evaluate_subgraph_from_cause(0, &effect);
    assert!(res.is_err(), "got {:?}", res.value());
}

#[test]
fn test_edge_decorations_apply_by_the_indices_of_the_frozen_graph() {
    // The edge from causaloid 2 to causaloid 3 is 1 → 2 after the freeze: -(4 · 2) + 10 = 2.
    let g = chain_with_removed_middle();
    let effect = PropagatingEffect::from_value(3.0);
    let current = LambdaEdges::new().with_lambda(1, 2, negate_lambda);
    let res = g.evaluate_subgraph_from_cause_with_lambda_edges(0, &effect, &current);
    assert_eq!(res.value(), Some(&2.0), "{:?}", res.error());
}

#[test]
fn test_a_parallel_edge_fires_its_target_once() {
    // 0 → 1 twice, 1 → 2: (3 + 1) · 2 + 10 = 18, as with one edge.
    let mut g = graph(&[add_one, double, add_ten], &[(0, 1), (0, 1), (1, 2)]);
    g.freeze();
    assert_eq!(g.number_edges(), 3);
    let effect = PropagatingEffect::from_value(3.0);
    let res = g.evaluate_subgraph_from_cause(0, &effect);
    assert_eq!(res.value(), Some(&18.0), "{:?}", res.error());
    let res = g.evaluate_subgraph_from_cause_stateful(0, &effect);
    assert_eq!(res.value(), Some(&18.0), "{:?}", res.error());
}
