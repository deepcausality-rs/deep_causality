/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_linear::CsrMatrix;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    GraphTopology, Hypergraph, HypergraphTopology, TopologyError, TopologyErrorEnum,
};

/// Helper to create a simple hypergraph
fn create_simple_hypergraph() -> Hypergraph<f64> {
    // 3 nodes, 2 hyperedges
    // Hyperedge 0: nodes {0, 1}
    // Hyperedge 1: nodes {1, 2}
    let triplets = vec![
        (0, 0, 1i8), // node 0 in hyperedge 0
        (1, 0, 1i8), // node 1 in hyperedge 0
        (1, 1, 1i8), // node 1 in hyperedge 1
        (2, 1, 1i8), // node 2 in hyperedge 1
    ];
    let incidence = CsrMatrix::from_triplets(3, 2, &triplets).unwrap();
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();

    // API: new(incidence, data, cursor)
    Hypergraph::new(incidence, data, 0).unwrap()
}

#[test]
fn test_hypergraph_new_success() {
    // 3 nodes, 2 hyperedges
    // Hyperedge 0: nodes {0, 1}
    // Hyperedge 1: nodes {1, 2}
    let incidence = CsrMatrix::from_triplets(
        3,
        2,
        &[
            (0, 0, 1i8), // node 0 in hyperedge 0
            (1, 0, 1),   // node 1 in hyperedge 0
            (1, 1, 1),   // node 1 in hyperedge 1
            (2, 1, 1),   // node 2 in hyperedge 1
        ],
    )
    .unwrap();

    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let result = Hypergraph::new(incidence, data, 0);
    assert!(result.is_ok());

    let hg = result.unwrap();
    assert_eq!(hg.num_nodes(), 3);
    assert_eq!(hg.num_hyperedges(), 2);
}

#[test]
fn test_hypergraph_new_data_size_mismatch() {
    let incidence = CsrMatrix::from_triplets(3, 2, &[(0, 0, 1i8), (1, 0, 1)]).unwrap();
    let data = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap(); // Only 2 but need 3

    let result = Hypergraph::new(incidence, data, 0);
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::InvalidInput(msg))) => {
            assert!(msg.contains("Data size must match"));
        }
        _ => panic!("Expected InvalidInput error"),
    }
}

#[test]
fn test_hypergraph_new_cursor_out_of_bounds() {
    let incidence = CsrMatrix::from_triplets(3, 2, &[(0, 0, 1i8), (1, 0, 1)]).unwrap();
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();

    let result = Hypergraph::new(incidence, data, 3); // the first index past the last node
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::IndexOutOfBounds(msg))) => {
            assert!(msg.contains("cursor out of bounds"));
        }
        _ => panic!("Expected IndexOutOfBounds error"),
    }
}

#[test]
fn test_hypergraph_invalid_incidence_values() {
    // Incidence matrix should only have 0 or 1
    for value in [2i8, -1] {
        let incidence = CsrMatrix::from_triplets(3, 2, &[(0, 0, value), (1, 0, 1)]).unwrap();
        let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();

        match Hypergraph::new(incidence, data, 0) {
            Err(TopologyError(TopologyErrorEnum::HypergraphError(msg))) => {
                assert!(msg.contains("must be 0 or 1"), "{value}: {msg}");
            }
            other => panic!("{value}: expected HypergraphError, got {other:?}"),
        }
    }
}

#[test]
fn test_hypergraph_nodes_in_hyperedge() {
    let incidence = CsrMatrix::from_triplets(
        4,
        2,
        &[
            (0, 0, 1i8),
            (1, 0, 1),
            (2, 0, 1), // Hyperedge 0 has nodes 0, 1, 2
            (2, 1, 1),
            (3, 1, 1), // Hyperedge 1 has nodes 2, 3
        ],
    )
    .unwrap();

    let data = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![4]).unwrap();
    let hg = Hypergraph::new(incidence, data, 0).unwrap();

    let nodes0 = hg.nodes_in_hyperedge(0).unwrap();
    assert_eq!(nodes0.len(), 3);
    assert!(nodes0.contains(&0));
    assert!(nodes0.contains(&1));
    assert!(nodes0.contains(&2));

    let nodes1 = hg.nodes_in_hyperedge(1).unwrap();
    assert_eq!(nodes1.len(), 2);
    assert!(nodes1.contains(&2));
    assert!(nodes1.contains(&3));
}

#[test]
fn test_hypergraph_hyperedges_on_node() {
    let incidence = CsrMatrix::from_triplets(
        4,
        3,
        &[
            (0, 0, 1i8),
            (1, 0, 1), // Hyperedge 0: nodes 0, 1
            (1, 1, 1),
            (2, 1, 1), // Hyperedge 1: nodes 1, 2
            (2, 2, 1),
            (3, 2, 1), // Hyperedge 2: nodes 2, 3
        ],
    )
    .unwrap();

    let data = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![4]).unwrap();
    let hg = Hypergraph::new(incidence, data, 0).unwrap();

    let edges1 = hg.hyperedges_on_node(1).unwrap();
    assert_eq!(edges1.len(), 2);
    assert!(edges1.contains(&0));
    assert!(edges1.contains(&1));

    let edges2 = hg.hyperedges_on_node(2).unwrap();
    assert_eq!(edges2.len(), 2);
    assert!(edges2.contains(&1));
    assert!(edges2.contains(&2));
}

// =============================================================================
// nodes_in_hyperedge error paths
// =============================================================================

#[test]
fn test_nodes_in_hyperedge_out_of_bounds() {
    let hg = create_simple_hypergraph();
    let result = hg.nodes_in_hyperedge(2); // The first index past the last hyperedge

    assert!(result.is_err());
    match result.unwrap_err().0 {
        TopologyErrorEnum::HypergraphError(msg) => {
            assert!(
                msg.contains("out of bounds"),
                "Should mention out of bounds: {}",
                msg
            );
        }
        e => panic!("Expected HypergraphError, got {:?}", e),
    }
}

// =============================================================================
// hyperedges_on_node error paths
// =============================================================================

#[test]
fn test_hyperedges_on_node_out_of_bounds() {
    let hg = create_simple_hypergraph();
    let result = hg.hyperedges_on_node(3); // The first index past the last node

    assert!(result.is_err());
    match result.unwrap_err().0 {
        TopologyErrorEnum::HypergraphError(msg) => {
            assert!(msg.contains("out of bounds"));
        }
        e => panic!("Expected HypergraphError, got {:?}", e),
    }
}

#[test]
fn test_get_neighbors_out_of_bounds() {
    let hg = create_simple_hypergraph();
    match hg.get_neighbors(3) {
        Err(TopologyError(TopologyErrorEnum::HypergraphError(msg))) => {
            assert!(msg.contains("Node index 3 out of bounds (max 2)"), "{msg}");
        }
        other => panic!("expected HypergraphError, got {other:?}"),
    }
}

// =============================================================================
// Every incidence pattern on three nodes and two hyperedges
// =============================================================================

/// Each of the six cells is absent, a stored `0` or a stored `1`; only the last is a membership.
/// The expected answers are read off the dense membership table.
#[test]
fn test_every_small_incidence_answers_from_its_memberships() {
    for code in 0..3usize.pow(6) {
        let mut member = [[false; 2]; 3];
        let mut triplets = Vec::new();
        let mut rest = code;
        for (node, row) in member.iter_mut().enumerate() {
            for (hyperedge, cell) in row.iter_mut().enumerate() {
                match rest % 3 {
                    0 => {}
                    1 => triplets.push((node, hyperedge, 0i8)),
                    _ => {
                        triplets.push((node, hyperedge, 1));
                        *cell = true;
                    }
                }
                rest /= 3;
            }
        }
        // A zero sentinel no entry equals, so the stored zeros stay in the sparse pattern.
        let incidence = CsrMatrix::from_triplets_with_zero(3, 2, &triplets, 7i8).unwrap();
        assert_eq!(incidence.values().len(), triplets.len());
        let data = CausalTensor::new(vec![0.0; 3], vec![3]).unwrap();
        let hg = Hypergraph::new(incidence, data, 0).unwrap();

        for hyperedge in 0..2 {
            let nodes: Vec<usize> = member
                .iter()
                .enumerate()
                .filter(|(_, row)| row[hyperedge])
                .map(|(node, _)| node)
                .collect();
            assert_eq!(hg.nodes_in_hyperedge(hyperedge), Ok(nodes), "code {code}");
        }
        for (node, row) in member.iter().enumerate() {
            let hyperedges: Vec<usize> = (0..2).filter(|&e| row[e]).collect();
            assert_eq!(hg.hyperedges_on_node(node), Ok(hyperedges), "code {code}");
            let neighbors: Vec<usize> = (0..3)
                .filter(|&other| other != node && (0..2).any(|e| row[e] && member[other][e]))
                .collect();
            assert_eq!(hg.get_neighbors(node), Ok(neighbors), "code {code}");
        }
    }
}
