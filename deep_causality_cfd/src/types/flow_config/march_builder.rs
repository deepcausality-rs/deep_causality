/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `MarchConfigBuilder` — the fluent builder for a [`MarchConfig`] container. Accumulates owned
//! specs and validates at `build()` (the required mesh + solver). Started by
//! [`CfdConfigBuilder::march`](crate::CfdConfigBuilder); the built config is composed and run by
//! the [`CfdFlow`](crate::CfdFlow) DSL.
//!
//! **Where the type-state is, and where it is not.** The composition axes carry real type-state:
//! [`zones`](MarchConfigBuilder::zones) and [`couple`](MarchConfigBuilder::couple) each return a
//! builder of a *different* type (`Z` and `C` change), so the boundary-zone tuple and the coupling
//! stack are fixed in the type before the build. The required scalar sections are not. `mesh` and
//! `solver` are `Option` fields checked inside [`build`](MarchConfigBuilder::build), which is why
//! `build` returns a `Result`: a forgotten `.mesh(..)` is a runtime error, not a compile error.
//! [`CfdConfigBuilder::dec_ns`](crate::CfdConfigBuilder::dec_ns) in `src/solvers/` is the
//! contrasting pattern. Its
//! `DecNsConfigNeedsViscosity` → `DecNsConfigNeedsTimeStep` → `DecNsConfigReady` chain makes the
//! terminal `build` reachable only once every required field is set, leaving `build` to validate
//! values rather than presence.

use crate::CfdScalar;
use crate::solvers::DecNsConfig;
use crate::solvers::dec::{BoundaryZone, DecNsSolver};
use crate::types::flow::PhysicsStage;
use crate::types::flow_config::march_config::{MarchConfig, MarchStop};
use crate::types::flow_config::{Mesh, Observe, Seed, validate};
use deep_causality_physics::PhysicsError;

/// Fluent builder for a [`MarchConfig`]. The boundary-zone tuple `Z` (default `()`) is set via
/// [`MarchConfigBuilder::zones`] and the between-step coupling `C` (default `()`) via
/// [`MarchConfigBuilder::couple`]; each transitions the builder type.
pub struct MarchConfigBuilder<
    const D: usize,
    R: CfdScalar,
    Z: BoundaryZone<D, R>,
    C: PhysicsStage<D, R>,
> {
    name: String,
    mesh: Option<Mesh<D, R>>,
    solver: Option<DecNsConfig<R>>,
    moving_wall: Option<(usize, bool, [R; D])>,
    seed: Seed,
    stop: MarchStop<R>,
    observe: Observe<D, R>,
    zones: Z,
    coupling: C,
    coupled_scalars: Vec<(String, R)>,
}

impl<const D: usize, R: CfdScalar> MarchConfigBuilder<D, R, (), ()> {
    pub(crate) fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mesh: None,
            solver: None,
            moving_wall: None,
            seed: Seed::Rest,
            stop: MarchStop::Fixed(0),
            observe: Observe::default(),
            zones: (),
            coupling: (),
            coupled_scalars: Vec::new(),
        }
    }
}

impl<const D: usize, R: CfdScalar, Z: BoundaryZone<D, R>, C: PhysicsStage<D, R>>
    MarchConfigBuilder<D, R, Z, C>
{
    /// Set the composable boundary-zone tuple (e.g.
    /// `(Inflow, (Outflow, (SlipWall, SlipWall)))`). Transitions the builder type.
    pub fn zones<Z2: BoundaryZone<D, R>>(self, zones: Z2) -> MarchConfigBuilder<D, R, Z2, C> {
        MarchConfigBuilder {
            name: self.name,
            mesh: self.mesh,
            solver: self.solver,
            moving_wall: self.moving_wall,
            seed: self.seed,
            stop: self.stop,
            observe: self.observe,
            zones,
            coupling: self.coupling,
            coupled_scalars: self.coupled_scalars,
        }
    }

    /// Register a between-step multi-physics coupling (the `.couple` seam). The coupling runs once
    /// per step *around* the CFD step, reading the fluid state and driving the per-step ambient
    /// (e.g. `ν(T)`). Transitions the builder type.
    pub fn couple<C2: PhysicsStage<D, R>>(self, coupling: C2) -> MarchConfigBuilder<D, R, Z, C2> {
        MarchConfigBuilder {
            name: self.name,
            mesh: self.mesh,
            solver: self.solver,
            moving_wall: self.moving_wall,
            seed: self.seed,
            stop: self.stop,
            observe: self.observe,
            zones: self.zones,
            coupling,
            coupled_scalars: self.coupled_scalars,
        }
    }

    /// Seed a uniform initial coupled scalar field (e.g. a starting `"temperature"`), sized to the
    /// number of cells at materialization. Stages read and evolve it between steps.
    pub fn coupled_scalar(mut self, name: impl Into<String>, value: R) -> Self {
        self.coupled_scalars.push((name.into(), value));
        self
    }

    /// The mesh / domain (required).
    pub fn mesh(mut self, mesh: Mesh<D, R>) -> Self {
        self.mesh = Some(mesh);
        self
    }

    /// The DEC solver configuration (required).
    pub fn solver(mut self, config: DecNsConfig<R>) -> Self {
        self.solver = Some(config);
        self
    }

    /// A prescribed moving wall on `axis` (the far face when `max_side`) carrying the tangential
    /// `velocity` — applied via the solver's `with_moving_wall`.
    pub fn moving_wall(mut self, axis: usize, max_side: bool, velocity: [R; D]) -> Self {
        self.moving_wall = Some((axis, max_side, velocity));
        self
    }

    /// Convenience: drive the y-max face tangentially — the lid-driven cavity lid.
    pub fn lid(self, velocity: [R; D]) -> Self {
        self.moving_wall(1, true, velocity)
    }

    /// The initial condition (default `Seed::Rest`).
    pub fn seed(mut self, seed: Seed) -> Self {
        self.seed = seed;
        self
    }

    /// March a fixed number of steps.
    pub fn march_for(mut self, steps: usize) -> Self {
        self.stop = MarchStop::Fixed(steps);
        self
    }

    /// March until the step-to-step kinetic-energy change drops below `tol` (steady state), or
    /// `max_steps` is reached.
    pub fn march_until_steady(mut self, tol: R, max_steps: usize) -> Self {
        self.stop = MarchStop::Steady { tol, max_steps };
        self
    }

    /// The diagnostics to collect.
    pub fn observe(mut self, observe: Observe<D, R>) -> Self {
        self.observe = observe;
        self
    }

    /// Finalize the configuration, validating the required pieces.
    ///
    /// # Errors
    /// `PhysicsError::DimensionMismatch` when the mesh is missing;
    /// `PhysicsError::PhysicalInvariantBroken` when the solver config is missing, the steady-state
    /// tolerance is not finite and non-negative, the drag reference speed or `½·u_ref²·2r` of the
    /// body is not finite and positive, or a coupled scalar is not finite; every rejection of
    /// [`Mesh::manifold`] that needs no lattice; every rejection of
    /// [`DecNsSolver::with_moving_wall`] that needs no edge lengths; and every seed that does not
    /// fit the dimension, the lattice or the scalar type.
    pub fn build(self) -> Result<MarchConfig<D, R, Z, C>, PhysicsError> {
        let mesh = self.mesh.ok_or_else(|| {
            PhysicsError::DimensionMismatch("CfdConfigBuilder::march: a mesh is required".into())
        })?;
        let solver = self.solver.ok_or_else(|| {
            PhysicsError::PhysicalInvariantBroken(
                "CfdConfigBuilder::march: a solver config is required".into(),
            )
        })?;
        mesh.validate()?;
        let (shape, periodic) = mesh.lattice();
        if let Some((axis, _, velocity)) = &self.moving_wall {
            DecNsSolver::<D, R>::validate_moving_wall(periodic, *axis, velocity)?;
        }
        self.seed.validate::<D, R>(shape, periodic)?;
        validate::march_stop(&self.stop)?;
        if let Some(u_ref) = self.observe.drag {
            validate::positive("CfdConfigBuilder::march: the drag reference speed", u_ref)?;
            if let Some(length) = mesh.frontal_length() {
                validate::force_reference(
                    "CfdConfigBuilder::march: the drag reference ½·u_ref²·2r",
                    u_ref,
                    length,
                )?;
            }
        }
        for (name, value) in &self.coupled_scalars {
            validate::finite(&format!("CfdConfigBuilder::march: \"{name}\""), *value)?;
        }
        Ok(MarchConfig::new(
            self.name,
            mesh,
            solver,
            self.moving_wall,
            self.seed,
            self.stop,
            self.observe,
            self.zones,
            self.coupling,
            self.coupled_scalars,
        ))
    }
}
