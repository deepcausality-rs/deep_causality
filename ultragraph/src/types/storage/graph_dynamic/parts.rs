/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::DynamicGraph;
use crate::types::storage::graph_dynamic::DynamicGraphParts;

impl<N, W> DynamicGraph<N, W> {
    /// Creates a `DynamicGraph` directly from its constituent parts.
    ///
    /// This is the most performant way to construct a graph from an existing, validated
    /// dataset, as it bypasses the per-call overhead of methods like `add_edge`.
    ///
    /// The check of the edges is O(V + E). Parallel edges are accepted.
    ///
    /// # Panics
    /// When the node table and the adjacency lists differ in length, and when an edge starts or
    /// ends at a position that holds no node.
    ///
    /// # Examples
    /// ```rust
    /// use ultragraph::{DynamicGraph, GraphView};
    ///
    /// // Node payloads: Node 1 is "tombstoned" (removed).
    /// let nodes = vec![Some("A"), None, Some("C")];
    ///
    /// // Adjacency lists:
    /// // Node 0 ("A") -> Node 2 ("C") with weight 10.
    /// // Node 1 (None) has no edges.
    /// // Node 2 ("C") -> Node 0 ("A") with weight 5.
    /// let edges = vec![
    ///     vec![(2, 10)],
    ///     vec![],
    ///     vec![(0, 5)],
    /// ];
    ///
    /// // The root node is at index 0.
    /// let root_index = Some(0);
    ///
    /// let parts = (nodes, edges, root_index);
    ///
    /// let graph = DynamicGraph::from_parts(parts);
    ///
    /// assert_eq!(graph.number_nodes(), 2); // Only counts non-tombstoned nodes.
    /// assert_eq!(graph.number_edges(), 2);
    /// assert!(graph.contains_edge(0, 2));
    /// ```
    ///
    pub fn from_parts(parts: DynamicGraphParts<N, W>) -> Self {
        let (nodes, edges, root_index) = parts;

        // A non-negotiable sanity check. This prevents gross structural mismatches.
        assert_eq!(
            nodes.len(),
            edges.len(),
            "The number of node payloads must equal the number of adjacency lists."
        );
        let is_live = |position: usize| nodes.get(position).is_some_and(Option::is_some);
        for (source, edge_list) in edges.iter().enumerate() {
            assert!(
                edge_list.is_empty() || is_live(source),
                "Edges start at position {source}, which holds no node."
            );
            for (target, _) in edge_list {
                assert!(
                    is_live(*target),
                    "An edge from {source} ends at position {target}, which holds no node."
                );
            }
        }

        Self {
            nodes,
            edges,
            root_index,
            // When building from parts, we assume the user has already handled capacity.
            num_edges_per_node: None,
        }
    }

    /// Consumes the graph and returns its raw component parts.
    ///
    /// This method deconstructs the graph into a tuple containing its internal node
    /// vector, adjacency list, and root index. The data is moved, not cloned. Edges
    /// that end at a removed node are dropped from the lists, which is O(V + E).
    ///
    /// It is the inverse of `from_parts`, making it useful for serialization or for
    /// moving the graph's data to another system.
    ///
    /// # Returns
    ///
    /// A tuple `(nodes, edges, root_index)` wrapped in the `DynamicGraphParts` type alias.
    /// - `nodes`: A `Vec<Option<N>>` of node payloads.
    /// - `edges`: A `Vec<Vec<(usize, W)>>` representing the adjacency list.
    /// - `root_index`: An `Option<usize>` for the root node.
    ///
    pub fn to_parts(self) -> DynamicGraphParts<N, W> {
        let (nodes, mut edges) = (self.nodes, self.edges);
        for edge_list in &mut edges {
            edge_list.retain(|(target, _)| nodes[*target].is_some());
        }
        (nodes, edges, self.root_index)
    }
}
