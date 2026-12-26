/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The projection of the marched state onto the fields that are free of divergence and meet the
//! no-slip condition and the prescribed boundary values.
//!
//! The per-stage projection acts on a rate, which vanishes on every constrained edge. The state
//! differs: an inflow edge carries a flow, which enters the divergence and the cut-face rows, an edge
//! of a moving wall carries one that enters the divergence, and an edge that a zone constrains keeps
//! the value it has.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use deep_causality_physics::{PhysicsError, SolenoidalField, VelocityOneForm};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{CutFaceConstraint, LatticeCell};

use super::DecNsSolver;
use super::constraint_graph::ConstraintGraph;
use crate::solvers::dec::DecNsScalar;

/// What the state projection needs beside the edge sets of the rate.
#[derive(Debug)]
pub(super) struct StateProjection<R: DecNsScalar> {
    /// The cut-face rows, linearly independent of each other and of the divergence.
    rows: Vec<CutFaceConstraint<R>>,
    /// A flow `(edge, value)` that takes up the divergence of the moving walls. The projector counts
    /// no flux on a no-slip edge, so it projects the state without this flow.
    balance: Vec<(usize, R)>,
}

impl<const D: usize, R: DecNsScalar> DecNsSolver<'_, D, R> {
    /// The state projection for the current constraint sets and prescribed values.
    ///
    /// # Errors
    /// `PhysicsError::PhysicalInvariantBroken` when no field meets the conditions.
    pub(super) fn state_projection(&self) -> Result<&StateProjection<R>, PhysicsError> {
        let state = self.state.get_or_init(|| self.build_state_projection());
        state.as_ref().map_err(Clone::clone)
    }

    /// # Errors
    /// As [`Self::state_projection`].
    fn build_state_projection(&self) -> Result<StateProjection<R>, PhysicsError> {
        let complex = self.manifold.complex();
        let (inflow, reference) = (self.rate.inflow_edges(), self.rate.reference_vertices());
        let no_slip = self.rate.no_slip_edges();
        // The value of an edge that is named twice is the later one.
        let lift: BTreeMap<usize, R> = self.lift.iter().copied().collect();
        let within = |set: &[usize]| -> Vec<(usize, R)> {
            let flows = lift.iter().filter(|&(_, &u)| u != R::zero());
            flows
                .filter(|(edge, _)| set.binary_search(edge).is_ok())
                .map(|(&edge, &u)| (edge, u))
                .collect()
        };
        let (walls, entering) = (within(no_slip), within(inflow));
        if self.rate.no_slip().has_rows() {
            self.refuse_wall_at_body(&walls)?;
        }
        let closed = inflow.is_empty() && reference.is_empty() && walls.is_empty();
        if closed && self.rate.rate_constrained_edges() == no_slip {
            // Nothing carries a prescribed flow, so the state meets the conditions of the rate.
            return Ok(StateProjection {
                rows: self.rate.cut_face_rows().to_vec(),
                balance: Vec::new(),
            });
        }

        let mut flowing = inflow.to_vec();
        flowing.extend(walls.iter().map(|&(edge, _)| edge));
        let rows = self
            .rate
            .no_slip()
            .reduced_rows(complex, no_slip, &flowing, reference);
        // The projector refuses an inflow without a reference itself.
        let unbalanced = !inflow.is_empty() && reference.is_empty();
        if unbalanced || (rows.is_empty() && walls.is_empty() && entering.is_empty()) {
            let balance = Vec::new();
            return Ok(StateProjection { rows, balance });
        }

        let mass = self.rate.edge_masses();
        let fixed = no_slip.iter().chain(inflow).copied();
        let graph = ConstraintGraph::new(complex, &mass, fixed, reference);
        let mut prescribed = entering.clone();
        prescribed.extend_from_slice(&walls);
        let (mut rows, consistent) = graph.independent_rows(rows, &prescribed);
        if !consistent {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "DecNsSolver: the prescribed inflow or wall velocity contradicts the no-slip \
                 condition of the immersed body or the conservation of mass; no velocity field \
                 meets them all"
                    .into(),
            ));
        }
        let cells: Vec<LatticeCell<D>> = complex.iter_cells(1).collect();
        let vertices: Vec<LatticeCell<D>> = complex.iter_cells(0).collect();
        let on_inflow_face = |edge: usize, vertex: usize| {
            let axis = cells[edge].orientation().trailing_zeros() as usize;
            let at = vertices[vertex].position()[axis];
            !complex.periodic()[axis] && (at == 0 || at + 1 == complex.shape()[axis])
        };
        if !reference.is_empty() && !graph.drains(&entering, on_inflow_face) {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "DecNsSolver: the prescribed inflow runs into the immersed body or a wall; the \
                 fluid behind an inflow edge has no way out"
                    .into(),
            ));
        }

        let balance = graph.balancing_flow(&walls);
        // The rows read no edge of a moving wall.
        let mut held = alloc::vec![R::zero(); mass.len()];
        balance.iter().for_each(|&(e, u)| held[e] = u);
        for row in &mut rows {
            let entries = row.entries().iter();
            let target = entries.fold(row.target(), |t, &(e, w)| t - w * held[e]);
            *row = CutFaceConstraint::new(
                row.entries().to_vec(),
                target,
                row.row_weight(),
                row.kind(),
            );
        }
        Ok(StateProjection { rows, balance })
    }

    /// Projects `velocity`, whose inflow edges carry their prescribed value, and
    /// sets the no-slip edges and the prescribed values exactly.
    ///
    /// # Errors
    /// * `PhysicsError::PhysicalInvariantBroken` when no field meets the conditions.
    /// * `PhysicsError::TopologyError` when the projection does not converge.
    pub(super) fn project_state(
        &self,
        velocity: &VelocityOneForm<R>,
    ) -> Result<SolenoidalField<R>, PhysicsError> {
        let StateProjection { rows, balance } = self.state_projection()?;
        let mut edges = velocity.as_tensor().as_slice().to_vec();
        let len = edges.len();
        balance.iter().for_each(|&(e, u)| edges[e] -= u);
        let field = CausalTensor::new(edges, alloc::vec![len])
            .map_err(|e| PhysicsError::DimensionMismatch(alloc::format!("state: {e}")))?;
        let (state, _potential) = SolenoidalField::from_open_leray_projection_weighted_opts(
            &VelocityOneForm::from_raw(field),
            self.manifold,
            self.rate.no_slip_edges(),
            self.rate.inflow_edges(),
            self.rate.reference_vertices(),
            rows,
            &self.rate.solve_options(&self.cg_options),
            None,
        )?;
        let projected = state.as_one_form().as_slice();
        let balanced: Vec<(usize, R)> = balance
            .iter()
            .map(|&(e, u)| (e, projected[e] + u))
            .collect();
        Ok(state
            .with_lift(&balanced)
            .constrain_edges(self.rate.no_slip_edges())
            .with_lift(&self.lift))
    }
}
