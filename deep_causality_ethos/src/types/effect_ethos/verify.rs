/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::{DeonticError, EffectEthos};
use deep_causality_context::{Datable, SpaceTemporal, Spatial, Temporal};
use ultragraph::{GraphView, TopologicalGraphAlgorithms};
#[allow(clippy::type_complexity)]
impl<D, S, T, ST> EffectEthos<D, S, T, ST>
where
    D: Datable + Clone,
    S: Spatial + Clone,
    T: Temporal + Clone,
    ST: SpaceTemporal + Clone,
{
    pub fn is_verified(&self) -> bool {
        self.is_verified
    }

    /// Verifies the integrity of the internal TeloidGraph and freezes it.
    /// This is a required step before evaluation can proceed.
    ///
    /// # Errors
    ///
    /// `FailedToAddTeloid` when two graph nodes carry the same `TeloidID`, and `GraphIsCyclic`
    /// when the graph has a cycle, in which case the graph is left unfrozen.
    pub fn verify_graph(&mut self) -> Result<(), DeonticError> {
        // The map holds one index per ID, so a repeated ID leaves it smaller than the graph.
        if self.id_to_index_map.len() != self.teloid_graph.graph.number_nodes() {
            return Err(DeonticError::FailedToAddTeloid);
        }
        self.teloid_graph.graph.freeze();
        if self.teloid_graph.graph.has_cycle()? {
            self.is_verified = false;
            // Fix: Unfreeze graph so the cycle can be fixed
            self.teloid_graph.graph.unfreeze();
            Err(DeonticError::GraphIsCyclic(
                ultragraph::GraphError::GraphContainsCycle,
            ))
        } else {
            self.is_verified = true;
            Ok(())
        }
    }
}
