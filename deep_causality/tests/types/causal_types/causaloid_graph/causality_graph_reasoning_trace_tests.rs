/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Which causaloids an evaluation runs, in which order, and what reaches the caller when one of
//! them fails or relays. Every causaloid applies its own arithmetic, so a skipped, repeated or
//! reordered causaloid changes the value.

use deep_causality::*;

type Graph = CausaloidGraph<Causaloid<f64, f64, u64, ()>>;

fn add_one(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x + 1.0)
}
fn double(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x * 2.0)
}
fn add_ten(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x + 10.0)
}
fn square(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x * x)
}
fn fail(_: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_error(CausalityError::MaxStepsExceeded())
}
fn relay_to_3(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::relay_to(3, CausalEffect::value(x + 0.5))
}

fn graph(functions: &[fn(f64) -> PropagatingEffect<f64>], edges: &[(usize, usize)]) -> Graph {
    let mut g = CausaloidGraph::new(0);
    for (id, f) in functions.iter().enumerate() {
        g.add_causaloid(Causaloid::new(id as u64, *f, "node"))
            .expect("the graph is dynamic");
    }
    for (a, b) in edges {
        g.add_edge(*a, *b).expect("both nodes exist");
    }
    g.freeze();
    g
}

/// The causaloids that received an effect, in log order.
fn visited(logs: &EffectLog) -> Vec<&str> {
    logs.messages()
        .filter_map(|m| m.strip_suffix(')')?.split_once(": Incoming effect: Value("))
        .map(|(causaloid, _)| causaloid.trim_start_matches("Causaloid "))
        .collect()
}

fn process(x: f64) -> PropagatingProcess<f64, u64, ()> {
    PropagatingProcess::new(Ok(CausalEffect::value(x)), 7, None, EffectLog::new())
}

/// 0 -> 1 -> 2 -> 4 and 0 -> 3 -> 4. The short route from 3 gives ((3 + 1)^2) * 2 = 32.
#[test]
fn test_shortest_path_runs_the_causaloids_on_the_path_only() {
    let g = graph(
        &[add_one, add_ten, add_ten, square, double],
        &[(0, 1), (1, 2), (2, 4), (0, 3), (3, 4)],
    );

    let effect = g.evaluate_shortest_path_between_causes(0, 4, &PropagatingEffect::from_value(3.0));
    assert_eq!(effect.value(), Some(&32.0));
    assert_eq!(visited(effect.logs()), ["0", "3", "4"]);

    let effect = g.evaluate_shortest_path_between_causes_stateful(0, 4, &process(3.0));
    assert_eq!(effect.value(), Some(&32.0));
    assert_eq!(visited(effect.logs()), ["0", "3", "4"]);
    assert_eq!(*effect.state(), 7);
}

#[test]
fn test_shortest_path_of_one_causaloid_runs_it_once() {
    let g = graph(&[add_one, double, square], &[(0, 1), (1, 2)]);

    let effect = g.evaluate_shortest_path_between_causes(1, 1, &PropagatingEffect::from_value(3.0));
    assert_eq!(effect.value(), Some(&6.0));
    assert_eq!(visited(effect.logs()), ["1"]);

    let effect = g.evaluate_shortest_path_between_causes_stateful(1, 1, &process(3.0));
    assert_eq!(effect.value(), Some(&6.0));
    assert_eq!(visited(effect.logs()), ["1"]);
}

/// The error of causaloid 1 comes back with the log up to it. Causaloid 2 does not run.
#[test]
fn test_failure_stops_the_evaluation_and_keeps_the_log() {
    let g = graph(&[add_one, fail, square], &[(0, 1), (1, 2)]);
    let start = PropagatingEffect::from_value(3.0);
    let expected = CausalityError::MaxStepsExceeded();

    for effect in [
        g.evaluate_shortest_path_between_causes(0, 2, &start),
        g.evaluate_subgraph_from_cause(0, &start),
    ] {
        assert_eq!(effect.error(), Some(&expected));
        assert_eq!(visited(effect.logs()), ["0", "1"]);
    }
    for effect in [
        g.evaluate_shortest_path_between_causes_stateful(0, 2, &process(3.0)),
        g.evaluate_subgraph_from_cause_stateful(0, &process(3.0)),
    ] {
        assert_eq!(effect.error(), Some(&expected));
        assert_eq!(visited(effect.logs()), ["0", "1"]);
        assert_eq!(*effect.state(), 7);
    }
}

/// Causaloid 1 relays to 3. A path walk hands the command to its caller. A subgraph evaluation
/// carries it out: 3 receives (3 + 1) + 0.5 = 4.5, and 4, its child, returns 4.5^2 * 2 = 40.5.
/// Causaloid 2, the child of the relaying causaloid, runs in neither.
#[test]
fn test_relay_ends_a_path_walk_and_redirects_a_subgraph_evaluation() {
    let g = graph(
        &[add_one, relay_to_3, add_ten, square, double],
        &[(0, 1), (1, 2), (3, 4)],
    );
    let start = PropagatingEffect::from_value(3.0);

    let effect = g.evaluate_shortest_path_between_causes(0, 2, &start);
    assert_eq!(effect.command_target(), Some(3));
    assert_eq!(visited(effect.logs()), ["0", "1"]);
    let effect = g.evaluate_shortest_path_between_causes_stateful(0, 2, &process(3.0));
    assert_eq!(effect.command_target(), Some(3));
    assert_eq!(visited(effect.logs()), ["0", "1"]);

    let effect = g.evaluate_subgraph_from_cause(0, &start);
    assert_eq!(effect.value(), Some(&40.5));
    assert_eq!(visited(effect.logs()), ["0", "1", "3", "4"]);
    let effect = g.evaluate_subgraph_from_cause_stateful(0, &process(3.0));
    assert_eq!(effect.value(), Some(&40.5));
    assert_eq!(visited(effect.logs()), ["0", "1", "3", "4"]);
    assert_eq!(*effect.state(), 7);
}

/// A subgraph evaluation runs the descendants of its start. Causaloid 3 has the parents 1 and 2.
/// From 1 only the parent 1 has fired, so its effect passes through: (3 * 2)^2 = 36.
/// From 0 both have fired and the larger value enters: 1 gives 8, 2 gives 14, so 14^2 = 196.
#[test]
fn test_subgraph_joins_the_parents_that_fired() {
    let g = graph(
        &[add_one, double, add_ten, square],
        &[(0, 1), (0, 2), (1, 3), (2, 3)],
    );

    let effect = g.evaluate_subgraph_from_cause(1, &PropagatingEffect::from_value(3.0));
    assert_eq!(effect.value(), Some(&36.0));
    assert_eq!(visited(effect.logs()), ["1", "3"]);

    let effect = g.evaluate_subgraph_from_cause(0, &PropagatingEffect::from_value(3.0));
    assert_eq!(effect.value(), Some(&196.0));
    assert_eq!(visited(effect.logs()), ["0", "1", "0", "2", "3"]);
}

/// The join has a lower index than both of its parents: 0 -> 2 -> 1 and 0 -> 3 -> 1. It waits for
/// both. From 3 come 4, then 8 by causaloid 2 and 14 by causaloid 3, and 14^2 = 196.
#[test]
fn test_join_waits_for_parents_of_higher_index() {
    let g = graph(
        &[add_one, square, double, add_ten],
        &[(0, 2), (0, 3), (2, 1), (3, 1)],
    );

    let effect = g.evaluate_subgraph_from_cause(0, &PropagatingEffect::from_value(3.0));
    assert_eq!(effect.value(), Some(&196.0));
    assert_eq!(visited(effect.logs()), ["0", "2", "0", "3", "1"]);
}

/// The stateful evaluation refuses a join of two fired parents, and reaches it only after both
/// have run, whatever its index.
#[test]
fn test_stateful_join_is_refused_after_both_parents_ran() {
    for edges in [
        [(0, 1), (0, 2), (1, 3), (2, 3)],
        [(0, 2), (0, 3), (2, 1), (3, 1)],
    ] {
        let g = graph(&[add_one, double, add_ten, square], &edges);
        let effect = g.evaluate_subgraph_from_cause_stateful(0, &process(3.0));
        assert!(effect.is_err(), "{edges:?}");
        assert_eq!(effect.value(), None);
    }
}
