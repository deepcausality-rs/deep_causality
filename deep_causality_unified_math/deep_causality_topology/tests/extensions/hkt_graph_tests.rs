/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CoMonad, Functor};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::utils_tests::graph_cases;
use deep_causality_topology::{Graph, GraphTopology, GraphWitness};

#[test]
fn test_graph_functor() {
    let data = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let graph = Graph::new(3, data, 0).unwrap();

    let mapped_graph = GraphWitness::fmap(graph, |x| x * 2);

    assert_eq!(mapped_graph.data().as_slice(), &[2, 4, 6]);
}

#[test]
fn test_graph_extract() {
    let data = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    let graph = Graph::new(3, data, 2).unwrap(); // Cursor at 2

    let val = GraphWitness::extract(&graph);
    assert_eq!(val, 30);
}

#[test]
fn test_graph_extend() {
    let data = CausalTensor::new(vec![1, 1, 1], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();
    // Add edges: 0-1, 1-2
    graph.add_edge(0, 1).unwrap();
    graph.add_edge(1, 2).unwrap();

    // Extend: sum of neighbor values (using extract on neighbors would be complex here,
    // so let's just use the graph structure available in the view)
    let extended_graph = GraphWitness::extend(&graph, |w: &Graph<i32>| {
        let current_idx = w.cursor();
        let neighbors = w.neighbors(current_idx).unwrap();
        let mut sum = 0;
        for &n in neighbors {
            // In a real scenario, we might navigate to neighbor and extract,
            // but here we just access data directly for simplicity of test
            sum += w.data().as_slice()[n];
        }
        sum
    });

    // Node 0: neighbors [1] -> val 1
    // Node 1: neighbors [0, 2] -> val 1 + 1 = 2
    // Node 2: neighbors [1] -> val 1
    assert_eq!(extended_graph.data().as_slice(), &[1, 2, 1]);
}

// ---------------------------------------------------------------------------------------------
// The laws at every focus, with arrows that read the neighbourhood
// ---------------------------------------------------------------------------------------------

/// Node 1 joined to 0 and 2, node 3 isolated.
fn focused(focus: usize) -> Graph<i32> {
    let data = CausalTensor::new(vec![2, 7, 11, 17], vec![4]).unwrap();
    let mut g = Graph::new(4, data, focus).unwrap();
    g.add_edge(0, 1).unwrap();
    g.add_edge(1, 2).unwrap();
    g
}

/// The focused payload and a position-weighted sum over the neighbours, so an arrow notices a
/// dropped edge, a moved focus and a reordered payload.
fn weigh(w: &Graph<i32>) -> i32 {
    let here = w.cursor();
    let data = w.data().as_slice();
    let around = w.get_neighbors(here).expect("the focus is a node");
    3 * data[here]
        + around
            .iter()
            .map(|&n| (n as i32 + 1) * data[n])
            .sum::<i32>()
}

fn shift(w: &Graph<i32>) -> i32 {
    let here = w.cursor();
    let data = w.data().as_slice();
    let around = w.get_neighbors(here).expect("the focus is a node");
    data[here] - 7 * around.iter().map(|&n| data[n]).sum::<i32>() + here as i32
}

#[test]
fn comonad_laws_hold_at_every_focus() {
    for focus in 0..4 {
        let w = focused(focus);
        assert_eq!(
            GraphWitness::extend(&w, GraphWitness::extract),
            w,
            "extend(extract) = id at {focus}"
        );
        let extended = GraphWitness::extend(&w, weigh);
        assert_eq!(GraphWitness::extract(&extended), weigh(&w));
        assert_eq!(
            GraphWitness::extend(&extended, shift),
            GraphWitness::extend(&w, |v| shift(&GraphWitness::extend(v, weigh))),
            "associativity at {focus}"
        );
    }
}

#[test]
fn functor_laws_hold_and_the_structure_is_untouched() {
    for focus in 0..4 {
        let w = focused(focus);
        assert_eq!(
            GraphWitness::fmap(w.clone(), |x| x),
            w,
            "identity at {focus}"
        );
        let two_steps = GraphWitness::fmap(GraphWitness::fmap(w.clone(), |x| x + 3), |x| x * 5);
        let one_step = GraphWitness::fmap(w.clone(), |x| (x + 3) * 5);
        assert_eq!(two_steps, one_step, "composition at {focus}");
        assert_eq!(one_step.data().as_slice(), &[25, 50, 70, 100]);
        assert_eq!(one_step.cursor(), focus);
    }
}

#[test]
fn comonad_identities_hold_for_every_generated_graph() {
    for case in graph_cases(0x6A2F) {
        let w = &case.value;
        let rebuilt = GraphWitness::extend(w, |v: &Graph<f64>| GraphWitness::extract(v));
        assert_eq!(&rebuilt, w, "{}", case.label);

        let degree = |v: &Graph<f64>| v.neighbors(v.cursor()).expect("a legal focus").len();
        let degrees = GraphWitness::extend(w, degree);
        assert_eq!(GraphWitness::extract(&degrees), degree(w), "{}", case.label);
        // Handshake lemma: the degrees sum to twice the edge count.
        let total: usize = degrees.data().as_slice().iter().sum();
        assert_eq!(total, 2 * w.num_edges(), "{}", case.label);
    }
}
