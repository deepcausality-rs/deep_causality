/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use std::collections::BTreeSet;

use ultragraph::GraphView;

use crate::{DeonticError, EffectEthos, Teloid, TeloidID, TeloidTag, Verdict};
use crate::{DeonticInferable, TeloidStorable};
use deep_causality::ProposedAction;
use deep_causality_context::Context;
use deep_causality_context::{Datable, SpaceTemporal, Spatial, Temporal};

#[allow(clippy::type_complexity)]
impl<D, S, T, ST> DeonticInferable<D, S, T, ST> for EffectEthos<D, S, T, ST>
where
    D: Datable + Clone,
    S: Spatial + Clone,
    T: Temporal + Clone,
    ST: SpaceTemporal + Clone,
{
    /// Evaluates a proposed action against the established norms and beliefs within the `EffectEthos` system.
    ///
    /// This method orchestrates the deontic inference process, which involves several key steps:
    /// 1. **Graph State Check**: Ensures the internal teloid graph is frozen and verified for acyclicity
    ///    to guarantee a stable and reliable evaluation.
    /// 2. **Filtering (Step 1)**: Identifies a candidate set of `Teloid`s (norms/beliefs) relevant to the
    ///    `ProposedAction` using a list of tags.
    /// 3. **Activation (Step 2)**: Filters the candidate `Teloid`s based on their activation predicates,
    ///    which determine if a `Teloid` is applicable in the given `Context`.
    /// 4. **Belief Inference & Conflict Resolution (Steps 3 & 4)**: Settles the active `Teloid`s
    ///    and those they pass on by inheritance in the graph's topological order, removing each one a
    ///    standing, higher-ranked norm defeats. The result depends only on the norms, their edges and
    ///    which of them are active.
    /// 5. **Verdict Finding (Step 5)**: Derives a final `Verdict` based on the resolved norms.
    ///
    /// # Arguments
    /// * `action` - A reference to the `ProposedAction` to be evaluated.
    /// * `context` - A reference to the `Context` providing environmental and situational data.
    /// * `tags` - A slice of `TeloidTag`s used to retrieve relevant norms from the tag index.
    ///
    /// # Returns
    /// A `Result` which is:
    /// * `Ok(Verdict)` if a verdict can be successfully derived.
    /// * `Err(DeonticError)` if the graph is not frozen, is not verified, no relevant norms are found,
    ///   a tagged or inherited norm is missing from the store, an active norm is missing from the
    ///   graph, no teloids are active, conflict resolution fails, or the total cost of the optional
    ///   norms does not fit into an `i64`.
    fn evaluate_action(
        &self,
        action: &ProposedAction,
        context: &Context<D, S, T, ST>,
        tags: &[TeloidTag],
    ) -> Result<Verdict, DeonticError> {
        // Mitigation for Risk A2: Explicitly check if the graph is frozen.
        if !self.teloid_graph.graph.is_frozen() {
            return Err(DeonticError::GraphNotFrozen(
                ultragraph::GraphError::GraphNotFrozen,
            ));
        }

        // Mitigation for Risk C3: Check if the graph has been verified for acyclicity.
        if !self.is_verified {
            return Err(DeonticError::GraphIsCyclic(
                ultragraph::GraphError::GraphContainsCycle,
            ));
        }

        // Step 1: Filtering - Get a candidate set of Teloids using the provided tags.
        let candidate_ids: BTreeSet<TeloidID> = tags
            .iter()
            .flat_map(|tag| self.tag_index.get(tag).into_iter().flatten())
            .copied()
            .collect();

        if candidate_ids.is_empty() {
            // No relevant norms found, so the action cannot be decided.
            return Err(DeonticError::NoRelevantNormsFound);
        };

        // Step 2: Activation - Filter candidates by their activation predicate.
        let candidates: Vec<&Teloid<D, S, T, ST>> = candidate_ids
            .iter()
            .map(|id| {
                self.teloid_store
                    .get(id)
                    .ok_or(DeonticError::TeloidNotFound { id: *id })
            })
            .collect::<Result<_, _>>()?;

        let active_teloids: Vec<&Teloid<D, S, T, ST>> = candidates
            .into_iter()
            .filter(|teloid| {
                if let Some(predicate) = teloid.activation_predicate() {
                    // Handle deterministic predicate
                    predicate(context, action)
                } else if let Some(uncertain_predicate) = teloid.uncertain_activation_predicate() {
                    // Handle uncertain predicate
                    match uncertain_predicate(context, action) {
                        Ok(uncertain_bool) => {
                            // An uncertain predicate MUST have parameters.
                            if let Some(params) = teloid.uncertain_parameter() {
                                uncertain_bool
                                    .probability_exceeds_from_entropy(
                                        params.threshold(),
                                        params.confidence(),
                                        params.epsilon(),
                                        params.max_samples(),
                                    )
                                    .unwrap_or(false) // Treat test error as inactive
                            } else {
                                // This case should be logically impossible if constructors are used correctly.
                                // Treat as inactive as a safeguard.
                                false
                            }
                        }
                        Err(_) => false, // If predicate function fails, treat as inactive
                    }
                } else {
                    // No predicate defined, treat as inactive
                    false
                }
            })
            .collect();

        if active_teloids.is_empty() {
            return Err(DeonticError::InconclusiveVerdict);
        }

        // Steps 3 & 4: Belief Inference and Conflict Resolution, in topological order
        let final_norms = self.resolve_conflicts(&active_teloids)?;

        // Step 5: Verdict Finding
        self.derive_verdict(final_norms)
    }
}
