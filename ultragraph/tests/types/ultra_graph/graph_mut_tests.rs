/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use ultragraph::*;

#[test]
fn test_add_node() {
    let mut g = UltraGraph::new();
    let id1 = g.add_node(10).unwrap();
    let id2 = g.add_node(20).unwrap();
    assert_eq!(id1, 0);
    assert_eq!(id2, 1);
    assert_eq!(g.number_nodes(), 2);
    assert_eq!(*g.get_node(id1).unwrap(), 10);
}

#[test]
fn test_add_node_to_frozen_graph() {
    let mut g = UltraGraph::new();
    g.add_node(1).unwrap();
    g.freeze();
    assert!(matches!(g.add_node(2), Err(GraphError::GraphIsFrozen)));
}

#[test]
fn test_update_node() {
    let mut g = UltraGraph::new();
    let id = g.add_node(10).unwrap();
    g.update_node(id, 100).unwrap();
    assert_eq!(*g.get_node(id).unwrap(), 100);
}

#[test]
fn test_update_node_on_frozen_graph() {
    let mut g = UltraGraph::new();
    let id = g.add_node(1).unwrap();
    g.freeze();
    assert!(matches!(
        g.update_node(id, 2),
        Err(GraphError::GraphIsFrozen)
    ));
}

#[test]
fn test_update_non_existent_node() {
    let mut g: UltraGraph<i32> = UltraGraph::new();
    assert_eq!(g.update_node(0, 100), Err(GraphError::NodeNotFound(0)));

    // A tombstone is refused as well, and stays one.
    g.add_node(1).unwrap();
    g.remove_node(0).unwrap();
    assert_eq!(g.update_node(0, 100), Err(GraphError::NodeNotFound(0)));
    assert_eq!(g.get_node(0), None);
}

#[test]
fn test_remove_node() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    let id1 = g.add_node(20).unwrap();
    g.add_edge(id0, id1, ()).unwrap();
    assert_eq!(g.number_nodes(), 2);
    assert_eq!(g.number_edges(), 1);

    g.remove_node(id0).unwrap();
    assert_eq!(g.number_nodes(), 1);
    assert!(!g.contains_node(id0));
    assert_eq!(g.number_edges(), 0); // Edge should be removed
}

#[test]
fn test_remove_node_from_frozen_graph() {
    let mut g = UltraGraph::new();
    let id = g.add_node(1).unwrap();
    g.freeze();
    assert!(matches!(g.remove_node(id), Err(GraphError::GraphIsFrozen)));
}

#[test]
fn test_remove_non_existent_node() {
    let mut g: UltraGraph<i32> = UltraGraph::new();
    assert_eq!(g.remove_node(0), Err(GraphError::NodeNotFound(0)));
}

#[test]
fn test_add_edge() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    let id1 = g.add_node(20).unwrap();
    g.add_edge(id0, id1, ()).unwrap();
    assert_eq!(g.number_edges(), 1);
    assert!(g.contains_edge(id0, id1));
}

#[test]
fn test_add_edge_to_frozen_graph() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    let id1 = g.add_node(20).unwrap();
    g.freeze();
    assert!(matches!(
        g.add_edge(id0, id1, ()),
        Err(GraphError::GraphIsFrozen)
    ));
}

#[test]
fn test_add_edge_invalid_node() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    for (source, target) in [(id0, 99), (99, id0)] {
        assert_eq!(
            g.add_edge(source, target, ()),
            Err(GraphError::EdgeCreationError { source, target })
        );
    }
}

#[test]
fn test_remove_edge() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    let id1 = g.add_node(20).unwrap();
    g.add_edge(id0, id1, ()).unwrap();
    assert!(g.contains_edge(id0, id1));

    g.remove_edge(id0, id1).unwrap();
    assert!(!g.contains_edge(id0, id1));
    assert_eq!(g.number_edges(), 0);
}

#[test]
fn test_remove_edge_from_frozen_graph() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    let id1 = g.add_node(20).unwrap();
    g.add_edge(id0, id1, ()).unwrap();
    g.freeze();
    assert!(matches!(
        g.remove_edge(id0, id1),
        Err(GraphError::GraphIsFrozen)
    ));
}

#[test]
fn test_remove_non_existent_edge() {
    let mut g = UltraGraph::new();
    let id0 = g.add_node(10).unwrap();
    let id1 = g.add_node(20).unwrap();
    for target in [id1, 99] {
        assert_eq!(
            g.remove_edge(id0, target),
            Err(GraphError::EdgeNotFoundError {
                source: id0,
                target
            })
        );
    }
}

#[test]
fn test_add_root_node() {
    let mut g = UltraGraph::new();
    let id = g.add_root_node(100).unwrap();
    assert!(g.contains_root_node());
    assert_eq!(g.get_root_index(), Some(id));
    assert_eq!(*g.get_root_node().unwrap(), 100);
}

#[test]
fn test_add_root_node_to_frozen_graph() {
    let mut g = UltraGraph::new();
    g.freeze();
    assert!(matches!(
        g.add_root_node(100),
        Err(GraphError::GraphIsFrozen)
    ));
}

#[test]
fn test_clear() {
    let mut g = UltraGraph::new();
    g.add_node(1).unwrap();
    g.add_edge(0, 0, ()).unwrap();
    g.add_root_node(100).unwrap();
    g.clear().unwrap();
    assert!(g.is_empty());
    assert!(!g.contains_root_node());
    assert_eq!(g.number_nodes(), 0);
    assert_eq!(g.number_edges(), 0);
    assert!(!g.is_frozen());
}

#[test]
fn test_clear_frozen_graph() {
    let mut g = UltraGraph::new();
    g.add_node(1).unwrap();
    g.freeze();
    assert!(g.is_frozen());
    g.clear().unwrap();
    assert!(g.is_empty());
    assert!(!g.is_frozen());
}

// --- Positions in the dynamic state ---

#[test]
fn test_removing_the_last_node_does_not_free_its_position() {
    let mut g = UltraGraph::new();
    for payload in 0..4 {
        assert_eq!(g.add_node(payload).unwrap(), payload);
    }
    g.remove_node(3).unwrap();

    // The freed slot 3 is not reused: the next position is 4.
    assert_eq!(g.add_node(4).unwrap(), 4);
    assert!(!g.contains_node(3));
    assert_eq!(g.get_node(4), Some(&4));
    assert_eq!(g.number_nodes(), 4);
}

#[test]
fn test_clearing_a_frozen_graph_restarts_positions_at_zero() {
    let mut g = UltraGraph::new();
    for payload in 0..5 {
        assert_eq!(g.add_node(payload).unwrap(), payload);
    }
    g.freeze();
    assert!(g.is_frozen());

    g.clear().unwrap();

    assert!(!g.is_frozen());
    assert!(g.is_empty());
    assert_eq!(g.get_last_index(), None);
    assert_eq!(g.add_node(10).unwrap(), 0);
    assert_eq!(g.number_nodes(), 1);
}

// --- Parallel edges ---

/// Nodes at positions 0 to `n - 1`, payload equal to position, in the Dynamic state.
fn nodes(n: usize) -> UltraGraphWeighted<usize, u32> {
    let mut g = UltraGraphWeighted::new();
    for position in 0..n {
        assert_eq!(g.add_node(position).unwrap(), position);
    }
    g
}

/// The `(target, weight)` pairs of `get_edges(source)` in the order listed.
fn listed(g: &UltraGraphWeighted<usize, u32>, source: usize) -> Vec<(usize, u32)> {
    g.get_edges(source)
        .unwrap()
        .into_iter()
        .map(|(target, weight)| (target, *weight))
        .collect()
}

/// `listed` in ascending order, for lists whose order is not specified.
fn listed_sorted(g: &UltraGraphWeighted<usize, u32>, source: usize) -> Vec<(usize, u32)> {
    let mut edges = listed(g, source);
    edges.sort_unstable();
    edges
}

/// The unit and the primitive numeric payloads build and accept `add_edge` in every graph type.
#[test]
fn test_the_weight_and_unit_payloads_compile() {
    fn one_edge<W: Clone + Default>(w: W) -> UltraGraphContainer<u8, W> {
        let mut g = UltraGraphContainer::new();
        g.add_node(0).unwrap();
        g.add_node(1).unwrap();
        g.add_edge(0, 1, w).unwrap();
        g
    }

    assert!(one_edge(()).contains_edge(0, 1));
    assert!(one_edge(7_u64).contains_edge(0, 1));
    assert!(one_edge(-7_i64).contains_edge(0, 1));
    assert!(one_edge(0.5_f64).contains_edge(0, 1));

    // The same payloads through the two storage types: `DynamicGraph` directly, and
    // `CsmGraph` through `Freezable::freeze`.
    let mut dynamic: DynamicGraph<u8, f64> = DynamicGraph::new();
    dynamic.add_node(0).unwrap();
    dynamic.add_node(1).unwrap();
    dynamic.add_edge(0, 1, 1.5).unwrap();
    assert_eq!(dynamic.number_edges(), 1);
    let mut dynamic: DynamicGraph<u8, i64> = DynamicGraph::new();
    dynamic.add_node(0).unwrap();
    dynamic.add_node(1).unwrap();
    dynamic.add_edge(0, 1, -1).unwrap();
    let frozen: CsmGraph<u8, i64> = dynamic.freeze();
    assert!(frozen.contains_edge(0, 1));
}

#[test]
fn test_a_second_edge_on_a_pair_is_a_parallel_edge() {
    let mut g = nodes(2);
    g.add_edge(0, 1, 10).unwrap();
    g.add_edge(0, 1, 15).unwrap();
    g.add_edge(0, 1, 10).unwrap(); // an equal weight is an edge of its own as well

    for _ in 0..2 {
        assert_eq!(g.number_edges(), 3);
        assert_eq!(listed_sorted(&g, 0), vec![(1, 10), (1, 10), (1, 15)]);
        g.freeze();
    }
}

#[test]
fn test_a_repeated_unit_edge_is_a_parallel_edge() {
    let mut g = UltraGraph::new();
    g.add_node(0).unwrap();
    g.add_node(1).unwrap();

    g.add_edge(0, 1, ()).unwrap();
    g.add_edge(0, 1, ()).unwrap();

    assert_eq!(g.number_edges(), 2);
    assert_eq!(g.get_edges(0).unwrap().len(), 2);
}

#[test]
fn test_an_edge_to_or_from_an_absent_node_is_refused() {
    let mut g = nodes(3);
    g.remove_node(2).unwrap(); // position 2 is a tombstone; position 3 was never issued
    g.add_edge(0, 1, 1).unwrap();

    for (source, target) in [(0, 2), (2, 0), (0, 3), (3, 0), (2, 3)] {
        assert_eq!(
            g.add_edge(source, target, 1),
            Err(GraphError::EdgeCreationError { source, target }),
            "add_edge({source}, {target})"
        );
    }

    // Nothing was added: the one edge from before is all there is.
    assert_eq!(g.number_edges(), 1);
    assert!(!g.contains_edge(0, 2));
    assert!(!g.contains_edge(0, 3));
}

/// Each call removes one of the parallel edges, and the call after the last one is refused.
#[test]
fn test_removing_an_edge_leaves_its_parallel_edges() {
    let mut g = nodes(3);
    g.add_edge(0, 1, 1).unwrap();
    g.add_edge(0, 2, 5).unwrap();
    g.add_edge(0, 1, 2).unwrap();

    assert_eq!(g.remove_edge(0, 1), Ok(()));
    assert!(g.contains_edge(0, 1));
    assert_eq!(g.number_edges(), 2);
    let left = listed_sorted(&g, 0);
    assert!(
        left == [(1, 1), (2, 5)] || left == [(1, 2), (2, 5)],
        "{left:?}"
    );

    assert_eq!(g.remove_edge(0, 1), Ok(()));
    assert!(!g.contains_edge(0, 1));
    assert_eq!(listed(&g, 0), vec![(2, 5)]);

    assert_eq!(
        g.remove_edge(0, 1),
        Err(GraphError::EdgeNotFoundError {
            source: 0,
            target: 1
        })
    );
    assert_eq!(g.number_edges(), 1);
}

#[test]
fn test_removing_from_an_absent_source_is_reported() {
    let mut g = nodes(6);
    g.add_edge(5, 1, 1).unwrap();
    g.remove_node(5).unwrap();

    // A tombstone, and a position never issued.
    assert_eq!(g.remove_edge(5, 1), Err(GraphError::NodeNotFound(5)));
    assert_eq!(g.remove_edge(6, 1), Err(GraphError::NodeNotFound(6)));
}

/// The edge into a removed node went with the node, so removing it is refused as for any absent
/// edge.
#[test]
fn test_removing_an_edge_into_a_removed_node_is_reported() {
    let mut g = nodes(2);
    g.add_edge(0, 1, 1).unwrap();
    g.remove_node(1).unwrap();

    assert!(!g.contains_edge(0, 1));
    assert_eq!(
        g.remove_edge(0, 1),
        Err(GraphError::EdgeNotFoundError {
            source: 0,
            target: 1
        })
    );
}

// --- The frozen adjacency is sorted by target ---

#[test]
fn test_edges_inserted_out_of_order_read_back_sorted() {
    let mut g = nodes(4);
    for (target, weight) in [(3, 1), (1, 2), (2, 3), (0, 4)] {
        g.add_edge(0, target, weight).unwrap();
    }

    g.freeze();

    assert_eq!(listed(&g, 0), vec![(0, 4), (1, 2), (2, 3), (3, 1)]);
}

/// The `contains_edge` search threshold at 64 outgoing edges. The hub at position 0 links to the
/// targets `1..` twice each, except that target 2 is skipped, so an absent target sits inside the
/// searched range, and that at an odd degree the last target has one edge.
#[test]
fn test_lookups_across_the_search_threshold() {
    for degree in [63_usize, 64, 65] {
        let present: Vec<usize> = (1..).filter(|t| *t != 2).take(degree.div_ceil(2)).collect();
        let last = present[present.len() - 1];
        let mut g = nodes(last + 2);
        for edge in 0..degree {
            g.add_edge(0, present[edge / 2], edge as u32).unwrap();
        }
        g.freeze();
        assert_eq!(listed(&g, 0).len(), degree, "degree {degree}");

        for &target in &present {
            assert!(
                g.contains_edge(0, target),
                "degree {degree}, target {target}"
            );
        }
        // Absent inside the range, and absent past it.
        assert!(!g.contains_edge(0, 2), "degree {degree}, skipped target");
        assert!(
            !g.contains_edge(0, last + 1),
            "degree {degree}, past the range"
        );
    }
}

/// The freeze sort's radix threshold at 128 outgoing edges. Two parallel edges lead to each
/// target, added in descending order of the targets; at an odd degree target 1 has one edge.
#[test]
fn test_sorting_across_the_radix_threshold() {
    for degree in [127_usize, 128, 129] {
        let targets = degree.div_ceil(2);
        let mut g = nodes(targets + 1);
        let mut expected = Vec::new();
        for edge in 0..degree {
            let link = (targets - edge / 2, edge as u32);
            g.add_edge(0, link.0, link.1).unwrap();
            expected.push(link);
        }
        expected.sort_unstable();

        g.freeze();

        assert!(
            listed(&g, 0).is_sorted_by_key(|(target, _)| *target),
            "degree {degree}: ascending targets"
        );
        // The order of parallel edges is not specified; each weight stays with its target.
        assert_eq!(listed_sorted(&g, 0), expected, "degree {degree}");
    }
}

/// Above the radix threshold the targets are sorted on every byte, not on the low one alone:
/// 1, 257 and 513 share their low byte. Each weight stays with its target.
#[test]
fn test_radix_sort_orders_targets_of_more_than_one_byte() {
    const TARGETS: usize = 600;
    let mut g: UltraGraphWeighted<usize, u64> = UltraGraphWeighted::new();
    for position in 0..TARGETS {
        g.add_node(position).unwrap();
    }
    // 7 is coprime to 600, so this visits every target once, out of order.
    for step in 0..TARGETS {
        let target = step * 7 % TARGETS;
        g.add_edge(0, target, 1000 + target as u64).unwrap();
    }

    g.freeze();

    let listed: Vec<(usize, u64)> = g
        .get_edges(0)
        .unwrap()
        .into_iter()
        .map(|(target, weight)| (target, *weight))
        .collect();
    let expected: Vec<(usize, u64)> = (0..TARGETS).map(|t| (t, 1000 + t as u64)).collect();
    assert_eq!(listed, expected);
    assert!((0..TARGETS).all(|target| g.contains_edge(0, target)));
}

/// `DynamicGraph::clear` is reached directly: the container replaces its state instead of calling
/// it. Every node, edge and the root go, and the next position is 0.
#[test]
fn test_dynamic_graph_clear_empties_it() {
    let mut g: DynamicGraph<u8, ()> = DynamicGraph::new();
    g.add_node(1).unwrap();
    g.add_root_node(2).unwrap();
    g.add_edge(0, 1, ()).unwrap();

    g.clear().unwrap();

    assert!(g.is_empty());
    assert_eq!(g.number_nodes(), 0);
    assert_eq!(g.number_edges(), 0);
    assert!(!g.contains_root_node());
    assert_eq!(g.add_node(3).unwrap(), 0);
}

/// Removing a node joined to one neighbour by several edges, in both directions and with a
/// self-loop, takes every one of them and leaves the other edges in place.
#[test]
fn test_remove_node_with_many_edges_to_one_neighbour() {
    let mut g = nodes(3);
    for (weight, (a, b)) in [(0, 1), (0, 1), (1, 0), (1, 0), (1, 1), (2, 1), (0, 2)]
        .into_iter()
        .enumerate()
    {
        g.add_edge(a, b, weight as u32).unwrap();
    }
    assert_eq!(g.number_edges(), 7);

    g.remove_node(1).unwrap();

    // Out of 1: twice to 0 and the self-loop. Into 1 from another node: twice from 0, once from
    // 2. So 6 of the 7 go and 0 -> 2 with weight 6 remains.
    assert_eq!(g.number_edges(), 1);
    assert_eq!(listed(&g, 0), vec![(2, 6)]);
    assert!(listed(&g, 2).is_empty());

    // The freeze moves node 2 to position 1.
    g.freeze();
    assert_eq!(g.number_edges(), 1);
    assert_eq!(listed(&g, 0), vec![(1, 6)]);
    assert!(g.inbound_edges(0).unwrap().next().is_none());
    assert_eq!(g.inbound_edges(1).unwrap().collect::<Vec<_>>(), vec![0]);
}

/// `with_capacity(_, Some(k))` reserves `k` entries for each node's edge list as the node is
/// added; `new` reserves none. The reservation is observable through `to_parts`.
#[test]
fn test_with_capacity_reserves_each_edge_list() {
    let mut g: DynamicGraph<u8, ()> = DynamicGraph::with_capacity(2, Some(8));
    g.add_node(0).unwrap();
    g.add_node(1).unwrap();
    let (nodes, edges, _) = g.to_parts();
    assert_eq!(nodes.len(), 2);
    assert_eq!(edges.len(), 2);
    assert!(edges.iter().all(|list| list.capacity() >= 8));

    let mut g: DynamicGraph<u8, ()> = DynamicGraph::new();
    g.add_node(0).unwrap();
    g.add_node(1).unwrap();
    let (_, edges, _) = g.to_parts();
    assert!(edges.iter().all(|list| list.capacity() == 0));
}

/// `from_parts` refuses what no sequence of mutations can build.
mod from_parts_refuses {
    use ultragraph::DynamicGraph;

    type Lists = Vec<Vec<(usize, u64)>>;

    fn build(nodes: Vec<Option<u8>>, edges: Lists) -> DynamicGraph<u8, u64> {
        DynamicGraph::from_parts((nodes, edges, None))
    }

    #[test]
    #[should_panic(expected = "must equal the number of adjacency lists")]
    fn test_tables_of_different_length() {
        build(vec![Some(0), Some(1)], vec![vec![]]);
    }

    #[test]
    #[should_panic(expected = "ends at position 2, which holds no node")]
    fn test_an_edge_past_the_table() {
        build(vec![Some(0), Some(1)], vec![vec![(1, 5), (2, 5)], vec![]]);
    }

    #[test]
    #[should_panic(expected = "ends at position 1, which holds no node")]
    fn test_an_edge_into_a_tombstone() {
        build(vec![Some(0), None], vec![vec![(1, 5)], vec![]]);
    }

    #[test]
    #[should_panic(expected = "start at position 1, which holds no node")]
    fn test_an_edge_out_of_a_tombstone() {
        build(vec![Some(0), None], vec![vec![], vec![(0, 5)]]);
    }
}

#[test]
fn test_from_parts_accepts_parallel_edges() {
    let edges = vec![vec![(1, 5), (0, 5), (1, 5)], vec![]];
    let g: DynamicGraph<u8, u64> = DynamicGraph::from_parts((vec![Some(0), Some(1)], edges, None));
    assert_eq!(g.number_edges(), 3);
}

/// `to_parts` leaves out the edges into a removed node, so `from_parts` accepts what it returns.
#[test]
fn test_parts_of_a_graph_with_a_removed_node_round_trip() {
    let mut g: DynamicGraph<u8, u64> = DynamicGraph::new();
    for payload in 0..3 {
        g.add_node(payload).unwrap();
    }
    for (a, b, weight) in [(0, 1, 10), (0, 2, 20), (1, 2, 30), (2, 0, 40)] {
        g.add_edge(a, b, weight).unwrap();
    }
    g.remove_node(1).unwrap();

    let parts = g.to_parts();
    assert_eq!(
        parts,
        (
            vec![Some(0), None, Some(2)],
            vec![vec![(2, 20)], vec![], vec![(0, 40)]],
            None
        )
    );
    let g = DynamicGraph::from_parts(parts);
    assert_eq!(g.number_nodes(), 2);
    assert_eq!(g.number_edges(), 2);
}
