/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use ultragraph::utils::utils_tests;
use ultragraph::{
    GraphError, GraphMut, TopologicalGraphAlgorithms, UltraGraph, UltraGraphContainer,
};

#[test]
fn test_find_cycle_on_dynamic_graph() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    assert!(matches!(g.find_cycle(), Err(GraphError::GraphNotFrozen)));
}

#[test]
fn test_find_cycle_on_empty_graph() {
    let mut g: UltraGraphContainer<u64, ()> = UltraGraph::new();
    g.freeze();
    assert!(matches!(g.find_cycle(), Ok(None)));
}

#[test]
fn test_find_cycle_on_cyclic_graph() {
    let g = utils_tests::get_cyclic_graph();
    // The fixture's one cycle is 0 -> 1 -> 2 -> 0; node 3 hangs off it.
    assert_eq!(g.find_cycle(), Ok(Some(vec![0, 1, 2, 0])));
}

#[test]
fn test_find_cycle_on_acyclic_graph() {
    let g = utils_tests::get_acyclic_graph();
    assert!(g.find_cycle().unwrap().is_none());
}

#[test]
fn test_has_cycle_on_dynamic_graph() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    assert!(matches!(g.has_cycle(), Err(GraphError::GraphNotFrozen)));
}

#[test]
fn test_has_cycle_on_cyclic_graph() {
    let g = utils_tests::get_cyclic_graph();
    assert!(g.has_cycle().unwrap());
}

#[test]
fn test_has_cycle_on_acyclic_graph() {
    let g = utils_tests::get_acyclic_graph();
    assert!(!g.has_cycle().unwrap());
}

#[test]
fn test_topological_sort_on_dynamic_graph() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    assert!(matches!(
        g.topological_sort(),
        Err(GraphError::GraphNotFrozen)
    ));
}

#[test]
fn test_topological_sort_on_cyclic_graph() {
    let g = utils_tests::get_cyclic_graph();
    assert!(g.topological_sort().unwrap().is_none());
}

#[test]
fn test_topological_sort_on_acyclic_graph() {
    let g = utils_tests::get_acyclic_graph();
    let sorted = g.topological_sort().unwrap().unwrap();
    assert_eq!(sorted, vec![0, 1, 2, 3]);
}

#[test]
fn test_topological_sort_on_empty_graph() {
    let mut g: UltraGraphContainer<u64, ()> = UltraGraph::new();
    g.freeze();
    assert_eq!(g.topological_sort(), Ok(Some(Vec::new())));
}

/// A self-loop is the closed walk `[n, n]`, also on a node that was reached from another one.
#[test]
fn test_find_cycle_on_a_self_loop() {
    for start in [0, 1] {
        let mut g = UltraGraph::new();
        g.add_node(0).unwrap();
        g.add_node(1).unwrap();
        g.add_edge(0, 1, ()).unwrap();
        g.add_edge(start, start, ()).unwrap();
        g.freeze();
        assert_eq!(g.find_cycle(), Ok(Some(vec![start, start])));
    }
}
