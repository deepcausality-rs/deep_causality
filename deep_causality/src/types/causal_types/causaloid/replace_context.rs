/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use super::*;
use std::sync::RwLock;
use ultragraph::GraphError;

impl<I, O, STATE, C> Causaloid<I, O, STATE, Arc<RwLock<C>>>
where
    I: Default,
    O: Default + Debug,
    STATE: Default + Clone,
{
    /// Returns a copy of the causaloid that holds `new` wherever this one holds `old`, in itself
    /// and in every causaloid nested in its collection or graph.
    ///
    /// Contexts are compared by `Arc` identity. A causaloid that holds another context keeps it.
    ///
    /// # Errors
    ///
    /// Returns a `GraphError` if a node of a nested graph cannot be replaced.
    pub(crate) fn replace_context(
        &self,
        old: &Arc<RwLock<C>>,
        new: Option<&Arc<RwLock<C>>>,
    ) -> Result<Self, GraphError> {
        let mut causaloid = self.clone();

        if self.context.as_ref().is_some_and(|c| Arc::ptr_eq(c, old)) {
            causaloid.context = new.cloned();
        }

        if let Some(coll) = &self.causal_coll {
            let items: Result<Vec<Self>, GraphError> =
                coll.iter().map(|c| c.replace_context(old, new)).collect();
            causaloid.causal_coll = Some(Arc::new(items?));
        }

        if let Some(graph) = &self.causal_graph {
            let graph = graph.try_map_nodes(|c| c.replace_context(old, new))?;
            causaloid.causal_graph = Some(Arc::new(graph));
        }

        Ok(causaloid)
    }
}
