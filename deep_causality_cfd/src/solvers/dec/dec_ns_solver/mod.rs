/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The DEC-native incompressible Navier–Stokes solver: owns the
//! physics configuration, borrows the manifold, and exposes the projected
//! step, the run loops, initial-condition seeding, the opt-in pressure
//! diagnostic, and the force on an immersed body. See the parent module doc for the formulation.

mod body_force;
pub(in crate::solvers::dec) mod constraint_graph;
pub(in crate::solvers::dec) mod no_slip;
mod pressure;
mod run;
mod seed;
mod state_projection;
mod step;

use alloc::collections::BTreeMap;
use alloc::format;
use core::cell::OnceCell;
use deep_causality_topology::{
    ChainComplex, CutCellRegistry, HodgeDecomposeOptions, LatticeCell, LatticeComplex, Manifold,
};

use crate::solvers::dec::DecNsScalar;
use crate::solvers::dec::dec_ns_rate::{DecNsRate, require_metric};
use deep_causality_physics::BodyForceOneForm;
use deep_causality_physics::PhysicsError;
use state_projection::StateProjection;

/// The DEC Navier–Stokes solver on a lattice manifold, periodic or wall-bounded.
///
/// Constructed once per (manifold, ν, dt, forcing) configuration; the
/// constructor validates every per-step operator precondition through
/// [`DecNsRate::new`], caches the minimum edge length for the CFL guard,
/// and rejects a non-finite or non-positive `dt`. Safety factors and CG
/// options are adjusted through the builder methods.
#[derive(Debug)]
pub struct DecNsSolver<'m, const D: usize, R: DecNsScalar> {
    pub(super) rate: DecNsRate<'m, D, R>,
    pub(super) manifold: &'m Manifold<LatticeComplex<D, R>, R>,
    pub(super) dt: R,
    pub(super) cg_options: HodgeDecomposeOptions<R>,
    pub(super) cfl_advective: R,
    pub(super) cfl_diffusive: R,
    pub(super) dx_min: R,
    /// Prescribed edge values (edge index → edge integral): the
    /// inhomogeneous no-slip lift of a moving wall (Couette, the cavity
    /// lid) and the wall-normal values of an inflow. Empty by default;
    /// populated by [`Self::with_zones`] and [`Self::with_moving_wall`].
    /// Re-applied after every projection. The projector counts the flux of
    /// an inflow edge and none on a no-slip edge; [`StateProjection`]
    /// supplies the flux of a moving wall.
    pub(super) lift: Vec<(usize, R)>,
    /// The projection of the state for the current constraints and lift, or why no field meets them.
    /// Built on first use.
    state: OnceCell<Result<StateProjection<R>, PhysicsError>>,
}

impl<'m, const D: usize, R: DecNsScalar> DecNsSolver<'m, D, R> {
    /// Builds a solver for time step `dt` and viscosity `nu`, with an
    /// optional body force.
    ///
    /// # Errors
    /// * Every rejection of [`DecNsRate::new`] (dimension, metric, ν,
    ///   body-force length).
    /// * `PhysicsError::PhysicalInvariantBroken` when `dt` is not finite
    ///   or not strictly positive.
    pub fn new(
        manifold: &'m Manifold<LatticeComplex<D, R>, R>,
        nu: R,
        dt: R,
        body_force: Option<&BodyForceOneForm<R>>,
    ) -> Result<Self, PhysicsError> {
        let rate = DecNsRate::new(manifold, nu, body_force)?;

        if !dt.is_finite() || dt <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(format!(
                "DecNsSolver: dt must be finite and positive, got {dt}"
            )));
        }

        // Minimum edge length for the CFL guard, from the Regge geometry.
        let complex = manifold.complex();
        let metric = manifold
            .metric()
            // Coverage exemption: metric presence was validated by DecNsRate::new.
            .expect("metric presence validated by DecNsRate::new");
        let mut dx_min: Option<R> = None;
        for cell in complex.iter_cells(1) {
            let len = metric.cell_volume(complex, &cell);
            dx_min = Some(match dx_min {
                Some(m) if m <= len => m,
                _ => len,
            });
        }
        let dx_min = dx_min.ok_or_else(|| {
            PhysicsError::DimensionMismatch(
                "DecNsSolver: the lattice has no edges (empty shape)".into(),
            )
        })?;

        let default_safety = R::from_f64(0.9)
            // Coverage exemption: 0.9 lifts into every real field.
            .expect("0.9 lifts into R");

        Ok(Self {
            rate,
            manifold,
            dt,
            cg_options: HodgeDecomposeOptions::default(),
            cfl_advective: default_safety,
            cfl_diffusive: default_safety,
            dx_min,
            lift: alloc::vec::Vec::new(),
            state: OnceCell::new(),
        })
    }

    /// Builds a solver from a **composable boundary-zone set** (CFD Stage-4
    /// `add-boundary-zone-abstraction`) — the canonical surface for the explicit boundary
    /// actuators. The static zone composition is folded into the solver at construction: every
    /// zone's [`crate::solvers::dec::boundary::BoundaryZone::collect_rate_source`] forms the body
    /// force, and every zone's [`crate::solvers::dec::boundary::BoundaryZone::collect_lift`] (at
    /// step 0) forms the prescribed lift. Structural boundaries
    /// — wall no-slip and immersed cut bodies — are still derived automatically from the lattice
    /// and metric. A `()` zone set is the plain closed-domain solver.
    ///
    /// This is equivalent to (and bit-identical with) building the solver via [`Self::new`] with
    /// the composed body force and applying the composed moving-wall lift.
    ///
    /// # Errors
    /// * As [`Self::new`], plus every rejection of
    ///   [`crate::solvers::dec::boundary::BoundaryZone::validate`] and any failure validating the
    ///   composed body force.
    /// * `PhysicsError::DimensionMismatch` when a zone collects an edge or vertex index outside the
    ///   lattice.
    /// * `PhysicsError::NumericalInstability` when a prescribed edge value is not finite.
    /// * `PhysicsError::PhysicalInvariantBroken` when a prescribed inflow runs into an immersed body:
    ///   through an edge of the solid or a cut cell that the inflow alone keeps moving, or towards
    ///   vertices no flow can leave. A body behind the first cells of the inflow face is accepted.
    /// * `PhysicsError::PhysicalInvariantBroken` when the surface of an immersed body cuts a cell at
    ///   a wall that moves with a non-zero velocity.
    /// * `PhysicsError::PhysicalInvariantBroken` when the prescribed values contradict the no-slip
    ///   condition of an immersed body or the conservation of mass.
    pub fn with_zones<Z>(
        manifold: &'m Manifold<LatticeComplex<D, R>, R>,
        nu: R,
        dt: R,
        zones: Z,
    ) -> Result<Self, PhysicsError>
    where
        Z: crate::solvers::dec::boundary::BoundaryZone<D, R>,
    {
        Self::zoned(manifold, nu, dt, zones, false)
    }

    /// [`Self::with_zones`], with the staircase no-slip of [`Self::with_staircase_noslip`] when
    /// `staircase` is set. The prescribed values are then checked against the staircase, not against
    /// the cut faces.
    ///
    /// # Errors
    /// As [`Self::with_zones`].
    pub(in crate::solvers::dec) fn zoned<Z>(
        manifold: &'m Manifold<LatticeComplex<D, R>, R>,
        nu: R,
        dt: R,
        zones: Z,
        staircase: bool,
    ) -> Result<Self, PhysicsError>
    where
        Z: crate::solvers::dec::boundary::BoundaryZone<D, R>,
    {
        // The zones read edge lengths from the metric.
        require_metric("DecNsSolver", manifold)?;
        zones.validate(manifold)?;
        let n1 = manifold.complex().num_cells(1);

        // Fold the rate source (body force) over the zone set.
        let mut source = alloc::vec![R::zero(); n1];
        zones.collect_rate_source(manifold, &mut source);
        let body_force = if source.iter().any(|v| *v != R::zero()) {
            let tensor = deep_causality_tensor::CausalTensor::new(source, alloc::vec![n1])
                .expect("1-D tensor allocation cannot fail");
            Some(BodyForceOneForm::new(tensor, manifold)?)
        } else {
            None
        };

        let mut solver = Self::new(manifold, nu, dt, body_force.as_ref())?;

        // Fold the prescribed lift (static zones evaluate at step 0).
        let mut lift = alloc::vec::Vec::new();
        zones.collect_lift(manifold, 0, &mut lift);
        require_cells("prescribed value", "edge", lift.iter().map(|l| l.0), n1)?;
        require_finite_lift(&lift)?;
        // Of several values for one edge, the last holds.
        let lift: BTreeMap<usize, R> = lift.into_iter().collect();
        solver.lift = lift.into_iter().collect();

        // Fold the free-slip un-pin first (it shrinks the no-slip set), then the open-boundary
        // sets (inflow prescribed edges, outflow reference vertices) recompute the rate constraint.
        let mut slip = alloc::vec::Vec::new();
        zones.collect_slip_edges(manifold, &mut slip);
        require_cells("free-slip set", "edge", slip.iter().copied(), n1)?;

        // An edge on two wall faces (3D) lies on both walls, so it is freed only when both faces
        // are free-slip, that is when `slip` holds all their tangential edges.
        let edge_faces: alloc::vec::Vec<_> = manifold
            .complex()
            .iter_cells(1)
            .map(|cell| Self::wall_faces(manifold.complex(), &cell))
            .collect();
        slip.sort_unstable();
        let no_slip_faces: alloc::collections::BTreeSet<(usize, bool)> = edge_faces
            .iter()
            .enumerate()
            .filter(|(edge, _)| slip.binary_search(edge).is_err())
            .flat_map(|(_, faces)| faces.iter().copied())
            .collect();
        let no_slip_count = |edge: usize| {
            edge_faces.get(edge).map_or(0, |faces| {
                faces.iter().filter(|f| no_slip_faces.contains(f)).count()
            })
        };
        slip.retain(|&edge| {
            edge_faces.get(edge).is_some_and(|faces| faces.len() < 2) || no_slip_count(edge) == 0
        });
        solver.rate.apply_slip(&slip);

        // Fold the zone-supplied constrained edges. After the slip un-pin, so an explicitly
        // supplied constraint is not removed by a free-slip zone (union, per `recompute_constraints`).
        let mut constrained = alloc::vec::Vec::new();
        zones.collect_constrained_edges(manifold, &mut constrained);
        require_cells("constrained set", "edge", constrained.iter().copied(), n1)?;
        if !constrained.is_empty() {
            solver.rate.set_zone_constrained(constrained);
        }

        let mut prescribed = alloc::vec::Vec::new();
        zones.collect_prescribed_edges(manifold, &mut prescribed);
        require_cells("inflow set", "edge", prescribed.iter().copied(), n1)?;
        // Where two no-slip walls meet (3D), every edge that could carry an inflow away from the
        // face is pinned, so the inflow edge on that line keeps the wall value.
        prescribed.retain(|&edge| {
            let free = no_slip_count(edge) < 2;
            if !free {
                solver.lift.retain(|&(lifted, _)| lifted != edge);
            }
            free
        });
        let mut reference = alloc::vec::Vec::new();
        zones.collect_reference_vertices(manifold, &mut reference);
        let n0 = manifold.complex().num_cells(0);
        require_cells("outflow reference", "vertex", reference.iter().copied(), n0)?;
        if !prescribed.is_empty() || !reference.is_empty() {
            solver.rate.set_open_boundary(prescribed, reference);
        }
        if staircase {
            solver.rate.set_staircase_noslip();
        }
        solver.refuse_inflow_into_body()?;
        solver.state = OnceCell::new();
        solver.state_projection()?;

        Ok(solver)
    }

    /// Refuses an inflow that runs into the immersed body: an edge of the solid with a prescribed
    /// flow, and a cut cell where the prescribed values alone keep the fluid moving. When every edge
    /// of the cell along one axis is prescribed with a flow in the same direction, the fluid is at
    /// rest nowhere in the cell, so neither is it on the surface of the body. The staircase puts no
    /// condition on the surface, so only the edges of the solid count there.
    fn refuse_inflow_into_body(&self) -> Result<(), PhysicsError> {
        let inflow = self.rate.inflow_edges();
        let registry = self.manifold.metric().and_then(|m| m.cut_registry());
        let Some(registry) = registry.filter(|_| !inflow.is_empty()) else {
            return Ok(());
        };
        let complex = self.manifold.complex();
        let solid = registry.solid_incident_edges(complex);
        let edges: alloc::vec::Vec<LatticeCell<D>> = complex.iter_cells(1).collect();
        let refuse = |edge: usize| {
            Err(PhysicsError::PhysicalInvariantBroken(format!(
                "DecNsSolver: the prescribed inflow runs into the immersed body at edge {edge}; \
                 move the body away from the inflow face"
            )))
        };
        // The flow and the index of each inflow edge, by axis and position.
        let mut inflow_at = BTreeMap::new();
        for &(edge, u) in &self.lift {
            if inflow.binary_search(&edge).is_err() || u == R::zero() {
                continue;
            }
            if solid.binary_search(&edge).is_ok() {
                return refuse(edge);
            }
            let axis = edges[edge].orientation().trailing_zeros() as usize;
            inflow_at.insert((axis, *edges[edge].position()), (u, edge));
        }
        if !self.rate.no_slip().has_rows() {
            return Ok(());
        }
        for at in Self::surface_cells(complex, registry) {
            for axis in 0..D {
                let flows: Option<alloc::vec::Vec<(R, usize)>> =
                    Self::cell_edges(complex, &at, axis)
                        .map(|position| inflow_at.get(&(axis, position)).copied())
                        .collect();
                if let Some(flows) = flows
                    && (flows.iter().all(|f| f.0 > R::zero())
                        || flows.iter().all(|f| f.0 < R::zero()))
                {
                    return refuse(flows[0].1);
                }
            }
        }
        Ok(())
    }

    /// Refuses a moving wall whose edges `walls` belong to a cell that the surface of the body cuts.
    /// The condition on the surface extrapolates the speed of the wall to the lines inside the body,
    /// without a bound as the gap closes.
    fn refuse_wall_at_body(&self, walls: &[(usize, R)]) -> Result<(), PhysicsError> {
        let registry = self.manifold.metric().and_then(|m| m.cut_registry());
        let Some(registry) = registry.filter(|_| !walls.is_empty()) else {
            return Ok(());
        };
        let complex = self.manifold.complex();
        let edges: alloc::vec::Vec<LatticeCell<D>> = complex.iter_cells(1).collect();
        let moving: alloc::collections::BTreeSet<(usize, [usize; D])> = walls
            .iter()
            .map(|&(edge, _)| {
                let axis = edges[edge].orientation().trailing_zeros() as usize;
                (axis, *edges[edge].position())
            })
            .collect();
        for at in Self::surface_cells(complex, registry) {
            let touches = |axis| {
                Self::cell_edges(complex, &at, axis)
                    .any(|position| moving.contains(&(axis, position)))
            };
            if (0..D).any(touches) {
                return Err(PhysicsError::PhysicalInvariantBroken(format!(
                    "DecNsSolver: the immersed body leaves a gap thinner than a cell at the moving wall, \
                     in the cell at {at:?}; refine the grid or move the body away from the wall"
                )));
            }
        }
        Ok(())
    }

    /// The positions of the top cells that the surface of the body cuts.
    fn surface_cells(
        complex: &LatticeComplex<D, R>,
        registry: &CutCellRegistry<D, R>,
    ) -> impl Iterator<Item = [usize; D]> {
        let cells = complex.iter_cells(D).enumerate();
        cells.filter_map(|(id, cell)| {
            let cut = registry.get(id)?;
            (!cut.fragments().is_empty()).then(|| *cell.position())
        })
    }

    /// The positions of the edges along `axis` of the top cell at `cell`.
    fn cell_edges(
        complex: &LatticeComplex<D, R>,
        cell: &[usize; D],
        axis: usize,
    ) -> impl Iterator<Item = [usize; D]> {
        let corners = (0..1usize << D).filter(move |corner| (corner >> axis) & 1 == 0);
        corners.map(move |corner| {
            core::array::from_fn(|a| {
                let p = cell[a] + ((corner >> a) & 1);
                if complex.periodic()[a] && p == complex.shape()[a] {
                    0
                } else {
                    p
                }
            })
        })
    }

    /// The lattice wall faces `cell` (an edge) is tangential to, as `(wall axis, max side)`.
    fn wall_faces(
        complex: &LatticeComplex<D, R>,
        cell: &LatticeCell<D>,
    ) -> alloc::vec::Vec<(usize, bool)> {
        let axis = cell.orientation().trailing_zeros() as usize;
        (0..D)
            .filter(|&w| w != axis && !complex.periodic()[w])
            .filter_map(|w| match cell.position()[w] {
                0 => Some((w, false)),
                p if p + 1 == complex.shape()[w] => Some((w, true)),
                _ => None,
            })
            .collect()
    }

    /// Prescribes a moving wall: the wall perpendicular to `wall_axis` (the
    /// `max_side` face when true, the zero face otherwise) carries the
    /// tangential `velocity` — the inhomogeneous no-slip condition of
    /// Couette flow and the lid-driven cavity. The lift values are edge
    /// integrals (`velocity[a] · edge length`) on that wall's tangential
    /// edges; they are held exactly at every step boundary while the
    /// remaining wall edges stay pinned to zero.
    ///
    /// The call sets the velocity of this wall only: a second call for the
    /// same wall replaces the first, and the prescribed values of every
    /// other boundary stay in place. An edge shared by two walls (3D) takes
    /// the value of the later call.
    ///
    /// The flux along the wall enters the conservation of mass. The gap between the wall and an
    /// immersed body has to hold at least one cell that the surface of the body does not cut, unless
    /// the velocity is zero. The staircase no-slip has no such limit; call
    /// [`Self::with_staircase_noslip`] before this method.
    ///
    /// # Errors
    /// * `PhysicsError::DimensionMismatch` when `wall_axis ≥ D`.
    /// * `PhysicsError::PhysicalInvariantBroken` when `wall_axis` is
    ///   periodic (no wall to move) or when the velocity has a non-zero
    ///   wall-normal component.
    /// * `PhysicsError::PhysicalInvariantBroken` when the velocity is not zero and the surface of an
    ///   immersed body cuts a cell at the wall.
    /// * `PhysicsError::PhysicalInvariantBroken` when the wall velocity contradicts the no-slip
    ///   condition of an immersed body or the conservation of mass.
    /// * `PhysicsError::NumericalInstability` when the velocity or its integral
    ///   along an edge is not finite.
    pub fn with_moving_wall(
        mut self,
        wall_axis: usize,
        max_side: bool,
        velocity: [R; D],
    ) -> Result<Self, PhysicsError> {
        let complex = self.manifold.complex();
        Self::validate_moving_wall(complex.periodic(), wall_axis, &velocity)?;

        let metric = self
            .manifold
            .metric()
            // Coverage exemption: metric presence validated by DecNsRate::new.
            .expect("metric presence validated by DecNsRate::new");
        let shape = complex.shape();
        let wall_pos = if max_side { shape[wall_axis] - 1 } else { 0 };
        // Ascending, so the membership test below is a binary search.
        let mut wall_edges = alloc::vec::Vec::new();
        let mut wall_lift = alloc::vec::Vec::new();
        for (idx, cell) in complex.iter_cells(1).enumerate() {
            let axis = cell.orientation().trailing_zeros() as usize;
            if axis == wall_axis || cell.position()[wall_axis] != wall_pos {
                continue;
            }
            wall_edges.push(idx);
            if velocity[axis] != R::zero() {
                let length = metric.cell_volume(complex, &cell);
                wall_lift.push((idx, velocity[axis] * length));
            }
        }
        require_finite_lift(&wall_lift)?;
        let before: BTreeMap<usize, R> = self.lift.iter().copied().collect();
        self.lift
            .retain(|(edge, _)| wall_edges.binary_search(edge).is_err());
        self.lift.extend(wall_lift);
        if before != self.lift.iter().copied().collect() {
            self.state = OnceCell::new();
        }
        self.state_projection()?;
        Ok(self)
    }

    /// The checks of [`Self::with_moving_wall`] that need only the periodicity of the lattice.
    pub(crate) fn validate_moving_wall(
        periodic: &[bool; D],
        wall_axis: usize,
        velocity: &[R; D],
    ) -> Result<(), PhysicsError> {
        if wall_axis >= D {
            return Err(PhysicsError::DimensionMismatch(format!(
                "with_moving_wall: wall axis {wall_axis} out of range for D = {D}"
            )));
        }
        if periodic[wall_axis] {
            return Err(PhysicsError::PhysicalInvariantBroken(format!(
                "with_moving_wall: axis {wall_axis} is periodic — there is no wall to move"
            )));
        }
        if velocity.iter().any(|v| !v.is_finite()) {
            return Err(PhysicsError::NumericalInstability(
                "with_moving_wall: velocity must be finite".into(),
            ));
        }
        if velocity[wall_axis] != R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(format!(
                "with_moving_wall: the wall-normal velocity component (axis {wall_axis}) \
                 must be zero — wall-normal flux is the projection's Neumann condition"
            )));
        }
        Ok(())
    }

    /// Replaces the projection CG options (tolerance, iteration budget). Without a budget, a
    /// projection takes at most 1000 iterations, or 10000 where the no-slip condition of an immersed
    /// body has cut-face rows.
    pub fn with_cg_options(mut self, opts: HodgeDecomposeOptions<R>) -> Self {
        self.cg_options = opts;
        self
    }

    /// Enable projection **warm start**: each per-stage Leray solve seeds its CG with the previous
    /// solve's potential, which converges in far fewer iterations as the flow develops and the
    /// per-step right-hand side stops changing. Off by default; the marched result is identical to
    /// the cold path within the CG tolerance.
    pub fn with_warm_start(mut self) -> Self {
        self.rate.set_warm_start(true);
        self
    }

    /// Use the **staircase** immersed no-slip instead of the (default) aperture-resolved cut-face
    /// rows — the validation-comparison / fallback path. The body geometry (cut volumes, apertures,
    /// cut star) is unchanged; only the no-slip mechanism flips, so a side-by-side run isolates the
    /// effect of the aperture-resolved wall on shedding / Strouhal / drag.
    ///
    /// Edges that a zone set released ([`Self::with_zones`]: free-slip and outflow faces, inflow
    /// edges) stay released, except the edges of the body on a free-slip or outflow face, which stay
    /// pinned. Without `Cut` cells the call changes nothing.
    ///
    /// [`Self::with_zones`] and [`Self::with_moving_wall`] check the prescribed values against the cut
    /// faces, before this call can drop them. A `DecNsConfig` with `staircase_noslip` checks them
    /// against the staircase.
    pub fn with_staircase_noslip(mut self) -> Self {
        self.rate.set_staircase_noslip();
        self.state = OnceCell::new();
        self
    }

    /// Opt into the spectral evaluation of the viscous term (fully
    /// periodic uniform lattices only; the `spectral-diffusion`
    /// capability). Off by default — the validation ladder gates any
    /// future default-on.
    ///
    /// # Errors
    /// `PhysicsError::TopologyError` when the lattice is not fully
    /// periodic, the metric carries no per-axis Euclidean spacings, or it
    /// has cut cells.
    pub fn with_spectral_diffusion(mut self) -> Result<Self, PhysicsError> {
        self.rate = self.rate.with_spectral_diffusion()?;
        Ok(self)
    }

    /// Replaces the CFL safety factors (advective, diffusive).
    ///
    /// # Errors
    /// `PhysicsError::PhysicalInvariantBroken` when either factor is not
    /// finite or not strictly positive.
    pub fn with_cfl_factors(mut self, advective: R, diffusive: R) -> Result<Self, PhysicsError> {
        if !advective.is_finite()
            || advective <= R::zero()
            || !diffusive.is_finite()
            || diffusive <= R::zero()
        {
            return Err(PhysicsError::PhysicalInvariantBroken(format!(
                "DecNsSolver: CFL safety factors must be finite and positive, \
                 got advective {advective}, diffusive {diffusive}"
            )));
        }
        self.cfl_advective = advective;
        self.cfl_diffusive = diffusive;
        Ok(self)
    }

    /// The configured time step.
    pub fn dt(&self) -> R {
        self.dt
    }

    /// The configured kinematic viscosity.
    pub fn nu(&self) -> R {
        self.rate.nu()
    }

    /// The minimum lattice edge length the CFL guard divides by.
    pub fn dx_min(&self) -> R {
        self.dx_min
    }

    /// The rate field (for direct RHS evaluation, e.g. cross-validation).
    pub fn rate(&self) -> &DecNsRate<'m, D, R> {
        &self.rate
    }
}

/// Refuses a cell index a boundary zone collected outside the lattice.
fn require_cells(
    what: &str,
    cell: &str,
    indices: impl IntoIterator<Item = usize>,
    count: usize,
) -> Result<(), PhysicsError> {
    match indices.into_iter().find(|&i| i >= count) {
        Some(i) => Err(PhysicsError::DimensionMismatch(format!(
            "DecNsSolver: the {what} names {cell} {i}, the lattice has {count}"
        ))),
        None => Ok(()),
    }
}

/// Refuses a prescribed edge value that is not finite.
fn require_finite_lift<R: DecNsScalar>(lift: &[(usize, R)]) -> Result<(), PhysicsError> {
    match lift.iter().find(|(_, value)| !value.is_finite()) {
        Some((edge, value)) => Err(PhysicsError::NumericalInstability(format!(
            "DecNsSolver: the prescribed value of edge {edge} is not finite, got {value}"
        ))),
        None => Ok(()),
    }
}
