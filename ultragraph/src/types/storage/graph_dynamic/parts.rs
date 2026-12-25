/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::EdgeKey;

use alloc::vec::Vec;

use crate::DynamicGraph;
use crate::types::storage::graph_dynamic::DynamicGraphParts;

impl<N, W> DynamicGraph<N, W>
where
    W: Clone + Default + EdgeKey,
{
    /// Builds a graph from its node table, its forward adjacency lists and its root.
    ///
    /// The backward lists are derived from the forward lists. Every edge must join two live
    /// positions, and no two edges from one source to one target may share a key: that is the
    /// state `to_parts` returns and the state every mutation keeps.
    ///
    /// # Panics
    /// When the node table and the adjacency lists differ in length, when an edge starts or ends
    /// at a position that holds no node, and when two edges from one source to one target share
    /// a key.
    pub fn from_parts(parts: DynamicGraphParts<N, W>) -> Self {
        let (nodes, edges, root_index) = parts;

        // A non-negotiable sanity check. This prevents gross structural mismatches.
        assert_eq!(
            nodes.len(),
            edges.len(),
            "The number of node payloads must equal the number of adjacency lists."
        );
        for (source, edge_list) in edges.iter().enumerate() {
            let is_live = |position: usize| nodes.get(position).is_some_and(Option::is_some);
            assert!(
                edge_list.is_empty() || is_live(source),
                "Edges start at position {source}, which holds no node."
            );
            let mut identities: Vec<(usize, W::Key)> = edge_list
                .iter()
                .map(|(target, weight)| (*target, weight.edge_key()))
                .collect();
            identities.sort_unstable();
            for (target, _) in &identities {
                assert!(
                    is_live(*target),
                    "An edge from {source} ends at position {target}, which holds no node."
                );
            }
            assert!(
                identities.windows(2).all(|pair| pair[0] != pair[1]),
                "Two edges from {source} to one target share a key."
            );
        }

        Self::construct(nodes, edges, root_index)
    }

    /// The node table, the forward adjacency lists and the root; the backward lists are not
    /// part of it, `from_parts` derives them.
    pub fn to_parts(self) -> DynamicGraphParts<N, W> {
        (self.nodes, self.edges, self.root_index)
    }
}
