/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The DEC right-hand side of incompressible Navier–Stokes in rotational
//! (Lamb) form under Leray projection:
//! `P(−½[i_u(du♭) − G*_ω u] − ν Δ_dR u♭ + g♭)`.
//!
//! The convective term is **skew-symmetrized** (the dec-ns-stability fix):
//! `conv' = ½[G_ω u − G*_ω u]` with `G_ω : x ↦ i_x du♭` (so `G_ω u = i_u(du♭)`)
//! and `G*_ω` its M-adjoint, giving `⟨u, conv'⟩_M = 0` identically. The
//! uncorrected Lamb gather `i_u(du♭)` alone injects energy in under-resolved
//! turbulent regimes. Both the fused and generic assemblies march this skew form; the raw
//! gather is not a marched or exposed surface.
//!
//! The projector sits **inside** the rate (the governing equation of
//! `cfd-gap.md` §2), so the ODE the integrator marches is exactly the
//! projected dynamics on the divergence-free subspace — there is no
//! splitting error and no per-step energy discard. The unprojected
//! assembly is exposed separately for cross-validation and the pressure
//! diagnostic.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use core::cell::{Cell, OnceCell, RefCell};
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensor;

use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutFaceConstraint, DecStencilTables, HasHodgeStar,
    HodgeDecomposeOptions, LatticeComplex, LerayProjection, Manifold,
};

use crate::solvers::dec::DecNsScalar;
use crate::solvers::dec::dec_ns_solver::constraint_graph::ConstraintGraph;
use crate::solvers::dec::dec_ns_solver::no_slip::NoSlipConstraint;
use crate::solvers::dec::spectral_diffusion::SpectralDiffusion;
use deep_causality_physics::BodyForceOneForm;
use deep_causality_physics::PhysicsError;
use deep_causality_physics::VelocityOneForm;

/// The CG iterations a projection with cut-face rows may take when the caller sets no budget.
const CUT_FACE_CG_ITERATIONS: usize = 10_000;

/// Values on some of the edges: `(edge index, value)`.
type EdgeValues<R> = Vec<(usize, R)>;

/// The rate field `u♭ ↦ −½[i_u(du♭) − G*_ω u] − ν Δ_dR u♭ + g♭` on a
/// metric-bearing lattice manifold, periodic or wall-bounded. The convective term is the
/// skew-symmetrized `conv' = ½[G_ω u − G*_ω u]` (the dec-ns-stability fix;
/// see the module doc), not the raw Lamb gather `i_u(du♭)`.
///
/// Construction validates every operator precondition — metric present,
/// lattice dimension at least 2 (the convective term needs grade-2 cells),
/// body-force edge count matching the lattice, `ν` finite and
/// non-negative — so that [`eval_unprojected`](Self::eval_unprojected) is
/// **infallible** (`Fn(&S) -> S`). Internal operator `Result`s are
/// unwrapped against these construction-time invariants; each unwrap
/// documents the invariant that makes it unreachable.
///
/// [`eval_projected`](Self::eval_projected) stays fallible: the Leray projection
/// runs a CG solve that can exhaust its iteration budget. `DecNsSolver::step`
/// adapts it to the `Fn(&S) -> S` shape `deep_causality_calculus::Rk4` requires by
/// parking a stage failure in a deferred slot and short-circuiting at the step
/// boundary.
///
/// The viscous sign follows the Stage 0 pin: on a flat torus the
/// Hodge–de Rham Laplacian satisfies `Δ_dR = −∇²`, so the physical
/// diffusion `+ν∇²u` enters as `−ν Δ_dR u♭`.
///
/// Each evaluation applies the operators directly on the marching field
/// through the topology crate's `_of` variants — no scratch manifold and
/// no data-slab copy per stage; the memoized sparse matrices are shared
/// through the borrowed manifold.
#[derive(Debug)]
pub struct DecNsRate<'m, const D: usize, R: DecNsScalar> {
    manifold: &'m Manifold<LatticeComplex<D, R>, R>,
    /// Kinematic viscosity. Interior-mutable so a coupling stage or a dynamic-law
    /// counterfactual can drive `ν` *between* steps through the `Ambient` channel
    /// ([`Self::set_nu`]); the `Rk4` stages read it. With no coupling it stays at
    /// the constructed value, so the march is bit-identical to a fixed-`ν` build.
    nu: Cell<R>,
    body_force: Option<CausalTensor<R>>,
    /// Edge count cached at construction (the marching state's length).
    n1: usize,
    /// Compiled stencil engine (tables + reusable workspace). `Some` by
    /// default — the fused streaming path, equivalence-gated against the
    /// generic composition; `None` evaluates through the generic
    /// compositional operators (the oracle path, kept for
    /// cross-validation and benchmarking via
    /// [`Self::with_generic_assembly`]).
    engine: Option<StencilEngine<R>>,
    /// Opt-in spectral viscous evaluation (fully periodic lattices only;
    /// the `spectral-diffusion` capability). `None` by default.
    spectral: Option<SpectralDiffusion<R>>,
    /// Wall-tangential edges the no-slip condition pins to zero (the
    /// no-slip-viscous capability). Empty on fully periodic lattices, where
    /// every projection runs the unconstrained (spectral-dispatch) path
    /// bit-unchanged; on wall-bounded lattices `project_raw` routes through
    /// the constrained Leray projector instead.
    no_slip: NoSlipConstraint<R>,
    /// The rows of the immersed body for the per-stage projection, reduced to the edges that can move
    /// ([`NoSlipConstraint::reduced_rows`]) and linearly independent
    /// ([`ConstraintGraph::independent_rows`]). Built on first use.
    cut_face_rows: OnceCell<Vec<CutFaceConstraint<R>>>,
    /// The edges a free-slip or outflow face released from the no-slip set.
    slip_edges: Vec<usize>,
    /// Open-boundary inflow edges (a prescribed Dirichlet velocity): pinned to zero **rate** in
    /// the per-stage projection (so the velocity holds its prescribed value), and flux-counted in
    /// the velocity re-entry projection. Empty on closed domains.
    inflow_edges: alloc::vec::Vec<usize>,
    /// Open-boundary outflow pressure-reference vertices for the velocity re-entry projection.
    /// Empty on closed domains.
    reference_vertices: alloc::vec::Vec<usize>,
    /// Constrained edges supplied by a boundary-zone set through
    /// `BoundaryZone::collect_constrained_edges`. Empty unless a zone implements that hook; no
    /// shipped zone does.
    zone_constrained: alloc::vec::Vec<usize>,
    /// The per-stage rate constraint set `no_slip ∪ inflow ∪ zone_constrained` (the rate is pinned
    /// to zero on all three). Equals `no_slip.edges()` on closed domains with no zone-supplied
    /// constraints, so `project_raw` is bit-identical there.
    rate_constrained: alloc::vec::Vec<usize>,
    /// Opt-in projection warm start. Off by default, so `project_raw` is bit-identical to the
    /// cold path; on, the previous solve's potential (cached in `proj_warm`) seeds the CG, which
    /// converges in far fewer iterations for the slowly varying per-step right-hand side.
    warm_start: bool,
    /// The last projection potential, reused as the warm-start guess. `None` until the first solve.
    proj_warm: RefCell<Option<alloc::vec::Vec<R>>>,
    /// The last aperture-resolved cut-face multipliers (`λ`), reused as the warm-start guess for the
    /// weighted projector's dual block. Empty/`None` on the binary path. `None` until the first solve.
    proj_warm_lambda: RefCell<Option<alloc::vec::Vec<R>>>,
}

/// The compiled tables plus the per-evaluation scratch. `RefCell`: the
/// rate is evaluated from a single orchestration thread (`Rk4` stages are
/// sequential); the operator kernels parallelize *internally* under the
/// `parallel` feature while the workspace borrow is exclusive.
#[derive(Debug)]
struct StencilEngine<R> {
    tables: DecStencilTables<R>,
    ws: RefCell<RateWorkspace<R>>,
}

#[derive(Debug)]
struct RateWorkspace<R> {
    omega: Vec<R>,
    pre: Vec<R>,
    wedge: Vec<R>,
    conv: Vec<R>,
    visc_a: Vec<R>,
    visc_b: Vec<R>,
    s0: Vec<R>,
    /// Adjoint-chain scratch of the skew-symmetrized convective term
    /// (dec-ns-stability): `G*_ω u` and the two transposed-stage buffers.
    adj_corr: Vec<R>,
    adj_s1: Vec<R>,
    adj_sw: Vec<R>,
}

/// The manifold's metric, refused when it is absent or when a per-edge length vector does not hold
/// one length per lattice edge: the metric operators index that vector by edge.
pub(in crate::solvers::dec) fn require_metric<'a, const D: usize, R: DecNsScalar>(
    caller: &str,
    manifold: &'a Manifold<LatticeComplex<D, R>, R>,
) -> Result<&'a CubicalReggeGeometry<D, R>, PhysicsError> {
    let metric = manifold.metric().ok_or_else(|| {
        PhysicsError::TopologyError(format!(
            "{caller} requires a metric-bearing manifold (Hodge star); construct it with \
             CubicalReggeGeometry"
        ))
    })?;
    if let Some(lengths) = metric.edge_lengths() {
        let n1 = manifold.complex().num_cells(1);
        if lengths.len() != n1 {
            return Err(PhysicsError::TopologyError(format!(
                "{caller}: the metric carries {} edge lengths, the lattice has {n1} edges",
                lengths.len()
            )));
        }
    }
    Ok(metric)
}

/// Rejects a metric with an edge length that is not finite and positive, or whose grade-1 Hodge
/// star gives an edge a mass that is not finite and positive: the operators divide by it. The mass
/// of an edge of an immersed solid is exempt, because a dry interior edge has zero dual mass and
/// the constraint removes its row.
pub(in crate::solvers::dec) fn require_positive_edge_masses<const D: usize, R: DecNsScalar>(
    caller: &str,
    manifold: &Manifold<LatticeComplex<D, R>, R>,
) -> Result<(), PhysicsError> {
    let complex = manifold.complex();
    let metric = require_metric(caller, manifold)?;
    // Sorted by edge index.
    let immersed = metric
        .cut_registry()
        .map(|r| r.solid_incident_edges(complex))
        .unwrap_or_default();
    let star = metric
        .hodge_star_matrix(complex, 1)
        .map_err(|e| PhysicsError::TopologyError(format!("hodge star (grade 1): {e}")))?;
    for i in 0..complex.num_cells(1) {
        if immersed.binary_search(&i).is_ok() {
            continue;
        }
        let mut diag = R::zero();
        for e in star.row_indices()[i]..star.row_indices()[i + 1] {
            if star.col_indices()[e] == i {
                diag = star.values()[e];
            }
        }
        if !diag.is_finite() || diag <= R::zero() {
            return Err(PhysicsError::TopologyError(format!(
                "free edges require the boundary-corrected Hodge star with strictly positive \
                 masses; edge {i} has mass {diag}"
            )));
        }
    }
    // The masses are ratios of lengths, so two negative lengths can give a positive mass.
    let axis_lengths = metric.axis_lengths();
    let lengths = match (metric.edge_lengths(), &axis_lengths) {
        (Some(lengths), _) => lengths,
        (None, Some(lengths)) => lengths,
        (None, None) => &[],
    };
    if let Some(length) = lengths.iter().find(|l| !l.is_finite() || **l <= R::zero()) {
        return Err(PhysicsError::TopologyError(format!(
            "{caller} requires finite and positive edge lengths, got {length}"
        )));
    }
    Ok(())
}

impl<'m, const D: usize, R: DecNsScalar> DecNsRate<'m, D, R> {
    /// Builds the rate field, validating every per-step precondition once.
    ///
    /// # Errors
    /// * `PhysicsError::DimensionMismatch` when `D < 2` or the body-force
    ///   edge count does not match the lattice.
    /// * `PhysicsError::PhysicalInvariantBroken` when `ν` is negative.
    /// * `PhysicsError::NumericalInstability` when `ν` is not finite.
    /// * `PhysicsError::TopologyError` when the manifold carries no metric, when
    ///   the metric does not hold one finite and positive length per edge, or
    ///   when it gives an edge outside an immersed solid a mass that is not
    ///   finite and positive.
    pub fn new(
        manifold: &'m Manifold<LatticeComplex<D, R>, R>,
        nu: R,
        body_force: Option<&BodyForceOneForm<R>>,
    ) -> Result<Self, PhysicsError> {
        if D < 2 {
            return Err(PhysicsError::DimensionMismatch(format!(
                "DecNsRate requires a lattice of dimension >= 2 (the convective \
                 term contracts a grade-2 vorticity), got D = {D}"
            )));
        }
        let metric = require_metric("DecNsRate", manifold)?;
        if !nu.is_finite() {
            return Err(PhysicsError::NumericalInstability(
                "DecNsRate: viscosity must be finite".into(),
            ));
        }
        if nu < R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "DecNsRate: viscosity cannot be negative".into(),
            ));
        }

        let complex = manifold.complex();
        let n1 = complex.num_cells(1);

        // The constrained-edge set: wall-tangential edges plus, when the geometry carries a
        // cut-cell registry, the immersed body's no-slip / no-penetration edges.
        // A body with Cut cells is resolved at its surface; `set_staircase_noslip` flips to the
        // staircase set for the validation comparison.
        let no_slip = NoSlipConstraint::new(complex, metric)?;

        // Wall-bounded acceptance (the wall-bounded-ns capability): every wall axis must carry
        // at least two vertex layers (an extent-1 wall axis has no 2-cells and no interior to
        // march).
        let any_wall = complex.periodic().iter().any(|&p| !p);
        if any_wall {
            for (axis, (&periodic, &extent)) in complex
                .periodic()
                .iter()
                .zip(complex.shape().iter())
                .enumerate()
            {
                if !periodic && extent < 2 {
                    return Err(PhysicsError::DimensionMismatch(format!(
                        "DecNsRate: wall axis {axis} has extent {extent}; wall-bounded \
                         lattices need at least 2 vertex layers per wall axis"
                    )));
                }
            }
        }

        require_positive_edge_masses("DecNsRate", manifold)?;

        let body_force = match body_force {
            Some(g) => {
                if g.len() != n1 {
                    return Err(PhysicsError::DimensionMismatch(format!(
                        "DecNsRate: body force carries {} edge coefficients, \
                         the lattice has {n1}",
                        g.len()
                    )));
                }
                Some(g.as_tensor().clone())
            }
            None => None,
        };

        let tables = DecStencilTables::compile(manifold)
            .map_err(|e| PhysicsError::TopologyError(format!("stencil compilation failed: {e}")))?;
        let n0 = complex.num_cells(0);
        let n2 = complex.num_cells(2);
        let (pre_len, wedge_len) = tables.convective_scratch_lens();
        let (adj_s1_len, adj_sw_len) = tables.convective_vector_adjoint_scratch_lens();
        let ws = RateWorkspace {
            omega: vec![R::zero(); n2],
            pre: vec![R::zero(); pre_len],
            wedge: vec![R::zero(); wedge_len],
            conv: vec![R::zero(); n1],
            visc_a: vec![R::zero(); n1],
            visc_b: vec![R::zero(); n1],
            s0: vec![R::zero(); n0],
            adj_corr: vec![R::zero(); n1],
            adj_s1: vec![R::zero(); adj_s1_len],
            adj_sw: vec![R::zero(); adj_sw_len],
        };
        let engine = Some(StencilEngine {
            tables,
            ws: RefCell::new(ws),
        });

        let mut rate = Self {
            manifold,
            nu: Cell::new(nu),
            body_force,
            n1,
            engine,
            spectral: None,
            no_slip,
            cut_face_rows: OnceCell::new(),
            slip_edges: Vec::new(),
            inflow_edges: alloc::vec::Vec::new(),
            reference_vertices: alloc::vec::Vec::new(),
            zone_constrained: alloc::vec::Vec::new(),
            rate_constrained: Vec::new(),
            warm_start: false,
            proj_warm: RefCell::new(None),
            proj_warm_lambda: RefCell::new(None),
        };
        rate.recompute_constraints();
        Ok(rate)
    }

    /// Enable or disable projection warm start (off by default). Disabling clears the cached guess
    /// so a later re-enable starts cold.
    pub(in crate::solvers::dec) fn set_warm_start(&mut self, on: bool) {
        self.warm_start = on;
        if !on {
            *self.proj_warm.borrow_mut() = None;
            *self.proj_warm_lambda.borrow_mut() = None;
        }
    }

    /// Attaches an open-boundary specification: `inflow` edges carry a prescribed Dirichlet
    /// velocity (rate pinned to zero per stage; flux counted in the velocity re-entry), and
    /// `reference` vertices are the outflow pressure reference. The inflow edges leave the no-slip
    /// set, and the per-stage rate constraint is recomputed.
    pub(in crate::solvers::dec) fn set_open_boundary(
        &mut self,
        inflow: alloc::vec::Vec<usize>,
        reference: alloc::vec::Vec<usize>,
    ) {
        let mut inflow = inflow;
        inflow.sort_unstable();
        inflow.dedup();
        let mut reference = reference;
        reference.sort_unstable();
        reference.dedup();

        // The inflow holds its value where its face meets a no-slip wall. The projection counts
        // the flux of a prescribed edge and zeroes a no-slip edge, so an edge in both sets would
        // leave its flux out of the balance.
        self.no_slip.remove_edges(&inflow);
        self.inflow_edges = inflow;
        self.reference_vertices = reference;
        self.recompute_constraints();
    }

    /// Free-slip un-pin: remove `slip` edges from the no-slip set (a free-slip wall frees its
    /// tangential edges, except those inside an immersed body) and recompute the per-stage rate
    /// constraint. A no-op when `slip` is empty.
    pub(in crate::solvers::dec) fn apply_slip(&mut self, slip: &[usize]) {
        if slip.is_empty() {
            return;
        }
        self.no_slip.release_wall(slip);
        self.slip_edges.extend_from_slice(slip);
        self.recompute_constraints();
    }

    /// Switch the immersed body to the **staircase** no-slip (drop the aperture-resolved cut-face
    /// rows, pin the full solid-incident edge ring) — the validation-comparison / fallback path. The
    /// geometry (cut volumes, apertures, cut star) is unchanged; only the no-slip mechanism flips.
    /// Edges released by `apply_slip` or `set_open_boundary` stay released.
    pub(in crate::solvers::dec) fn set_staircase_noslip(&mut self) {
        let complex = self.manifold.complex();
        let cut_registry = self.manifold.metric().and_then(|m| m.cut_registry());
        self.no_slip = NoSlipConstraint::staircase(complex, cut_registry);
        self.no_slip.release_wall(&self.slip_edges);
        self.no_slip.remove_edges(&self.inflow_edges);
        self.recompute_constraints();
    }

    /// Attaches the constrained edges a boundary-zone set supplies through
    /// [`BoundaryZone::collect_constrained_edges`](crate::solvers::dec::boundary::BoundaryZone::collect_constrained_edges).
    ///
    /// Held as its own set rather than merged into `no_slip`, so a later `apply_slip` or
    /// `set_open_boundary` recompute cannot drop it.
    pub(in crate::solvers::dec) fn set_zone_constrained(&mut self, edges: alloc::vec::Vec<usize>) {
        let mut edges = edges;
        edges.sort_unstable();
        edges.dedup();
        self.zone_constrained = edges;
        self.recompute_constraints();
    }

    /// Recompute the per-stage rate constraint `no_slip ∪ inflow ∪ zone_constrained` and the
    /// cut-face rows.
    ///
    /// **Union is the composition rule**, and it is the rule already in force between `no_slip` and
    /// `inflow`: a constrained edge is one pinned to zero rate, so pinning it twice is idempotent and
    /// there is no value for the two sources to disagree about. That makes the sets commutative here
    /// — the only ordering that carries meaning is against `apply_slip`, which *removes* edges from
    /// `no_slip`. Zone-supplied constraints are folded in after that removal and are not subject to
    /// it, so an explicitly supplied constraint outranks a structural un-pin: a zone asserting an
    /// edge is pinned is making a positive claim, where free-slip is a relaxation of a default.
    fn recompute_constraints(&mut self) {
        let mut rate_constrained = self.no_slip.edges().to_vec();
        rate_constrained.extend_from_slice(&self.inflow_edges);
        rate_constrained.extend_from_slice(&self.zone_constrained);
        rate_constrained.sort_unstable();
        rate_constrained.dedup();
        self.rate_constrained = rate_constrained;
        self.cut_face_rows = OnceCell::new();
    }

    /// The cut-face rows of the per-stage projection.
    pub(in crate::solvers::dec) fn cut_face_rows(&self) -> &[CutFaceConstraint<R>] {
        self.cut_face_rows.get_or_init(|| {
            // The rate vanishes on every constrained edge, and its projection holds the divergence at
            // zero at the outflow as well. All values are zero, so the rows are consistent.
            let complex = self.manifold.complex();
            let rows = self
                .no_slip
                .reduced_rows(complex, &self.rate_constrained, &[], &[]);
            if rows.is_empty() {
                return rows;
            }
            let mass = self.edge_masses();
            let fixed = self.rate_constrained.iter().copied();
            let graph = ConstraintGraph::new(complex, &mass, fixed, &[]);
            graph.independent_rows(rows, &[]).0
        })
    }

    /// `opts` with an iteration budget for the cut-face rows where it sets none. The multipliers of
    /// the rows make the projection ill-conditioned; without rows the budget of the projector holds.
    pub(in crate::solvers::dec) fn solve_options(
        &self,
        opts: &HodgeDecomposeOptions<R>,
    ) -> HodgeDecomposeOptions<R> {
        let rows = self.no_slip.has_rows().then_some(CUT_FACE_CG_ITERATIONS);
        HodgeDecomposeOptions {
            tolerance: opts.tolerance,
            max_iterations: opts.max_iterations.or(rows),
        }
    }

    /// The diagonal of the grade-1 Hodge star, one mass per edge.
    pub(in crate::solvers::dec) fn edge_masses(&self) -> Vec<R> {
        self.manifold
            .hodge_star_of(&vec![R::one(); self.n1], 1)
            .into_vec()
    }

    /// The edges whose rate vanishes: the no-slip and inflow edges and those a zone constrains.
    pub(in crate::solvers::dec) fn rate_constrained_edges(&self) -> &[usize] {
        &self.rate_constrained
    }

    /// The no-slip condition on the walls and on the immersed body.
    pub(in crate::solvers::dec) fn no_slip(&self) -> &NoSlipConstraint<R> {
        &self.no_slip
    }

    /// The open-boundary inflow (prescribed) edges; empty on closed domains.
    pub(in crate::solvers::dec) fn inflow_edges(&self) -> &[usize] {
        &self.inflow_edges
    }

    /// The open-boundary outflow reference vertices; empty on closed domains.
    pub(in crate::solvers::dec) fn reference_vertices(&self) -> &[usize] {
        &self.reference_vertices
    }

    /// The wall-tangential edge set the no-slip condition constrains
    /// (empty on fully periodic lattices). Shared with the solver's seeding
    /// and re-entry projections.
    pub(in crate::solvers::dec) fn no_slip_edges(&self) -> &[usize] {
        self.no_slip.edges()
    }

    /// Opt into the spectral evaluation of the viscous term (fully
    /// periodic uniform lattices only). Off by default; the validation
    /// ladder gates any future default-on.
    ///
    /// **Only the fused stencil path honours this.** The spectral Laplacian is
    /// read inside the compiled-stencil assembly; the generic path evaluates
    /// `manifold.laplacian_of` instead. So combining this with
    /// [`Self::with_generic_assembly`] leaves the spectral choice **silently
    /// unused** — the rate still evaluates, using the generic Hodge–de Rham
    /// Laplacian. Pick one.
    ///
    /// # Errors
    /// `PhysicsError::TopologyError` when the lattice is not fully
    /// periodic, the metric carries no per-axis Euclidean spacings, or it
    /// has cut cells.
    pub fn with_spectral_diffusion(mut self) -> Result<Self, PhysicsError> {
        self.spectral = Some(SpectralDiffusion::new(self.manifold)?);
        Ok(self)
    }

    /// Switch this rate to the generic compositional operator path — the
    /// equivalence oracle and the benchmark baseline. The default is the
    /// compiled stencil pipeline.
    ///
    /// **This discards any spectral viscous opt-in.** The generic path evaluates
    /// the viscous term through `manifold.laplacian_of`, so a
    /// [`Self::with_spectral_diffusion`] set earlier (or later) has no effect
    /// here; see that method.
    pub fn with_generic_assembly(mut self) -> Self {
        self.engine = None;
        self
    }

    /// The current kinematic viscosity (the constructed value unless a coupling has
    /// driven it via [`Self::set_nu`]).
    pub fn nu(&self) -> R {
        self.nu.get()
    }

    /// Drive the kinematic viscosity for the next step from the `Ambient` channel —
    /// the `ν(T)` feedback of a coupling stage or a dynamic-law counterfactual. Set
    /// *between* steps; the `Rk4` stages then read the new value. The caller
    /// guarantees `ν` is finite and non-negative (the construction invariant).
    pub fn set_nu(&self, nu: R) {
        self.nu.set(nu);
    }

    /// Evaluates `P(−½[i_u(du♭) − G*_ω u] − ν Δ_dR u♭ + g♭)`: the projected
    /// rate the integrator marches, with the skew-symmetrized convective term
    /// (see the type doc). One gauge-fixed CG solve per evaluation.
    ///
    /// # Errors
    /// * `PhysicsError::DimensionMismatch` when `u` does not carry one
    ///   coefficient per edge of this lattice.
    /// * `PhysicsError::TopologyError` when the projection CG does not
    ///   converge within the supplied budget.
    pub fn eval_projected(
        &self,
        u: &VelocityOneForm<R>,
        opts: &HodgeDecomposeOptions<R>,
    ) -> Result<VelocityOneForm<R>, PhysicsError> {
        self.check_edge_count(u)?;
        let raw = self.eval_unprojected(u);
        let projection = self.project_raw(&raw, opts)?;
        let (projected, _potential) = projection.into_parts();
        Ok(VelocityOneForm::from_raw(projected))
    }

    /// [`Self::eval_projected`], additionally returning the grade-0
    /// potential of the discarded gradient part — the Bernoulli-pressure
    /// input of the opt-in diagnostic (`dφ = −∇(p + ½|u|²)` at `ρ = 1`).
    pub(crate) fn eval_projected_with_potential(
        &self,
        u: &VelocityOneForm<R>,
        opts: &HodgeDecomposeOptions<R>,
    ) -> Result<(VelocityOneForm<R>, CausalTensor<R>), PhysicsError> {
        self.check_edge_count(u)?;
        let raw = self.eval_unprojected(u);
        let projection = self.project_raw(&raw, opts)?;
        let (projected, potential) = projection.into_parts();
        Ok((VelocityOneForm::from_raw(projected), potential))
    }

    /// The reaction of the immersed body's no-slip on the flow at state `u`, reversed: the pairs
    /// `(e, M₁[e]·(r − dφ − ∂u/∂t)[e])` of the edges the body constrains, with the rate `r` before
    /// the projection and the potential `φ`, which is returned as well.
    ///
    /// # Errors
    /// As [`Self::eval_projected`].
    pub(in crate::solvers::dec) fn body_reaction(
        &self,
        u: &VelocityOneForm<R>,
        opts: &HodgeDecomposeOptions<R>,
    ) -> Result<(EdgeValues<R>, CausalTensor<R>), PhysicsError> {
        self.check_edge_count(u)?;
        let raw = self.eval_unprojected(u);
        let (rate, potential) = self.project_raw(&raw, opts)?.into_parts();
        let gradient = self
            .manifold
            .exterior_derivative_of(potential.as_slice(), 0);
        let mass = self.edge_masses();
        let reaction = self
            .body_edges()
            .into_iter()
            .map(|e| {
                let residual =
                    raw.as_tensor().as_slice()[e] - gradient.as_slice()[e] - rate.as_slice()[e];
                (e, mass[e] * residual)
            })
            .collect();
        Ok((reaction, potential))
    }

    /// The edges the immersed body constrains, by a pin or by a cut-face row, in ascending order.
    fn body_edges(&self) -> BTreeSet<usize> {
        let rows = self.cut_face_rows().iter().flat_map(|r| r.entries());
        self.no_slip
            .body_pins()
            .iter()
            .copied()
            .chain(rows.map(|&(e, _)| e))
            .collect()
    }

    /// Rejects a state seeded on another lattice.
    fn check_edge_count(&self, u: &VelocityOneForm<R>) -> Result<(), PhysicsError> {
        if u.len() != self.n1 {
            return Err(PhysicsError::DimensionMismatch(format!(
                "DecNsRate: the state carries {} edge coefficients, the lattice has {}",
                u.len(),
                self.n1
            )));
        }
        Ok(())
    }

    /// The per-term energy budget of this rate at state `u` (the
    /// dec-ns-stability diagnostic): M-inner products of the state
    /// against the convective, viscous, and body-force terms (with the
    /// rate's signs) and against the projected rate. Evaluates through
    /// whichever assembly this rate is configured with (fused stencils by
    /// default, generic via [`Self::with_generic_assembly`]), so the
    /// budget can discriminate between the two strategies.
    ///
    /// # Errors
    /// * `PhysicsError::DimensionMismatch` when `u` does not carry one
    ///   coefficient per edge of this lattice.
    /// * `PhysicsError::TopologyError` when the projection solve does not
    ///   converge within the supplied budget.
    pub fn energy_budget(
        &self,
        u: &VelocityOneForm<R>,
        opts: &HodgeDecomposeOptions<R>,
    ) -> Result<super::energy_budget::EnergyBudget<R>, PhysicsError> {
        self.check_edge_count(u)?;
        let u_slice = u.as_tensor().as_slice();

        // Per-term vectors through the configured assembly. `conv` is the
        // skew-symmetrized convective term `½[i_u(du♭) − G*_ω u]` and `lap`
        // is `Δ_dR u♭`; the rate carries them as `−conv` and `−ν·lap`.
        let (conv, lap): (Vec<R>, Vec<R>) = if let Some(engine) = &self.engine {
            let t = &engine.tables;
            let mut ws = engine.ws.borrow_mut();
            let ws = &mut *ws;
            t.apply_d1(u_slice, &mut ws.omega)
                .expect("workspace lengths fixed at construction");
            Self::fill_convective_skew_fused(t, ws, u_slice);
            if let Some(spectral) = &self.spectral {
                spectral.apply_laplacian_1(u_slice, &mut ws.visc_a);
                for v in ws.visc_b.iter_mut() {
                    *v = R::zero();
                }
            } else {
                t.apply_delta2(&ws.omega, &mut ws.visc_a)
                    .expect("workspace lengths fixed at construction");
                t.apply_delta1(u_slice, &mut ws.s0)
                    .expect("workspace lengths fixed at construction");
                t.apply_d0(&ws.s0, &mut ws.visc_b)
                    .expect("workspace lengths fixed at construction");
            }
            let lap = ws
                .visc_a
                .iter()
                .zip(ws.visc_b.iter())
                .map(|(a, b)| *a + *b)
                .collect();
            (ws.conv.clone(), lap)
        } else {
            let conv = self.convective_skew_generic(u);
            let mut lap = self.manifold.laplacian_of(u_slice, 1).into_vec();
            lap.resize(self.n1, R::zero());
            (conv, lap)
        };

        // ⟨u, v⟩_M through the diagonal star (same form as the kinetic
        // energy diagnostic).
        let m_inner = |v: &[R]| -> R {
            let star_v = self.manifold.hodge_star_of(v, 1);
            u_slice
                .iter()
                .zip(star_v.as_slice().iter())
                .fold(R::zero(), |acc, (a, b)| acc + *a * *b)
        };

        let convective = R::zero() - m_inner(&conv);
        let viscous = R::zero() - self.nu.get() * m_inner(&lap);
        let body_force = match &self.body_force {
            Some(g) => m_inner(g.as_slice()),
            None => R::zero(),
        };
        let projected_rate = self.eval_projected(u, opts)?;
        let projected = m_inner(projected_rate.as_tensor().as_slice());

        Ok(super::energy_budget::EnergyBudget {
            convective,
            viscous,
            body_force,
            projected,
        })
    }

    /// The shared projection of a raw RHS evaluation: constrained on
    /// wall-bounded lattices (the M-orthogonal projection onto no-slip ∩
    /// divergence-free), plain on periodic ones (the empty edge set
    /// delegates inside the topology call).
    fn project_raw(
        &self,
        raw: &VelocityOneForm<R>,
        opts: &HodgeDecomposeOptions<R>,
    ) -> Result<LerayProjection<R>, PhysicsError> {
        // Per-stage: the rate is pinned to zero on the no-slip walls **and** the inflow edges
        // (a constant prescribed inflow has zero rate). `rate_constrained` equals `no_slip` on
        // closed domains, so this is bit-identical there.
        // The aperture-resolved cut-face rows (empty unless an immersed body with Cut cells is
        // attached, in which case the weighted projector delegates to the binary path bit-identically
        // — so periodic / wall-only / staircase paths are unchanged).
        let rows = self.cut_face_rows();
        let opts = &self.solve_options(opts);
        if !self.warm_start {
            return self
                .manifold
                .leray_project_constrained_weighted_opts(
                    raw.as_tensor(),
                    &self.rate_constrained,
                    rows,
                    opts,
                    None,
                )
                .map_err(|e| PhysicsError::TopologyError(format!("Leray projection failed: {e}")));
        }
        // Warm path: seed the CG with the previous solve's potential (φ) and multipliers (λ), then
        // cache the new ones. The result is the same to tolerance; only the iteration count changes.
        // In a developed limit cycle both the potential and the cut-face multipliers vary slowly, so
        // warming both blocks cuts iterations further than warming φ alone.
        let (projection, lambda) = {
            let phi_guess = self.proj_warm.borrow();
            let lambda_guess = self.proj_warm_lambda.borrow();
            self.manifold
                .leray_project_constrained_weighted_warm(
                    raw.as_tensor(),
                    &self.rate_constrained,
                    rows,
                    opts,
                    phi_guess.as_deref(),
                    lambda_guess.as_deref(),
                )
                .map_err(|e| PhysicsError::TopologyError(format!("Leray projection failed: {e}")))?
        };
        *self.proj_warm.borrow_mut() = Some(projection.potential().as_slice().to_vec());
        *self.proj_warm_lambda.borrow_mut() = Some(lambda);
        Ok(projection)
    }

    /// The skew-symmetrized convective term through the compiled tables
    /// (the dec-ns-stability fix): leaves
    /// `conv' = ½[G_ω u − G*_ω u]` in `ws.conv` (`ω = du` already in
    /// `ws.omega`; `G_ω` is the vector-slot map `x ↦ i_x ω`).
    /// `⟨u, conv'⟩_M = 0` identically, and the continuum antisymmetry
    /// `ω(x, w) = −ω(w, x)` makes the skew part full-strength consistent
    /// — the uncorrected gather alone injects energy in under-resolved
    /// turbulent regimes.
    ///
    /// The term is second order in the interior and first order on the
    /// wall-normal edges of a free-slip or outflow face where the vorticity
    /// varies along the face.
    fn fill_convective_skew_fused(
        tables: &DecStencilTables<R>,
        ws: &mut RateWorkspace<R>,
        u_slice: &[R],
    ) {
        // Coverage exemptions on the unwraps: buffer lengths are fixed at
        // construction from the same tables.
        tables
            .apply_convective(&ws.omega, u_slice, &mut ws.pre, &mut ws.wedge, &mut ws.conv)
            .expect("workspace lengths fixed at construction");
        tables
            .apply_convective_vector_adjoint(
                &ws.pre,
                u_slice,
                &mut ws.adj_s1,
                &mut ws.adj_sw,
                &mut ws.adj_corr,
            )
            .expect("workspace lengths fixed at construction");
        let half = R::from_f64(0.5)
            // Coverage exemption: 0.5 lifts into every real field.
            .expect("0.5 lifts into R");
        for (c, k) in ws.conv.iter_mut().zip(ws.adj_corr.iter()) {
            *c = half * (*c - *k);
        }
    }

    /// The skew-symmetrized convective term through the generic operators
    /// — the equivalence oracle. The vector-slot adjoint `G*_ω` is
    /// assembled column by column through the public interior product
    /// (quadratic cost; test-scale lattices only, which is the generic
    /// path's role).
    fn convective_skew_generic(&self, u: &VelocityOneForm<R>) -> Vec<R> {
        let u_slice = u.as_tensor().as_slice();
        let du = self.manifold.exterior_derivative_of(u_slice, 1);
        let conv_raw = self
            .manifold
            .interior_product(u.as_tensor(), &du, 2)
            // Coverage exemption: grade (2 <= D) and operand lengths are
            // fixed by construction; interior_product cannot reject them.
            .expect("interior_product preconditions validated at construction")
            .into_vec();

        // Star diagonal through the public application on a unit cochain.
        let m1 = self.manifold.hodge_star_of(&vec![R::one(); self.n1], 1);
        let m1 = m1.as_slice();
        // Relative to the largest mass, so that the scale of the mesh does not matter.
        let largest = m1.iter().fold(
            R::zero(),
            |acc, m| if m.abs() > acc { m.abs() } else { acc },
        );
        let zero_tol = largest
            * <R as FromPrimitive>::from_f64(1e-12)
                // Coverage exemption: 1e-12 lifts into every real field.
                .expect("1e-12 is representable in every RealField");

        // G*_ω u: column j of G_ω is i_{e_j} ω;
        // (G*u)[j] = ⟨G e_j, M₁u⟩ / M₁[j].
        let w: Vec<R> = u_slice
            .iter()
            .zip(m1.iter())
            .map(|(a, b)| *a * *b)
            .collect();
        let mut adj = vec![R::zero(); self.n1];
        for (j, slot) in adj.iter_mut().enumerate() {
            let mut e = vec![R::zero(); self.n1];
            e[j] = R::one();
            let e_t = CausalTensor::new(e, vec![self.n1])
                // Coverage exemption: 1-D tensor allocation cannot fail.
                .expect("1-D tensor allocation cannot fail");
            let col = self
                .manifold
                .interior_product(&e_t, &du, 2)
                // Coverage exemption: as above.
                .expect("interior_product preconditions validated at construction");
            let dot = col
                .as_slice()
                .iter()
                .zip(w.iter())
                .fold(R::zero(), |acc, (a, b)| acc + *a * *b);
            *slot = if m1[j].abs() <= zero_tol {
                R::zero()
            } else {
                dot / m1[j]
            };
        }
        let half = R::from_f64(0.5)
            // Coverage exemption: 0.5 lifts into every real field.
            .expect("0.5 lifts into R");
        conv_raw
            .iter()
            .zip(adj.iter())
            .map(|(c, k)| half * (*c - *k))
            .collect()
    }

    /// Evaluates the **unprojected** assembly
    /// `−½[i_u(du♭) − G*_ω u] − ν Δ_dR u♭ + g♭`. The convective term is the
    /// skew-symmetrized one the marching rate uses (see the type doc), here
    /// without the projector.
    ///
    /// Infallible for a state of this lattice, by the construction-time
    /// validation; see the type doc.
    /// This is the cross-validation surface (the pointwise oracle has no
    /// projector) and the pressure diagnostic's input — not the marching
    /// rate.
    ///
    /// # Panics
    /// When `u` does not carry one coefficient per edge of this lattice.
    pub fn eval_unprojected(&self, u: &VelocityOneForm<R>) -> VelocityOneForm<R> {
        debug_assert_eq!(
            u.len(),
            self.n1,
            "marching state length is invariant under Add/Mul and validated at seeding"
        );

        if let Some(engine) = &self.engine {
            return self.eval_unprojected_fused(engine, u);
        }

        // The operators evaluate directly on the marching field through
        // the `_of` variants — no scratch manifold, no data-slab copy.
        let u_slice = u.as_tensor().as_slice();

        // The skew-symmetrized convective term (energy-neutral by
        // construction; see `convective_skew_generic`).
        let conv = self.convective_skew_generic(u);

        // Δ_dR u♭ (grade-1), with the pinned sign: −ν Δ_dR realizes +ν∇².
        let lap = self.manifold.laplacian_of(u_slice, 1);

        let conv_s = conv.as_slice();
        let lap_s = lap.as_slice();
        let rhs: Vec<R> = match &self.body_force {
            Some(g) => {
                let g_s = g.as_slice();
                let nu = self.nu.get();
                (0..self.n1)
                    .map(|i| R::zero() - conv_s[i] - nu * lap_s[i] + g_s[i])
                    .collect()
            }
            None => {
                let nu = self.nu.get();
                (0..self.n1)
                    .map(|i| R::zero() - conv_s[i] - nu * lap_s[i])
                    .collect()
            }
        };

        let tensor = CausalTensor::new(rhs, vec![self.n1])
            // Coverage exemption: a 1-D tensor of the validated edge count
            // cannot fail to allocate.
            .expect("1-D tensor allocation cannot fail");
        VelocityOneForm::from_raw(tensor)
    }

    /// The fused streaming assembly over the compiled stencil tables: six
    /// gather passes through the reusable workspace, no intermediate
    /// tensor, one output allocation. Equivalence to the generic path is
    /// pinned by `stencil_tests.rs` (topology) and the rate tests here.
    fn eval_unprojected_fused(
        &self,
        engine: &StencilEngine<R>,
        u: &VelocityOneForm<R>,
    ) -> VelocityOneForm<R> {
        let u_slice = u.as_tensor().as_slice();
        let t = &engine.tables;
        let mut ws = engine.ws.borrow_mut();
        let ws = &mut *ws;

        // Coverage exemptions on the unwraps below: every buffer length is
        // fixed at construction from the same tables, so the length
        // validation cannot fail.
        t.apply_d1(u_slice, &mut ws.omega)
            .expect("workspace lengths fixed at construction");
        Self::fill_convective_skew_fused(t, ws, u_slice);
        if let Some(spectral) = &self.spectral {
            // Δ₁u in one spectral pass; visc_b is unused on this path.
            spectral.apply_laplacian_1(u_slice, &mut ws.visc_a);
            for v in ws.visc_b.iter_mut() {
                *v = R::zero();
            }
        } else {
            t.apply_delta2(&ws.omega, &mut ws.visc_a)
                .expect("workspace lengths fixed at construction");
            t.apply_delta1(u_slice, &mut ws.s0)
                .expect("workspace lengths fixed at construction");
            t.apply_d0(&ws.s0, &mut ws.visc_b)
                .expect("workspace lengths fixed at construction");
        }

        let rhs: Vec<R> = match &self.body_force {
            Some(g) => {
                let g_s = g.as_slice();
                let nu = self.nu.get();
                (0..self.n1)
                    .map(|i| R::zero() - ws.conv[i] - nu * (ws.visc_a[i] + ws.visc_b[i]) + g_s[i])
                    .collect()
            }
            None => {
                let nu = self.nu.get();
                (0..self.n1)
                    .map(|i| R::zero() - ws.conv[i] - nu * (ws.visc_a[i] + ws.visc_b[i]))
                    .collect()
            }
        };

        let tensor = CausalTensor::new(rhs, vec![self.n1])
            // Coverage exemption: a 1-D tensor of the validated edge count
            // cannot fail to allocate.
            .expect("1-D tensor allocation cannot fail");
        VelocityOneForm::from_raw(tensor)
    }
}
