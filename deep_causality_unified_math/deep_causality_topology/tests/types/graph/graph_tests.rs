/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Graph, GraphTopology, TopologyError, TopologyErrorEnum};

/// Helper to create a simple graph
fn create_simple_graph() -> Graph<f64> {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    Graph::new(3, data, 0).unwrap()
}

#[test]
fn test_graph_new_success() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let graph = Graph::new(3, data, 0);
    assert!(graph.is_ok());
    let g = graph.unwrap();
    assert_eq!(g.num_vertices(), 3);
    assert_eq!(g.num_edges(), 0);
}

#[test]
fn test_graph_new_zero_vertices() {
    let data = CausalTensor::new(vec![], vec![0]).unwrap();
    let result = Graph::<f64>::new(0, data, 0);
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::InvalidInput(msg))) => {
            assert!(msg.contains("at least one vertex"));
        }
        _ => panic!("Expected InvalidInput error"),
    }
}

#[test]
fn test_graph_new_data_size_mismatch() {
    let data = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let result = Graph::new(3, data, 0); // 3 vertices but only 2 data points
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::InvalidInput(msg))) => {
            assert!(msg.contains("Data size must match"));
        }
        _ => panic!("Expected InvalidInput error"),
    }
}

#[test]
fn test_graph_new_cursor_out_of_bounds() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let result = Graph::new(3, data, 3); // the first index past the last vertex
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::IndexOutOfBounds(msg))) => {
            assert!(msg.contains("cursor out of bounds"));
        }
        _ => panic!("Expected IndexOutOfBounds error"),
    }
}

#[test]
fn test_graph_add_edge_success() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();

    let result = graph.add_edge(0, 1);
    assert!(result.is_ok());
    assert!(result.unwrap()); // Edge was added
    assert_eq!(graph.num_edges(), 1);
}

#[test]
fn test_graph_add_edge_duplicate() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();

    graph.add_edge(0, 1).unwrap();
    let result = graph.add_edge(0, 1);
    assert!(result.is_ok());
    assert!(!result.unwrap()); // Edge already exists
    assert_eq!(graph.num_edges(), 1); // Still only 1 edge
}

#[test]
fn test_graph_add_edge_self_loop() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();

    let result = graph.add_edge(0, 0);
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::GraphError(msg))) => {
            assert!(msg.contains("Self-loops are not allowed"));
        }
        _ => panic!("Expected GraphError"),
    }
}

#[test]
fn test_graph_add_edge_out_of_bounds() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();

    // Three is the first index past the last vertex. Either endpoint alone is enough to refuse.
    for (u, v) in [(0, 3), (3, 0), (3, 3)] {
        match graph.add_edge(u, v) {
            Err(TopologyError(TopologyErrorEnum::GraphError(msg))) => {
                assert!(msg.contains("out of bounds"), "({u}, {v}): {msg}");
            }
            other => panic!("({u}, {v}): expected GraphError, got {other:?}"),
        }
    }
    assert_eq!(graph.num_edges(), 0);
}

#[test]
fn test_graph_has_edge() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();

    graph.add_edge(0, 1).unwrap();
    assert!(graph.has_edge(0, 1).unwrap());
    assert!(graph.has_edge(1, 0).unwrap()); // Undirected
    assert!(!graph.has_edge(0, 2).unwrap());
}

#[test]
fn test_graph_neighbors() {
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let mut graph = Graph::new(3, data, 0).unwrap();

    graph.add_edge(0, 1).unwrap();
    graph.add_edge(0, 2).unwrap();

    let neighbors = graph.neighbors(0).unwrap();
    assert_eq!(neighbors.len(), 2);
    assert!(neighbors.contains(&1));
    assert!(neighbors.contains(&2));
}

// =============================================================================
// has_edge error paths
// =============================================================================

#[test]
fn test_has_edge_out_of_bounds() {
    let graph = create_simple_graph();
    for (u, v) in [(3, 0), (0, 3)] {
        match graph.has_edge(u, v) {
            Err(TopologyError(TopologyErrorEnum::GraphError(msg))) => {
                assert!(msg.contains("out of bounds"), "({u}, {v}): {msg}");
            }
            other => panic!("({u}, {v}): expected GraphError, got {other:?}"),
        }
    }
}

// =============================================================================
// neighbors error paths
// =============================================================================

#[test]
fn test_neighbors_out_of_bounds() {
    let graph = create_simple_graph();
    let result = graph.neighbors(3);

    assert!(result.is_err());
    match result.unwrap_err().0 {
        TopologyErrorEnum::GraphError(msg) => {
            assert!(msg.contains("out of bounds"));
        }
        e => panic!("Expected GraphError, got {:?}", e),
    }
}

// =============================================================================
// Every simple graph on four vertices
// =============================================================================

/// Edges go in largest pair first and from alternating ends, so a neighbour list is ascending only
/// if the graph sorts it.
#[test]
fn test_every_four_vertex_graph_reports_its_own_edge_set() {
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    for code in 0..1u32 << pairs.len() {
        let mut joined = [[false; 4]; 4];
        let data = CausalTensor::new(vec![0.0; 4], vec![4]).unwrap();
        let mut graph = Graph::new(4, data, 0).unwrap();
        for (i, &(a, b)) in pairs.iter().enumerate().rev() {
            if code & (1 << i) == 0 {
                continue;
            }
            let (u, v) = if i % 2 == 0 { (a, b) } else { (b, a) };
            assert_eq!(graph.add_edge(u, v), Ok(true), "code {code}");
            assert_eq!(graph.add_edge(v, u), Ok(false), "the edge has no direction");
            joined[a][b] = true;
            joined[b][a] = true;
        }

        assert_eq!(graph.num_edges(), code.count_ones() as usize);
        for (u, row) in joined.iter().enumerate() {
            let expected: Vec<usize> = (0..4).filter(|&v| row[v]).collect();
            assert_eq!(graph.neighbors(u), Ok(&expected), "code {code}, vertex {u}");
            assert_eq!(
                graph.get_neighbors(u),
                Ok(expected),
                "code {code}, vertex {u}"
            );
            for (v, &edge) in row.iter().enumerate() {
                assert_eq!(graph.has_edge(u, v), Ok(edge), "code {code}, ({u}, {v})");
            }
        }
    }
}

#[test]
fn test_get_neighbors_rejects_the_first_index_past_the_last_vertex() {
    let graph = create_simple_graph();
    match graph.get_neighbors(3) {
        Err(TopologyError(TopologyErrorEnum::GraphError(msg))) => {
            assert!(msg.contains("Node index 3 out of bounds (max 2)"), "{msg}");
        }
        other => panic!("expected GraphError, got {other:?}"),
    }
}
