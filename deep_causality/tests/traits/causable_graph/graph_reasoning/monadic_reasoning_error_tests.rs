/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! What a graph evaluation carries when it cannot run: the incoming log and state survive every
//! error, and an error that is already present on the incoming effect is the one returned. The
//! stateless and the stateful forms agree.

use deep_causality::{
    CausableGraph, CausalEffect, CausalityError, CausalityErrorEnum, Causaloid, CausaloidGraph,
    EffectLog, MonadicCausableGraphReasoning, PropagatingEffect, PropagatingProcess,
    StatefulMonadicCausableGraphReasoning,
};
use deep_causality_haft::LogAddEntry;

type Graph = CausaloidGraph<Causaloid<f64, f64, u64, ()>>;
type Process = PropagatingProcess<f64, u64, ()>;

fn add_one(x: f64) -> PropagatingEffect<f64> {
    PropagatingEffect::from_value(x + 1.0)
}

/// Causaloids 0, 1 and 2 with the given edges.
fn graph(edges: &[(usize, usize)], frozen: bool) -> Graph {
    let mut g = CausaloidGraph::new(0);
    for id in 0..3 {
        g.add_causaloid(Causaloid::new(id, add_one, "node"))
            .expect("the graph is dynamic");
    }
    for (a, b) in edges {
        g.add_edge(*a, *b).expect("both nodes exist");
    }
    if frozen {
        g.freeze();
    }
    g
}

fn upstream_log() -> EffectLog {
    let mut log = EffectLog::new();
    log.add_entry("upstream");
    log
}

/// The three evaluations of `start` (to `stop` for the path), stateless then stateful.
fn evaluate_all(
    g: &Graph,
    start: usize,
    stop: usize,
    outcome: Result<CausalEffect<f64>, CausalityError>,
) -> ([PropagatingEffect<f64>; 3], [Process; 3]) {
    let effect = PropagatingEffect::new(outcome.clone(), (), None, upstream_log());
    let process = PropagatingProcess::new(outcome, 7, None, upstream_log());
    (
        [
            g.evaluate_single_cause(start, &effect),
            g.evaluate_subgraph_from_cause(start, &effect),
            g.evaluate_shortest_path_between_causes(start, stop, &effect),
        ],
        [
            g.evaluate_single_cause_stateful(start, &process),
            g.evaluate_subgraph_from_cause_stateful(start, &process),
            g.evaluate_shortest_path_between_causes_stateful(start, stop, &process),
        ],
    )
}

fn check_stateless(out: &PropagatingEffect<f64>, expected: &CausalityError) {
    assert_eq!(out.error(), Some(expected));
    assert!(out.logs().messages().eq(["upstream"]), "{:?}", out.logs());
}

fn check_stateful(out: &Process, expected: &CausalityError) {
    assert_eq!(out.error(), Some(expected));
    assert!(out.logs().messages().eq(["upstream"]), "{:?}", out.logs());
    assert_eq!(*out.state(), 7);
}

#[test]
fn test_dynamic_graph_keeps_the_incoming_log() {
    let g = graph(&[(0, 1)], false);
    let (stateless, stateful) = evaluate_all(&g, 0, 1, Ok(CausalEffect::value(1.0)));
    let expected = CausalityError::GraphNotFrozen();
    stateless.iter().for_each(|o| check_stateless(o, &expected));
    stateful.iter().for_each(|o| check_stateful(o, &expected));
}

#[test]
fn test_missing_start_keeps_the_incoming_log() {
    let g = graph(&[(0, 1)], true);
    let (stateless, stateful) = evaluate_all(&g, 99, 99, Ok(CausalEffect::value(1.0)));
    let expected = CausalityError::CausaloidNotFound(99);
    stateless.iter().for_each(|o| check_stateless(o, &expected));
    stateful.iter().for_each(|o| check_stateful(o, &expected));
}

#[test]
fn test_cycle_keeps_the_incoming_log() {
    let g = graph(&[(0, 1), (1, 0)], true);
    let (stateless, stateful) = evaluate_all(&g, 0, 1, Ok(CausalEffect::value(1.0)));
    let expected = CausalityError::GraphContainsCycle();
    check_stateless(&stateless[1], &expected);
    check_stateful(&stateful[1], &expected);
}

#[test]
fn test_missing_path_keeps_the_incoming_log() {
    let g = graph(&[(0, 1)], true);
    let (stateless, stateful) = evaluate_all(&g, 0, 2, Ok(CausalEffect::value(1.0)));
    let error = stateless[2].error().expect("no edge leads to causaloid 2");
    assert!(
        matches!(&error.0, CausalityErrorEnum::GraphError(m) if m.contains("No path found")),
        "{error:?}"
    );
    check_stateless(&stateless[2], error);
    check_stateful(&stateful[2], error);
}

/// The graph is dynamic and the start index is missing, yet the error that arrived first is the
/// one reported.
#[test]
fn test_incoming_error_wins() {
    let incoming = CausalityError::MaxStepsExceeded();
    for g in [graph(&[], false), graph(&[(0, 1)], true)] {
        let (stateless, stateful) = evaluate_all(&g, 99, 1, Err(incoming.clone()));
        stateless.iter().for_each(|o| check_stateless(o, &incoming));
        stateful.iter().for_each(|o| check_stateful(o, &incoming));
    }
}
