/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use ultragraph::*;

#[test]
fn test_new() {
    let g: UltraGraph<i32> = UltraGraph::new();
    assert!(g.is_empty());
    assert!(!g.is_frozen());
    assert_eq!(g.number_nodes(), 0);
    assert_eq!(g.number_edges(), 0);
}

#[test]
fn test_with_capacity() {
    let g: UltraGraph<i32> = UltraGraph::with_capacity(10, Some(20));
    assert!(g.is_empty());
    assert!(!g.is_frozen());
    assert_eq!(g.number_nodes(), 0);
    assert_eq!(g.number_edges(), 0);
    // Note: Capacity itself is not exposed in the public API,
    // so we just check that the graph is created correctly.
}

#[test]
fn test_with_capacity_nodes_only() {
    let g: UltraGraph<i32> = UltraGraph::with_capacity(10, None);
    assert!(g.is_empty());
    assert!(!g.is_frozen());
    assert_eq!(g.number_nodes(), 0);
    assert_eq!(g.number_edges(), 0);
}

/// A `CsmGraph` made with a capacity has the state of one made by `new`: no node, no edge and
/// the one offset of an empty CSR table. `Debug` prints every field and no capacity.
#[test]
fn test_csm_graph_with_capacity_equals_new() {
    let with_capacity: CsmGraph<i32, ()> = CsmGraph::with_capacity(10);
    let empty = format!("{:?}", CsmGraph::<i32, ()>::new());
    assert_eq!(format!("{with_capacity:?}"), empty);
    assert_eq!(empty.matches("offsets: [0]").count(), 2);

    assert!(with_capacity.is_empty());
    assert_eq!(with_capacity.number_edges(), 0);
    assert_eq!(with_capacity.topological_sort(), Ok(Some(vec![])));
    assert_eq!(with_capacity.unfreeze().add_node(7), Ok(0));
}
