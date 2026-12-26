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

use deep_causality_physics::{PhysicsError, SolenoidalField, VelocityOneForm};
use deep_causality_topology::ChainComplex;

use super::DecNsSolver;
use crate::solvers::dec::DecNsScalar;
use crate::solvers::dec::surface_force::{axis_spacing, sample_scalar};

impl<const D: usize, R: DecNsScalar> DecNsSolver<'_, D, R> {
    /// The force per unit density on the immersed body at the given state, as
    /// `(pressure, friction)`.
    ///
    /// * The pressure force is `−∮ p n dA` over the cut-face fragments, with the Bernoulli pressure
    ///   `B = p + ½|u|²` interpolated to the centroid of each fragment. The fluid is at rest there,
    ///   so `B` is the static pressure.
    /// * The friction force is the reversed reaction of the no-slip condition: per axis, the sum of
    ///   `M₁·h·(r − ∇B − ∂u/∂t)` over the edges the body constrains, where `r` is the rate before
    ///   the projection.
    ///
    /// Costs one CG solve.
    ///
    /// Limits:
    /// * A face of the body that coincides with a grid plane has no fragment, so its pressure is not
    ///   part of the result.
    /// * Where the body touches a domain boundary its fragments are an open surface, and the pressure
    ///   force depends on the additive constant of the pressure.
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
        for fragment in registry.iter().flat_map(|(_, cut)| cut.fragments()) {
            let p = sample_scalar(&field, fragment.centroid(), &dx, complex, R::zero())?;
            for (f, &n) in pressure.iter_mut().zip(fragment.outward_normal()) {
                *f -= p * n * fragment.area();
            }
        }
        Ok((pressure, friction))
    }
}
