/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The no-slip condition on the domain walls and on an immersed body.
//!
//! # Domain walls
//!
//! No-slip = zero tangential velocity at a wall. In DEC terms the velocity
//! 1-form's coefficients on **wall-tangential edges** are constrained to
//! zero. An edge running along axis `a` is tangential to a wall perpendicular
//! to a *different* non-periodic axis `w ≠ a` when it lies on that wall
//! (`position[w] ∈ {0, N_w − 1}`). Edges along a wall axis are *normal* to
//! that wall and are never constrained here — wall-normal flux is the
//! projection's Neumann condition (Group B), and boundary-crossing normal
//! edges do not exist on an open lattice (the complex already trims them).
//!
//! # Immersed body
//!
//! The surface of a body lies between the edges. Each cut face contributes weighted rows
//! `Σ wₑ·uₑ = 0` that hold the velocity at the surface at zero along the surface
//! ([`CutCellRegistry::cut_face_constraints`]), and pins hold the body interior at rest. The
//! staircase alternative has no rows and pins every edge of a solid cell.
//!
//! In 3D the rows of a cell average the two vertex planes it touches. Along a body extruded between
//! two no-slip walls, or over an even number of periodic cells, an alternating sum of them cancels.
//! The projections receive a linearly independent subset that admits the same velocities
//! ([`ConstraintGraph::independent_rows`](super::constraint_graph::ConstraintGraph::independent_rows)).
//!
//! # Projection
//!
//! The constraint set feeds the **constrained Leray projector**
//! (`Manifold::leray_project_constrained_opts`): the M-orthogonal projection
//! onto the intersection of the divergence-free subspace with the no-slip
//! subspace `S`; the rows enter it with multipliers of their own. The plain
//! projector and the coordinate projector onto `S`
//! do not commute, so a post-hoc zeroing stage cannot keep both invariants;
//! the intersection projection keeps both exactly (tangential edges zero
//! *and* divergence at the solve's exactness — design D8, realized as a
//! constraint-aware projector rather than ghost-coefficient surgery).
//! Because the Hodge mass is diagonal and the `P_S` of the pins only zeroes
//! coordinates, the restricted viscous operator `P_S Δ₁ P_S` is exactly M-symmetric — the
//! symmetry the CG / energy arguments need. The marching state stays in the
//! subspace: the seed, every projected stage rate, and the re-entry
//! projection all run constrained, and the step's explicit constraint stage
//! re-asserts exact zeros last.
//!
//! On a fully periodic lattice the constrained-edge set is empty and every
//! entry point below is a bit-exact no-op, preserving the periodic path.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use deep_causality_algebra::RealField;
use deep_causality_physics::PhysicsError;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCellRegistry, CutConstraintKind, CutFaceConstraint,
    LatticeComplex,
};

/// The no-slip constraint set: binary edge pins (in `iter_cells(1)` /
/// cochain-coefficient order) plus, for an immersed body resolved at its surface,
/// the weighted cut-face rows. Empty on fully periodic lattices with no body.
#[derive(Debug, Clone)]
pub(in crate::solvers::dec) struct NoSlipConstraint<R: RealField> {
    edges: Vec<usize>,
    /// The pins of the body interior, in ascending order: a subset of `edges`.
    body_pins: Vec<usize>,
    rows: Vec<CutFaceConstraint<R>>,
}

impl<R: RealField> NoSlipConstraint<R> {
    /// The no-slip constraint of `complex`: the axis-aligned wall-tangential edges, plus the
    /// immersed body's no-slip when `metric` carries a cut-cell registry.
    ///
    /// A body with `Cut` cells is resolved at its surface: the wall condition is the tangential part
    /// of [`CutCellRegistry::cut_face_constraints`], and the binary pins keep only the solid edges
    /// that no such row governs, the body interior. A body without `Cut` cells takes the
    /// [`Self::staircase`] set.
    ///
    /// # Errors
    /// `PhysicsError::TopologyError` wrapping a failure of `cut_face_constraints`.
    pub(in crate::solvers::dec) fn new<const D: usize>(
        complex: &LatticeComplex<D, R>,
        metric: &CubicalReggeGeometry<D, R>,
    ) -> Result<Self, PhysicsError> {
        let registry = metric.cut_registry();
        let all_rows = registry
            .map(|r| r.cut_face_constraints(metric, complex))
            .transpose()
            .map_err(|e| PhysicsError::TopologyError(format!("no-slip rows: {e}")))?
            .unwrap_or_default();
        let mut constraint = Self::staircase(complex, registry);
        if all_rows.is_empty() {
            return Ok(constraint);
        }
        let row_edges: BTreeSet<usize> = all_rows
            .iter()
            .flat_map(|r| r.entries().iter().map(|&(e, _)| e))
            .collect();
        let walls: BTreeSet<usize> = wall_tangential_edges(complex).collect();
        constraint
            .edges
            .retain(|e| walls.contains(e) || !row_edges.contains(e));
        constraint.body_pins.retain(|e| !row_edges.contains(e));
        // The no-penetration rows of a closed body are linearly dependent (the discrete
        // divergence-theorem identity `∮ n·u dA = 0`), which gives the KKT system a tiny eigenvalue
        // and floors the projection CG. They are also redundant: the body interior is pinned and
        // the projection is divergence-free over the wetted duals, so no flux crosses the surface.
        constraint.rows = all_rows
            .into_iter()
            .filter(|r| r.kind() == CutConstraintKind::Tangential)
            .collect();
        Ok(constraint)
    }

    /// The staircase constraint of `complex`: the axis-aligned wall-tangential edges and every edge
    /// of a solid cell ([`CutCellRegistry::solid_incident_edges`]), without cut-face rows.
    pub(in crate::solvers::dec) fn staircase<const D: usize>(
        complex: &LatticeComplex<D, R>,
        registry: Option<&CutCellRegistry<D, R>>,
    ) -> Self {
        let mut edges: Vec<usize> = wall_tangential_edges(complex).collect();
        let body_pins = registry
            .map(|r| r.solid_incident_edges(complex))
            .unwrap_or_default();
        edges.extend_from_slice(&body_pins);
        edges.sort_unstable();
        edges.dedup();
        Self {
            edges,
            body_pins,
            rows: Vec::new(),
        }
    }

    /// The constrained edge indices (cochain-coefficient order). Empty ⟺
    /// fully periodic; every consumer (the constrained projector, the
    /// constraint stage) is a no-op on an empty slice, keeping the periodic
    /// path bit-unchanged.
    pub(in crate::solvers::dec) fn edges(&self) -> &[usize] {
        &self.edges
    }

    /// Whether the immersed body is resolved at its surface.
    pub(in crate::solvers::dec) fn has_rows(&self) -> bool {
        !self.rows.is_empty()
    }

    /// The cut-face rows, written on the edges that can carry a flow. Empty unless the geometry
    /// carries a cut-cell registry with `Cut` cells.
    ///
    /// The edges of `pinned` are at rest, except those of `flowing`, which carry a prescribed flow.
    /// Any other edge is at rest when it is the only moving edge of a vertex, because the divergence
    /// vanishes there, and when it is the only moving edge of a row. An edge at rest adds nothing to a
    /// row, so every other row omits it, and a row without a moving edge is left out. The velocities
    /// the rows admit stay the same. The vertices of `reference` have no divergence condition.
    ///
    /// Where a body meets a no-slip wall, the edges at rest would otherwise couple the multipliers of
    /// the rows to the potential of single vertices, which then is no pressure.
    pub(in crate::solvers::dec) fn reduced_rows<const D: usize>(
        &self,
        complex: &LatticeComplex<D, R>,
        pinned: &[usize],
        flowing: &[usize],
        reference: &[usize],
    ) -> Vec<CutFaceConstraint<R>> {
        if self.rows.is_empty() {
            return Vec::new();
        }
        let mut at_rest = vec![false; complex.num_cells(1)];
        pinned.iter().for_each(|&e| at_rest[e] = true);
        flowing.iter().for_each(|&e| at_rest[e] = false);
        let boundary = complex.boundary_matrix(1);
        let (mut open, mut settled) = (self.rows.clone(), Vec::new());
        loop {
            let mut changed = false;
            for (vertex, range) in boundary.row_indices().windows(2).enumerate() {
                let edges = &boundary.col_indices()[range[0]..range[1]];
                let mut moving = edges.iter().filter(|&&e| !at_rest[e]);
                if let (Some(&edge), None) = (moving.next(), moving.next())
                    && !flowing.contains(&edge)
                    && !reference.contains(&vertex)
                {
                    at_rest[edge] = true;
                    changed = true;
                }
            }
            for row in core::mem::take(&mut open) {
                // A row counts only after the divergence has settled what follows from the rows
                // before it. A row that repeats that would make the projection singular.
                if changed {
                    open.push(row);
                    continue;
                }
                let entries = row.entries().iter().copied();
                let moving: Vec<_> = entries.filter(|&(e, _)| !at_rest[e]).collect();
                let single = match moving[..] {
                    [(edge, _)] if !flowing.contains(&edge) => Some(edge),
                    _ => None,
                };
                let row =
                    CutFaceConstraint::new(moving, row.target(), row.row_weight(), row.kind());
                if let Some(edge) = single {
                    at_rest[edge] = true;
                    changed = true;
                    settled.push(row);
                } else if !row.entries().is_empty() {
                    open.push(row);
                }
            }
            if !changed {
                settled.append(&mut open);
                return settled;
            }
        }
    }

    /// The pins that hold the body interior at rest, in ascending order.
    pub(in crate::solvers::dec) fn body_pins(&self) -> &[usize] {
        &self.body_pins
    }

    /// Takes the edges of a free-slip or outflow face out of the constraint. The pins of the body
    /// interior stay where the body reaches the face.
    pub(in crate::solvers::dec) fn release_wall(&mut self, slip: &[usize]) {
        let body = &self.body_pins;
        self.edges
            .retain(|e| !slip.contains(e) || body.binary_search(e).is_ok());
    }

    /// Takes edges out of the constraint that another condition prescribes.
    pub(in crate::solvers::dec) fn remove_edges(&mut self, prescribed: &[usize]) {
        self.edges.retain(|e| !prescribed.contains(e));
        self.body_pins.retain(|e| !prescribed.contains(e));
    }
}

/// The edges of `complex` tangential to an axis-aligned wall, in ascending order: an edge lies on a
/// boundary perpendicular to some other, non-periodic axis.
fn wall_tangential_edges<const D: usize, R: RealField>(
    complex: &LatticeComplex<D, R>,
) -> impl Iterator<Item = usize> {
    let (shape, periodic) = (*complex.shape(), *complex.periodic());
    complex
        .iter_cells(1)
        .enumerate()
        .filter(move |(_, cell)| {
            let axis = cell.orientation().trailing_zeros() as usize;
            let pos = cell.position();
            (0..D).any(|w| w != axis && !periodic[w] && (pos[w] == 0 || pos[w] + 1 == shape[w]))
        })
        .map(|(idx, _)| idx)
}
