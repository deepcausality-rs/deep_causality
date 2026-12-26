/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The force of the flow on an immersed body, from the solver's own momentum balance.
//!
//! The no-slip condition acts on the fluid through a reaction, the part of the rate that the
//! projection removes and the pressure gradient does not explain. That reaction, with the sign
//! reversed and summed over the body, is the friction force. It needs no velocity gradient at the
//! wall, so a boundary layer thinner than a cell does not hide it.
//!
//! # References
//! * M.-C. Lai, C. S. Peskin, "An Immersed Boundary Method with Formal Second-Order Accuracy and
//!   Reduced Numerical Viscosity," Journal of Computational Physics 160 (2000), 705–719, for the
//!   drag as the reversed sum of the force of an immersed boundary on the fluid, eq. (45). That
//!   force carries the pressure as well; here the pressure is a separate surface integral.
//! * G. K. Batchelor, "An Introduction to Fluid Dynamics," Cambridge University Press (1967), for
//!   the stress on a surface.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use deep_causality_physics::{PhysicsError, SolenoidalField, VelocityOneForm};
use deep_causality_topology::{ChainComplex, CutCell, CutCellRegistry, LatticeComplex};

use super::DecNsSolver;
use crate::solvers::dec::DecNsScalar;
use crate::solvers::dec::surface_force::{axis_spacing, sample_scalar};

impl<const D: usize, R: DecNsScalar> DecNsSolver<'_, D, R> {
    /// The force per unit density on the immersed body at the given state, as
    /// `(pressure, friction)`.
    ///
    /// * The pressure force is `−∮ p n dA` over the cut-face fragments, with the Bernoulli pressure
    ///   `B = p + ½|u|²` interpolated to the centroid of each fragment. The fluid is at rest there,
    ///   so `B` is the static pressure. The pressure has an arbitrary additive constant, and the
    ///   fragments of a curved body close only to the accuracy of its cut faces. Along every axis in
    ///   which the fragments bound the whole body, `p` is therefore taken relative to its mean over
    ///   them, and the constant drops out.
    /// * The friction force is the reversed reaction of the no-slip condition: per axis, the sum of
    ///   `M₁·h·(r − ∇B − ∂u/∂t)` over the edges the body constrains, where `r` is the rate before
    ///   the projection.
    ///
    /// Costs one CG solve.
    ///
    /// Limits:
    /// * A face of the body that coincides with a grid plane has no fragment, so its pressure is not
    ///   part of the result.
    /// * Where the body has such a face or touches a domain boundary, its fragments are an open
    ///   surface, and the pressure force normal to that face or boundary depends on the additive
    ///   constant of the pressure. A cylinder between two walls is open along its axis alone.
    /// * The reaction on an edge that the body shares with a domain wall counts as friction on the
    ///   body.
    /// * With [`Self::with_staircase_noslip`] the fluid is not at rest at the fragments, so both parts
    ///   are estimates.
    ///
    /// # Errors
    /// * `PhysicsError::PhysicalInvariantBroken` when the geometry carries no cut face.
    /// * `PhysicsError::TopologyError` when the projection does not converge or the geometry has
    ///   no single spacing per axis.
    /// * `PhysicsError::DimensionMismatch` when the state belongs to another lattice.
    pub fn body_force(&self, state: &SolenoidalField<R>) -> Result<([R; D], [R; D]), PhysicsError> {
        let registry = self
            .manifold
            .metric()
            .and_then(|m| m.cut_registry())
            .filter(|r| r.iter().any(|(_, cut)| !cut.fragments().is_empty()))
            .ok_or_else(|| {
                PhysicsError::PhysicalInvariantBroken(
                    "body_force: the geometry carries no immersed body with a cut face".into(),
                )
            })?;
        let complex = self.manifold.complex();
        let edges = state.as_one_form().len();
        if edges != complex.num_cells(1) {
            return Err(PhysicsError::DimensionMismatch(format!(
                "body_force: the state has {edges} edges, the lattice {}",
                complex.num_cells(1)
            )));
        }
        let dx = axis_spacing("body_force", self.manifold)?;
        let u = VelocityOneForm::from_raw(state.as_one_form().clone());
        let (reaction, potential) = self.rate.body_reaction(&u, &self.cg_options)?;

        let mut friction = [R::zero(); D];
        let mut reaction = reaction.into_iter().peekable();
        for (edge, cell) in complex.iter_cells(1).enumerate() {
            if let Some((_, value)) = reaction.next_if(|&(e, _)| e == edge) {
                let axis = cell.orientation().trailing_zeros() as usize;
                friction[axis] += value * dx[axis];
            }
        }

        let mut pressure = [R::zero(); D];
        let field: BTreeMap<[usize; D], R> = complex
            .iter_cells(0)
            .zip(potential.as_slice())
            .map(|(vertex, &b)| (*vertex.position(), b))
            .collect();
        let mut samples = Vec::new();
        let (mut area, mut weighted) = (R::zero(), R::zero());
        for fragment in registry.iter().flat_map(|(_, cut)| cut.fragments()) {
            let p = sample_scalar(&field, fragment.centroid(), &dx, complex, R::zero())?;
            area += fragment.area();
            weighted += p * fragment.area();
            samples.push((p, fragment));
        }
        let closed = closed_axes(registry, complex);
        let gauge = closed.map(|closed| {
            if closed && area > R::zero() {
                weighted / area
            } else {
                R::zero()
            }
        });
        for (p, fragment) in samples {
            let normal = fragment.outward_normal();
            for ((f, &n), &p0) in pressure.iter_mut().zip(normal).zip(&gauge) {
                *f -= (p - p0) * n * fragment.area();
            }
        }
        Ok((pressure, friction))
    }
}

/// Whether the cut-face fragments bound the body on both sides along each axis.
///
/// Two cells agree on the wetted fraction of the face they share unless a surface without a fragment
/// lies in it. The outside of the domain counts as fluid, so a body that reaches a boundary is open
/// there.
fn closed_axes<const D: usize, R: DecNsScalar>(
    registry: &CutCellRegistry<D, R>,
    complex: &LatticeComplex<D, R>,
) -> [bool; D] {
    let positions: Vec<[usize; D]> = complex.iter_cells(D).map(|c| *c.position()).collect();
    let cells: BTreeMap<[usize; D], &CutCell<D, R>> = registry
        .iter()
        .map(|(&cell, cut)| (positions[cell], cut))
        .collect();
    let wetted = |position: [usize; D], axis: usize, side: usize| {
        let aperture = cells.get(&position).map(|cut| cut.apertures()[axis][side]);
        aperture.unwrap_or(R::one())
    };
    let tolerance = R::epsilon().sqrt();
    core::array::from_fn(|axis| {
        let last = complex.shape()[axis] - 1;
        let periodic = complex.periodic()[axis];
        cells.keys().all(|&position| {
            [0, 1].into_iter().all(|side| {
                let at = position[axis];
                let next = match (side, periodic) {
                    (0, _) if at > 0 => Some(at - 1),
                    (0, true) => Some(last),
                    (1, true) => Some((at + 1) % (last + 1)),
                    // The last cell of an axis with walls ends at its last vertex.
                    (1, false) if at + 1 < last => Some(at + 1),
                    _ => None,
                };
                let across = next.map_or(R::one(), |next| {
                    let mut neighbour = position;
                    neighbour[axis] = next;
                    wetted(neighbour, axis, 1 - side)
                });
                (wetted(position, axis, side) - across).abs() <= tolerance
            })
        })
    })
}
