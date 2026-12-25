/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::CfdScalar;
use crate::solvers::dec::DecNsRate;
use crate::traits::FluidTheory;
use crate::types::Ambient;
use deep_causality_physics::{PhysicsError, VelocityOneForm};
use deep_causality_topology::HodgeDecomposeOptions;

/// The DEC-native incompressible Navier–Stokes regime as a [`FluidTheory`].
///
/// Wraps the validated [`DecNsRate`] together with the projection options the
/// rate's per-step CG solve needs, so the field-level rate matches the
/// `rate(state, ambient)` seam. The manifold borrow lives inside the rate (the
/// theory is materialized bound to the manifold at run time), keeping the
/// `FluidTheory` trait itself `'m`-free.
#[derive(Debug)]
pub struct DecIncompressible<'m, const D: usize, R: CfdScalar> {
    rate: DecNsRate<'m, D, R>,
    opts: HodgeDecomposeOptions<R>,
}

impl<'m, const D: usize, R: CfdScalar> DecIncompressible<'m, D, R> {
    /// Build the theory from a validated rate and the projection options.
    pub fn new(rate: DecNsRate<'m, D, R>, opts: HodgeDecomposeOptions<R>) -> Self {
        Self { rate, opts }
    }

    /// The underlying DEC rate.
    pub fn rate(&self) -> &DecNsRate<'m, D, R> {
        &self.rate
    }
}

impl<'m, const D: usize, R: CfdScalar> FluidTheory<R> for DecIncompressible<'m, D, R> {
    type State = VelocityOneForm<R>;
    type Ambient = Ambient<R>;

    /// `P(−½[i_u(du♭) − G*_ω u] − ν Δ_dR u♭ + g♭)` at the ambient `ν`, with the
    /// skew-symmetrized convective term (see [`DecNsRate`]). The ambient is read
    /// once per call (between `Rk4` steps); with a constant ambient this is
    /// bit-identical to the construction-fixed rate.
    ///
    /// **Only `ν` is taken from the ambient.** `g♭` is the body force fixed on the rate kernel at
    /// construction; `Ambient::set_body_force` is **not** consulted here, so a coupling stage that drives
    /// the ambient body force will not change what this rate returns. See `Ambient::set_body_force`.
    ///
    /// # Errors
    /// [`PhysicsError::PhysicalInvariantBroken`] if the ambient `ν` is negative or not finite, in which
    /// case the rate keeps its previous `ν`; propagates a failure of the projection.
    fn rate(
        &self,
        state: &VelocityOneForm<R>,
        ambient: &Ambient<R>,
    ) -> Result<VelocityOneForm<R>, PhysicsError> {
        let nu = *ambient.nu();
        if !nu.is_finite() || nu < R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "DecIncompressible: the ambient viscosity must be finite and non-negative".into(),
            ));
        }
        self.rate.set_nu(nu);
        self.rate.eval_projected(state, &self.opts)
    }
}
