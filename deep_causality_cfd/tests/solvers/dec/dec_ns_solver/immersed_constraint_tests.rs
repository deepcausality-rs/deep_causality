/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests of the conditions an immersed body adds to the projections where they are linearly dependent
//! or meet prescribed values: extruded bodies, edges a zone constrains, inflows and moving walls.

use deep_causality_cfd::{
    BodyForceOneForm, BodyForceZone, BoundaryZone, CfdConfigBuilder, CfdScalar, DecNsSolver,
    Inflow, MovingWall, Outflow, SlipWall,
};
use deep_causality_linear::{DenseMatrix, MatrixBuild, rank_stable};
use deep_causality_num::{BFloat16, Float106};
use deep_causality_physics::{PhysicsError, PhysicsErrorEnum, VelocityOneForm};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, CutConstraintKind,
    CutFaceConstraint, CutFaceFragment, HodgeDecomposeOptions, LatticeComplex, Manifold, Primitive,
    SourceGeometry,
};

type Lattice<const D: usize, R> = Manifold<LatticeComplex<D, R>, R>;

trait Scalar: CfdScalar + Into<f64> {}
impl<R: CfdScalar + Into<f64>> Scalar for R {}

fn lift<R: Scalar>(x: f64) -> R {
    R::from_f64(x).unwrap()
}

fn lattice_around<const D: usize, R: Scalar>(
    shape: [usize; D],
    periodic: [bool; D],
    dx: [f64; D],
    body: Primitive<D, R>,
) -> Lattice<D, R> {
    let lattice = LatticeComplex::<D, R>::new(shape, periodic);
    let metric = CubicalReggeGeometry::per_axis(dx.map(lift));
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &body).unwrap();
    lattice_with(lattice, metric, registry)
}

fn lattice_with<const D: usize, R: Scalar>(
    lattice: LatticeComplex<D, R>,
    metric: CubicalReggeGeometry<D, R>,
    registry: CutCellRegistry<D, R>,
) -> Lattice<D, R> {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![R::zero(); total], vec![total]).unwrap();
    let registry = registry.with_cell_merging(lift(0.25));
    let registry = registry.with_deterministic_order();
    let metric = metric.with_cut_cells(registry);
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

/// The state after `steps` steps from the uniform seed `velocity`.
fn march<const D: usize, R: Scalar>(
    m: &Lattice<D, R>,
    solver: &DecNsSolver<'_, D, R>,
    velocity: [f64; D],
    steps: usize,
) -> Result<Vec<R>, PhysicsError> {
    let len = D * m.complex().num_cells(0);
    let seed = (0..len).map(|i| lift(velocity[i % D])).collect();
    let mut state =
        solver.seed_from_vertex_vectors(&CausalTensor::new(seed, vec![len]).unwrap())?;
    for _ in 0..steps {
        state = solver.step(&state)?.into_state();
    }
    Ok(state.as_one_form().as_slice().to_vec())
}

/// The wall conditions along the surface of the body.
fn tangential_rows<const D: usize, R: Scalar>(m: &Lattice<D, R>) -> Vec<CutFaceConstraint<R>> {
    let metric = m.metric().unwrap();
    let registry = metric.cut_registry().unwrap();
    let mut rows = registry.cut_face_constraints(metric, m.complex()).unwrap();
    rows.retain(|r| r.kind() == CutConstraintKind::Tangential);
    assert!(!rows.is_empty());
    rows
}

/// The largest velocity along the surface of the body.
fn slip<const D: usize, R: Scalar>(m: &Lattice<D, R>, u: &[R]) -> f64 {
    let read = |row: &CutFaceConstraint<R>| {
        let sum = row.entries().iter().map(|&(e, w)| w.into() * u[e].into());
        sum.sum::<f64>().abs()
    };
    tangential_rows(m).iter().map(read).fold(0.0, f64::max)
}

/// The largest divergence at the vertices `at` selects, in units of a velocity over a cell.
fn divergence<const D: usize, R: Scalar>(
    m: &Lattice<D, R>,
    u: &[R],
    at: impl Fn(&[usize; D]) -> bool,
) -> f64 {
    let values = m.codifferential_of(u, 1).into_vec();
    let vertices = m.complex().iter_cells(0).zip(values);
    vertices
        .filter(|(v, _)| at(v.position()))
        .map(|(_, d)| d.into().abs())
        .fold(0.0, f64::max)
}

// ---------------------------------------------------------------------------
// Bodies extruded along an axis
// ---------------------------------------------------------------------------

/// Marches a flow around a cylinder of `cells` vertices along its axis and checks the wall condition
/// and the divergence. The lengths scale with `scale`.
fn assert_extruded<R: Scalar>(cells: usize, periodic: bool, scale: f64, tol: f64) {
    let dx = [1.0, 1.2, 0.8].map(|h| h * scale);
    let body = Primitive::cylinder(
        2,
        [lift(3.6 * scale), lift(4.3 * scale), R::zero()],
        lift(1.9 * scale),
    );
    let m = lattice_around::<3, R>([8, 7, cells], [true, true, periodic], dx, body);
    let solver = DecNsSolver::new(&m, lift(0.05 * scale), lift(0.1 * scale), None).unwrap();
    let what = format!("{cells} vertices, periodic {periodic}, scale {scale}");
    let u = march(&m, &solver, [1.0, 0.0, 0.0], 3).unwrap_or_else(|e| panic!("{what}: {e}"));
    let fastest = u.iter().map(|&u| u.into().abs()).fold(0.0, f64::max) / scale;
    assert!((0.5..3.0).contains(&fastest), "{what}: speed {fastest}");
    let slip = slip(&m, &u);
    assert!(slip < tol, "{what}: slip {slip:e}");
    let divergence = divergence(&m, &u, |_| true) * scale;
    assert!(divergence < tol, "{what}: divergence {divergence:e}");
}

#[test]
fn a_cylinder_between_two_no_slip_walls_marches() {
    for cells in [3, 4, 5] {
        assert_extruded::<f64>(cells, false, 1.0, 1e-9);
    }
}

#[test]
fn a_cylinder_along_a_periodic_axis_marches_over_even_and_odd_extents() {
    for cells in [3, 4, 5, 6] {
        assert_extruded::<f64>(cells, true, 1.0, 1e-9);
    }
}

#[test]
fn an_extruded_cylinder_marches_at_every_scale_and_precision() {
    for periodic in [false, true] {
        for scale in [1e-3, 1e3] {
            assert_extruded::<f64>(4, periodic, scale, 1e-9);
        }
        // The rounding of the projections alone reaches 0.6, also with independent rows.
        assert_extruded::<BFloat16>(4, periodic, 1.0, 0.8);
        assert_extruded::<f32>(4, periodic, 1.0, 1e-4);
        assert_extruded::<Float106>(4, periodic, 1.0, 1e-9);
    }
}

/// The multipliers of the rows make a long cylinder ill-conditioned: its projections take more than
/// the 1000 iterations that the projector allows by itself.
#[test]
fn a_long_cylinder_marches_with_the_default_budget() {
    fn check<R: Scalar>(options: HodgeDecomposeOptions<R>) -> Result<[f64; 2], PhysicsError> {
        let body = Primitive::cylinder(2, [lift(4.1), lift(3.8), R::zero()], lift(2.4));
        let m = lattice_around::<3, R>([8, 8, 24], [true, true, false], [1.0, 1.0, 0.4], body);
        let solver = DecNsSolver::new(&m, lift(0.05), lift(0.02), None).unwrap();
        let solver = solver.with_cg_options(options);
        let u = march(&m, &solver, [1.0, 0.0, 0.0], 1)?;
        Ok([slip(&m, &u), divergence(&m, &u, |_| true)])
    }
    // A budget of the caller holds.
    let budget = HodgeDecomposeOptions {
        tolerance: None,
        max_iterations: Some(1000),
    };
    assert!(check::<f64>(budget).is_err());
    for off in check::<f64>(HodgeDecomposeOptions::default()).unwrap() {
        assert!(off < 1e-9, "{off:e}");
    }
    for off in check::<f32>(HodgeDecomposeOptions::default()).unwrap() {
        assert!(off < 1e-4, "{off:e}");
    }
}

/// Some rows of this body are nearly dependent on the others without being so. Kept in place of rows
/// that stand out more, they make the projection singular to working accuracy, whatever the budget.
#[test]
fn a_body_with_nearly_dependent_rows_marches() {
    let dx = [1.0, 1.0703680798840627, 1.2438826653863537];
    let body = Primitive::cylinder(
        2,
        [2.6748845856932335, 2.859939653849883, 0.0],
        1.9081131070961832,
    );
    let m = lattice_around::<3, f64>([7, 6, 6], [false, false, true], dx, body);
    let solver = DecNsSolver::new(&m, 0.05, 1e-3, None).unwrap();
    let u = march(&m, &solver, [1.0, 0.5, 0.2], 1).unwrap();
    assert!(u.iter().any(|u| u.abs() > 0.05));
    assert!(slip(&m, &u) < 1e-9);
    assert!(divergence(&m, &u, |_| true) < 1e-9);
}

/// In one cell, the point where the wall condition reads the velocity is off by `offset`. The rows of
/// the column then depend on each other up to that offset. An offset the projection cannot resolve
/// must not reach it as a condition of its own.
#[test]
fn rows_that_are_dependent_up_to_a_small_offset_march() {
    for offset in [1e-13, 1e-11, 1e-10, 1e-9, 1e-7, 1e-4] {
        let lattice = LatticeComplex::<3, f64>::new([7, 7, 4], [true; 3]);
        let metric = CubicalReggeGeometry::per_axis([1.0; 3]);
        let body = Primitive::cylinder(2, [3.4, 3.7, 0.0], 1.8);
        let mut registry = CutCellRegistry::from_primitive(&lattice, &metric, &body).unwrap();
        let cut = registry.iter().filter(|(_, c)| !c.fragments().is_empty());
        let (cell, at) = cut
            .map(|(&i, c)| (i, c.clone()))
            .min_by_key(|c| c.0)
            .unwrap();
        let moved = at.fragments().iter().map(|f| {
            let (normal, x) = (*f.outward_normal(), *f.centroid());
            let x = std::array::from_fn(|a| x[a] + offset * normal[a]);
            CutFaceFragment::new(f.area(), normal, x, f.source())
        });
        let moved = CutCell::cut(
            at.full_volume(),
            at.fluid_volume(),
            *at.apertures(),
            moved.collect(),
        );
        registry.insert(cell, moved);
        let m = lattice_with(lattice, metric, registry);
        let solver = DecNsSolver::new(&m, 0.05, 0.05, None).unwrap();
        let u = march(&m, &solver, [1.0, 0.2, 0.0], 2).unwrap();
        // A row left out holds to the accuracy of the elimination.
        assert!(slip(&m, &u) < 1.5e-8, "offset {offset:e}");
        assert!(divergence(&m, &u, |_| true) < 1e-9, "offset {offset:e}");
    }
}

/// The projection onto a subspace has the dimension of that subspace as its trace. The dimension is
/// the number of edges less the rank of all conditions: the pins, the divergence and every row.
#[test]
fn leaving_out_dependent_rows_keeps_the_admissible_velocities() {
    let body = Primitive::cylinder(2, [2.4, 2.3, 0.0], 1.2);
    let m = lattice_around::<3, f64>([5, 5, 4], [true, true, true], [1.0; 3], body);
    let edges = m.complex().num_cells(1);
    let rows = tangential_rows(&m);
    let in_rows: Vec<usize> = rows.iter().flat_map(|r| r.entries()).map(|e| e.0).collect();
    let registry = m.metric().unwrap().cut_registry().unwrap();
    let solid = registry.solid_incident_edges(m.complex());
    let pins: Vec<usize> = solid.into_iter().filter(|e| !in_rows.contains(e)).collect();

    let rank = |conditions: &[Vec<(usize, f64)>]| {
        let mut matrix = DenseMatrix::<f64>::zeros(conditions.len(), edges);
        for (i, condition) in conditions.iter().enumerate() {
            let norm = condition.iter().map(|(_, w)| w * w).sum::<f64>().sqrt();
            for &(e, w) in condition {
                matrix.set(i, e, w / norm).unwrap();
            }
        }
        rank_stable(&matrix).unwrap()
    };
    let rows: Vec<Vec<(usize, f64)>> = rows.iter().map(|r| r.entries().to_vec()).collect();
    assert!(rank(&rows) < rows.len(), "the rows are independent");

    let mass = m.hodge_star_of(&vec![1.0; edges], 1);
    let boundary = m.complex().boundary_matrix(1);
    let mut conditions = rows;
    conditions.extend(pins.iter().map(|&e| vec![(e, 1.0)]));
    for range in boundary.row_indices().windows(2) {
        let entries = (range[0]..range[1]).map(|i| {
            let edge = boundary.col_indices()[i];
            (
                edge,
                f64::from(boundary.values()[i]) * mass.as_slice()[edge],
            )
        });
        let entries: Vec<_> = entries.filter(|(_, w)| *w != 0.0).collect();
        if !entries.is_empty() {
            conditions.push(entries);
        }
    }
    let dimension = edges - rank(&conditions);

    let solver = DecNsSolver::new(&m, 0.05, 0.1, None).unwrap();
    let mut trace = 0.0;
    for edge in 0..edges {
        let mut unit = vec![0.0; edges];
        unit[edge] = 1.0;
        let unit = CausalTensor::new(unit, vec![edges]).unwrap();
        let state = solver.seed_from_edge_integrals(&unit).unwrap();
        let u = state.as_one_form().as_slice();
        trace += u[edge];
        assert!(slip(&m, u) < 1e-9, "edge {edge}");
    }
    assert!(
        (trace - dimension as f64).abs() < 1e-6,
        "{trace} {dimension}"
    );
}

// ---------------------------------------------------------------------------
// Edges a zone constrains
// ---------------------------------------------------------------------------

struct Pinned(Vec<usize>);

impl<const D: usize> BoundaryZone<D, f64> for Pinned {
    fn collect_constrained_edges(&self, _: &Lattice<D, f64>, out: &mut Vec<usize>) {
        out.extend_from_slice(&self.0);
    }
}

/// With these edges out of the projection of the rate, some cut-face rows follow from the divergence.
#[test]
fn a_body_next_to_constrained_edges_marches() {
    let disk = Primitive::ball([4.618019272573292, 4.409653626382351], 2.476);
    let m = lattice_around::<2, f64>([10, 9], [false, false], [1.0; 2], disk);
    let pinned = vec![
        24, 25, 28, 33, 34, 39, 44, 55, 56, 60, 61, 62, 70, 76, 105, 108, 114, 119, 127, 132, 137,
        138, 146, 147, 148, 154, 156, 157,
    ];
    let solver = DecNsSolver::with_zones(&m, 0.05, 0.02, Pinned(pinned)).unwrap();
    let u = march(&m, &solver, [1.0, 0.3], 2).unwrap();
    assert!(slip(&m, &u) < 1e-9);

    let body = Primitive::cylinder(2, [4.3, 4.6, 0.0], 1.8);
    for periodic in [false, true] {
        let m = lattice_around::<3, f64>([9, 9, 4], [true, true, periodic], [1.0; 3], body.clone());
        for column in 1..8 {
            let edges = m.complex().iter_cells(1).enumerate();
            let pinned = edges.filter(|(_, e)| e.position()[0] == column);
            let pinned = Pinned(pinned.map(|(i, _)| i).collect());
            let solver = DecNsSolver::with_zones(&m, 0.05, 0.02, pinned).unwrap();
            let u = march(&m, &solver, [1.0, 0.3, 0.0], 2).unwrap();
            assert!(slip(&m, &u) < 1e-9, "column {column}, periodic {periodic}");
        }
    }
}

/// Few constrained edges between the cut cells: whether a row follows from the divergence depends on
/// the direction in which each edge carries its flow into the vertices.
#[test]
fn the_direction_of_the_flow_decides_which_rows_follow_from_the_divergence() {
    let small = Primitive::ball([2.5, 2.5], 1.5285022796476366);
    let large = Primitive::ball([2.924086744259915, 3.4386710849775173], 2.307688443969905);
    for (cells, disk, pinned) in [
        (6, small, vec![4, 8, 21, 31, 54, 59]),
        (7, large, vec![17, 27, 32, 49, 61, 72]),
    ] {
        let m = lattice_around::<2, f64>([cells; 2], [true, false], [1.0; 2], disk);
        let solver = DecNsSolver::with_zones(&m, 0.05, 1e-3, Pinned(pinned)).unwrap();
        let u = march(&m, &solver, [1.0, 0.3], 1).unwrap();
        let slip = slip(&m, &u);
        assert!(slip < 1e-9, "{cells} cells: slip {slip:e}");
    }
}

/// A zone constrains the rate, so an edge keeps the flow of the seed under a force that changes the
/// flow around it.
#[test]
fn a_constrained_edge_next_to_a_body_keeps_its_flow() {
    let body = Primitive::cylinder(2, [4.3, 4.6, 0.0], 1.8);
    let m = lattice_around::<3, f64>([9, 9, 4], [true; 3], [1.0; 3], body);
    let edges: Vec<_> = m.complex().iter_cells(1).collect();
    let pinned: Vec<usize> = (0..edges.len())
        .filter(|&e| edges[e].orientation() == 1 && [1, 2].contains(&edges[e].position()[0]))
        .collect();
    let force = edges.iter().map(|e| f64::from(e.orientation() == 1));
    let force = CausalTensor::new(force.collect(), vec![edges.len()]).unwrap();
    let force = BodyForceOneForm::new(force, &m).unwrap();
    let zones = (
        Pinned(pinned.clone()),
        BodyForceZone::new(force.as_tensor().clone()),
    );
    let solver = DecNsSolver::with_zones(&m, 0.05, 0.02, zones).unwrap();
    let before = march(&m, &solver, [1.0, 0.3, 0.0], 0).unwrap();
    let after = march(&m, &solver, [1.0, 0.3, 0.0], 5).unwrap();
    assert!(pinned.iter().any(|&e| before[e] > 0.5));
    for &e in &pinned {
        assert!((after[e] - before[e]).abs() < 1e-9, "edge {e}");
    }
    let change = before.iter().zip(&after).map(|(a, b)| (a - b).abs());
    assert!(change.fold(0.0, f64::max) > 1e-3);
    assert!(slip(&m, &after) < 1e-9);
}

/// The projected rate of the fluid at rest under the force `force`, given on the edges, with the
/// edges `pinned` constrained by a zone.
fn rate_under(m: &Lattice<2, f64>, pinned: &[usize], force: &[f64]) -> Vec<f64> {
    let edges = force.len();
    let tensor = |values: Vec<f64>| CausalTensor::new(values, vec![edges]).unwrap();
    let force = BodyForceZone::new(tensor(force.to_vec()));
    let solver = DecNsSolver::with_zones(m, 0.05, 0.02, (Pinned(pinned.to_vec()), force)).unwrap();
    let rest = VelocityOneForm::new(tensor(vec![0.0; edges]), m).unwrap();
    let rate = solver
        .rate()
        .eval_projected(&rest, &HodgeDecomposeOptions::default());
    rate.unwrap().as_tensor().as_slice().to_vec()
}

/// A force on every edge without a symmetry.
fn uneven_force(m: &Lattice<2, f64>) -> Vec<f64> {
    let edges = 0..m.complex().num_cells(1);
    edges.map(|e| (1.7 * e as f64 + 0.3).sin()).collect()
}

/// A rate that meets every condition leaves only rounding on the right-hand side of the projection,
/// which then converges only if no row follows from the conditions on the edges that stay free.
#[test]
fn the_projection_of_the_rate_next_to_constrained_edges_is_idempotent() {
    for (centre, radius, dy, periodic, pinned) in [
        (
            [4.487660775426775, 4.590657144319266],
            1.3939057039096951,
            1.0,
            [true, true],
            vec![
                24, 33, 35, 43, 46, 52, 55, 56, 57, 62, 64, 67, 114, 115, 125, 136, 144, 152, 155,
                163,
            ],
        ),
        (
            [4.513604176230729, 4.356885972432792],
            2.1911619198042898,
            1.3,
            [true, false],
            vec![
                23, 31, 35, 41, 45, 46, 52, 53, 57, 65, 75, 85, 105, 106, 115, 117, 143, 144, 146,
                155, 166,
            ],
        ),
    ] {
        let disk = Primitive::ball(centre, radius);
        let m = lattice_around::<2, f64>([10, 9], periodic, [1.0, dy], disk);
        let once = rate_under(&m, &pinned, &uneven_force(&m));
        assert!(once.iter().any(|r| r.abs() > 0.1));
        let twice = rate_under(&m, &pinned, &once);
        for (edge, (a, b)) in once.iter().zip(&twice).enumerate() {
            // These rows are far from orthogonal, which multiplies the tolerance of the solve.
            assert!((a - b).abs() < 1e-6, "edge {edge}: {a} {b}");
        }
    }
}

/// Two free edges meet at the vertex (4, 4). The row weighs them alike and the divergence weighs them
/// by their masses, which differ, so both conditions together hold the two edges at rest.
#[test]
fn a_row_that_weighs_two_edges_alike_is_independent_of_the_divergence_on_unequal_masses() {
    let lattice = LatticeComplex::<2, f64>::new([9, 9], [true; 2]);
    let metric = CubicalReggeGeometry::per_axis([1.0; 2]);
    let cell = |at: [usize; 2]| {
        let mut cells = lattice.iter_cells(2);
        cells.position(|c| *c.position() == at).unwrap()
    };
    let edge = |orientation: u32, at: [usize; 2]| {
        let mut edges = lattice.iter_cells(1);
        edges
            .position(|e| e.orientation() == orientation && *e.position() == at)
            .unwrap()
    };
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let diagonal =
        CutFaceFragment::new(2.0 * half, [-half, half], [4.5, 4.5], SourceGeometry::Plane);
    let mut registry = CutCellRegistry::new();
    let apertures = [[1.0, 0.0], [0.0, 1.0]];
    registry.insert(
        cell([4, 4]),
        CutCell::cut(1.0, 0.5, apertures, vec![diagonal]),
    );
    registry.insert(cell([4, 3]), CutCell::cut(1.0, 0.5, [[1.0; 2]; 2], vec![]));
    let (along, up) = (edge(1, [4, 4]), edge(2, [4, 4]));
    let pinned = vec![
        edge(1, [3, 4]),
        edge(2, [4, 3]),
        edge(1, [4, 5]),
        edge(2, [5, 4]),
    ];
    let m = lattice_with(lattice, metric, registry);

    let rows = tangential_rows(&m);
    let weight = |e: usize| rows[0].entries().iter().find(|r| r.0 == e).unwrap().1;
    assert_eq!(rows.len(), 1);
    assert!((weight(along) - weight(up)).abs() < 1e-12);
    let mass = m.hodge_star_of(&vec![1.0; m.complex().num_cells(1)], 1);
    assert!((mass.as_slice()[along] - mass.as_slice()[up]).abs() > 0.1);

    let rate = rate_under(&m, &pinned, &uneven_force(&m));
    assert!(rate.iter().any(|r| r.abs() > 0.1));
    for e in [along, up] {
        assert!(rate[e].abs() < 1e-9, "edge {e}: {}", rate[e]);
    }
}

// ---------------------------------------------------------------------------
// A body at the inflow face
// ---------------------------------------------------------------------------

fn through_flow<const D: usize>(
    m: &Lattice<D, f64>,
    speed: f64,
) -> Result<DecNsSolver<'_, D, f64>, PhysicsError> {
    let max_side = speed < 0.0;
    let zones = (
        (
            Inflow::new(0, max_side, speed).unwrap(),
            Outflow::new(0, !max_side).unwrap(),
        ),
        (
            SlipWall::new(1, false).unwrap(),
            SlipWall::new(1, true).unwrap(),
        ),
    );
    DecNsSolver::with_zones(m, 0.05, 0.02, zones)
}

fn assert_refused<T>(result: Result<T, PhysicsError>, reason: &str, what: &str) {
    match result.map(|_| ()) {
        Err(PhysicsError(PhysicsErrorEnum::PhysicalInvariantBroken(why))) => {
            assert!(why.contains(reason), "{what}: {why}")
        }
        other => panic!("{what}: {other:?}"),
    }
}

#[test]
fn an_inflow_into_a_body_is_refused_and_one_ahead_of_it_is_not() {
    for radius in [1.3, 2.4] {
        for y in [4.0, 4.37] {
            for tenth in (-10..30).step_by(3) {
                let nose = f64::from(tenth) / 10.0 + 0.05;
                let what = format!("radius {radius}, y {y}, nose {nose}");
                for (x, speed) in [(nose + radius, 1.0), (13.0 - nose - radius, -1.0)] {
                    let disk = Primitive::ball([x, y], radius);
                    let m = lattice_around::<2, f64>([14, 10], [false; 2], [1.0; 2], disk);
                    let solver = through_flow(&m, speed);
                    // The inflow is prescribed on the edges of the first cells.
                    if nose < 1.0 {
                        assert_refused(solver, "runs into the immersed body", &what);
                    } else {
                        let u = march(&m, &solver.unwrap(), [speed, 0.0], 0).unwrap();
                        assert!(slip(&m, &u) < 1e-8, "{what}");
                        let inside = |p: &[usize; 2]| p[0] > 0 && p[0] < 13;
                        assert!(divergence(&m, &u, inside) < 1e-8, "{what}");
                    }
                }
            }
        }
    }
    // An inflow at rest runs into nothing.
    let disk = Primitive::ball([1.4, 4.0], 1.3);
    let m = lattice_around::<2, f64>([14, 10], [false; 2], [1.0; 2], disk);
    assert!(through_flow(&m, 0.0).is_ok());
}

/// The flow `speed(y)` through the face `x = 0`.
struct ShearInflow(fn(f64) -> f64);

impl ShearInflow {
    fn edges(m: &Lattice<2, f64>) -> impl Iterator<Item = (usize, f64)> {
        let edges = m.complex().iter_cells(1).enumerate();
        let entering = edges.filter(|(_, e)| e.orientation() == 1 && e.position()[0] == 0);
        entering.map(|(i, e)| (i, e.position()[1] as f64))
    }
}

impl BoundaryZone<2, f64> for ShearInflow {
    fn collect_lift(&self, m: &Lattice<2, f64>, _: usize, out: &mut Vec<(usize, f64)>) {
        out.extend(Self::edges(m).map(|(e, y)| (e, self.0(y))));
    }

    fn collect_prescribed_edges(&self, m: &Lattice<2, f64>, out: &mut Vec<usize>) {
        out.extend(Self::edges(m).map(|(e, _)| e));
    }
}

/// The surface cuts one cell of the inflow, between `y = 4` and `y = 5`. A flow that turns around in
/// this cell is at rest at a point of it.
#[test]
fn an_inflow_that_turns_around_in_the_cut_cell_is_not_refused() {
    let disk = Primitive::ball([0.95 + 1.3, 4.5], 1.3);
    let m = lattice_around::<2, f64>([14, 10], [false; 2], [1.0; 2], disk);
    let solver = |speed| {
        let walls = (
            SlipWall::new(1, false).unwrap(),
            SlipWall::new(1, true).unwrap(),
        );
        let zones = ((ShearInflow(speed), Outflow::new(0, true).unwrap()), walls);
        DecNsSolver::with_zones(&m, 0.05, 0.02, zones)
    };
    let turning = solver(|y| 0.1 * (y - 4.5)).unwrap();
    let u = march(&m, &turning, [0.0, 0.0], 2).unwrap();
    assert!(slip(&m, &u) < 1e-8);
    for one_way in [solver(|y| 0.1 * (y + 1.0)), solver(|y| -0.1 * (y + 1.0))] {
        assert_refused(one_way, "runs into the immersed body", "one-way");
    }
}

#[test]
fn an_inflow_into_a_3d_body_is_refused() {
    for (x, feasible) in [(1.2, false), (2.2, false), (4.3, true)] {
        let body = Primitive::cylinder(2, [x, 4.1, 0.0], 1.6);
        let m = lattice_around::<3, f64>([10, 9, 4], [false, false, true], [1.0; 3], body);
        let solver = through_flow(&m, 1.0);
        if feasible {
            let u = march(&m, &solver.unwrap(), [1.0, 0.0, 0.0], 2).unwrap();
            assert!(slip(&m, &u) < 1e-8);
        } else {
            assert_refused(solver, "runs into the immersed body", "cylinder");
        }
    }
}

/// The body fills everything behind the first cells, so the inflow ends at its front.
#[test]
fn an_inflow_without_a_way_out_is_refused() {
    let wall = Primitive::halfspace([-1.0, 0.0], -1.0);
    let m = lattice_around::<2, f64>([8, 6], [false, false], [1.0; 2], wall);
    assert_refused(through_flow(&m, 1.0), "inflow", "wall");
}

// ---------------------------------------------------------------------------
// A body next to a moving wall
// ---------------------------------------------------------------------------

const WALL: f64 = 0.5;

/// A disk whose surface keeps `gap` cells away from the wall `y = 9`.
fn disk_below_wall<R: Scalar>(gap: f64, scale: f64, open: bool) -> Lattice<2, R> {
    let centre = [6.3, 9.0 - gap - 1.2].map(|x| lift(x * scale));
    let disk = Primitive::ball(centre, lift(1.2 * scale));
    lattice_around::<2, R>([14, 10], [!open, false], [scale; 2], disk)
}

/// The solvers with the wall `y = 9` moving at `speed`, set by a zone and by the builder.
fn solvers_with_wall<R: Scalar>(
    m: &Lattice<2, R>,
    scale: f64,
    open: bool,
    speed: f64,
) -> Vec<Result<DecNsSolver<'_, 2, R>, PhysicsError>> {
    let (nu, dt) = (lift(0.05 * scale), lift(0.05 * scale));
    let velocity = [lift(speed), R::zero()];
    let wall = MovingWall::new(1, true, velocity).unwrap();
    if open {
        let through = || {
            (
                Inflow::new(0, false, R::one()).unwrap(),
                Outflow::new(0, true).unwrap(),
            )
        };
        let built = DecNsSolver::with_zones(m, nu, dt, through()).unwrap();
        vec![
            DecNsSolver::with_zones(m, nu, dt, (through(), wall)),
            built.with_moving_wall(1, true, velocity),
        ]
    } else {
        let built = DecNsSolver::new(m, nu, dt, None).unwrap();
        vec![
            DecNsSolver::with_zones(m, nu, dt, wall),
            built.with_moving_wall(1, true, velocity),
        ]
    }
}

/// With an inflow at another speed, the wall takes fluid out of the first cells, so its motion enters
/// the conservation of mass.
fn assert_moving_wall<R: Scalar>(scale: f64, open: bool, tol: f64) {
    let m = disk_below_wall::<R>(1.0, scale, open);
    for solver in solvers_with_wall(&m, scale, open, WALL) {
        let solver = solver.unwrap();
        for steps in [0, 3] {
            let u = march(&m, &solver, [0.0, 0.0], steps).unwrap();
            let slip = slip(&m, &u);
            assert!(slip < tol, "open {open}, {steps} steps: slip {slip:e}");
            // The corners of the box aside, where the moving wall meets another boundary.
            let inside = |p: &[usize; 2]| !open || (p[0] > 0 && p[0] < 13);
            let divergence = divergence(&m, &u, inside) * scale;
            assert!(
                divergence < tol,
                "open {open}, {steps} steps: {divergence:e}"
            );
            for (e, u) in m.complex().iter_cells(1).zip(&u) {
                if e.orientation() == 1 && e.position()[1] == 9 && (!open || e.position()[0] > 0) {
                    assert_eq!(*u, lift::<R>(WALL) * lift(scale));
                }
            }
        }
    }
}

#[test]
fn a_body_one_cell_away_from_a_moving_wall_marches() {
    for open in [false, true] {
        assert_moving_wall::<f64>(1.0, open, 1e-8);
        assert_moving_wall::<f64>(1e-2, open, 1e-8);
        assert_moving_wall::<f32>(1.0, open, 1e-3);
        assert_moving_wall::<Float106>(1.0, open, 1e-8);
    }
}

const GAP: &str = "gap thinner than a cell";

#[test]
fn a_moving_wall_less_than_a_cell_away_from_a_body_is_refused() {
    fn check<R: Scalar>(scale: f64) {
        for gap in [-0.3, 0.0, 0.1, 0.4, 0.9] {
            for open in [false, true] {
                let m = disk_below_wall::<R>(gap, scale, open);
                let what = format!("gap {gap}, open {open}, scale {scale}");
                for speed in [WALL, -WALL] {
                    for solver in solvers_with_wall(&m, scale, open, speed) {
                        assert_refused(solver, GAP, &what);
                    }
                }
                // A wall at rest is a no-slip wall.
                for solver in solvers_with_wall(&m, scale, open, 0.0) {
                    assert!(solver.is_ok(), "{what}, at rest");
                }
            }
        }
    }
    check::<f64>(1.0);
    check::<f64>(1e-2);
    check::<f32>(1.0);
    check::<BFloat16>(1.0);
    check::<Float106>(1.0);
}

#[test]
fn a_moving_wall_brought_to_rest_leaves_no_trace() {
    let m = disk_below_wall::<f64>(1.0, 1.0, false);
    let new = || DecNsSolver::new(&m, 0.05, 0.05, None).unwrap();
    let moved = [0.5, 0.0, -0.5, -0.5, 0.0]
        .into_iter()
        .fold(new(), |solver, speed| {
            solver.with_moving_wall(1, true, [speed, 0.0]).unwrap()
        });
    let seed = [1.0, 0.0];
    let (a, b) = (march(&m, &moved, seed, 3), march(&m, &new(), seed, 3));
    for (a, b) in a.unwrap().iter().zip(&b.unwrap()) {
        assert!((a - b).abs() < 1e-9);
    }
}

#[test]
fn a_3d_wall_that_moves_next_to_a_body_is_refused() {
    // The cylinder lies along `z`, below the wall `y = 8` and between the walls `z = 0` and `z = 3`.
    for (gap, admitted) in [(0.4, false), (1.0, true)] {
        let body = Primitive::cylinder(2, [4.3, 8.0 - gap - 1.6, 0.0], 1.6);
        let m = lattice_around::<3, f64>([9, 9, 4], [true, false, false], [1.0; 3], body);
        let new = || DecNsSolver::new(&m, 0.05, 0.02, None).unwrap();
        for velocity in [[WALL, 0.0, 0.0], [0.0, 0.0, WALL]] {
            let moving = new().with_moving_wall(1, true, velocity);
            let what = format!("gap {gap}, {velocity:?}");
            if admitted {
                let u = march(&m, &moving.unwrap(), [0.0; 3], 2).unwrap();
                assert!(slip(&m, &u) < 1e-8, "{what}");
            } else {
                assert_refused(moving, GAP, &what);
            }
        }
        // The body stands on the wall `z = 0`.
        let end = new().with_moving_wall(2, false, [WALL, 0.0, 0.0]);
        assert_refused(end, GAP, "end wall");
        assert!(new().with_moving_wall(2, false, [0.0; 3]).is_ok());
    }
}

/// The staircase reads no wall in the cut cells. Chosen before the wall moves, it admits every gap.
#[test]
fn a_staircase_admits_a_moving_wall_at_any_gap() {
    let velocity = [WALL, 0.0];
    let zone = || MovingWall::new(1, true, velocity).unwrap();
    let config = || CfdConfigBuilder::dec_ns().viscosity(0.05).time_step(0.05);
    for gap in [0.1, 0.4, 1.0] {
        let m = disk_below_wall::<f64>(gap, 1.0, false);
        let new = || DecNsSolver::new(&m, 0.05, 0.05, None).unwrap();
        let config = config().staircase_noslip().build().unwrap();
        let first = new().with_staircase_noslip();
        for solver in [
            first.with_moving_wall(1, true, velocity).unwrap(),
            config.materialize_with_zones(&m, zone()).unwrap(),
        ] {
            let u = march(&m, &solver, [0.0, 0.0], 3).unwrap();
            assert!(divergence(&m, &u, |_| true) < 1e-8, "gap {gap}");
            assert!(u.iter().all(|u| u.abs() < 2.0 * WALL), "gap {gap}");
        }
        let last = new().with_moving_wall(1, true, velocity);
        assert_eq!(last.is_ok(), gap >= 1.0, "gap {gap}");
    }
}

/// A ring of solid cells encloses fluid that no free edge joins to the fluid outside.
#[test]
fn a_body_that_encloses_fluid_marches() {
    fn check<R: Scalar>(dx: [f64; 2], hole: usize, periodic: bool, tol: f64) {
        let lattice = LatticeComplex::<2, R>::new([12, 11], [periodic; 2]);
        let metric = CubicalReggeGeometry::per_axis(dx.map(lift));
        let mut registry = CutCellRegistry::new();
        for (i, cell) in lattice.iter_cells(2).enumerate() {
            let [x, y] = *cell.position();
            let within = |a: usize, b: usize| (a..=b).contains(&x) && (a..=b).contains(&y);
            if within(3, 4 + hole) && !within(4, 3 + hole) {
                registry.insert(i, CutCell::solid(lift(dx[0] * dx[1])));
            }
        }
        let m = lattice_with(lattice, metric, registry);
        for staircase in [false, true] {
            let solver = DecNsSolver::new(&m, lift(0.05), lift(0.02), None).unwrap();
            let solver = if staircase {
                solver.with_staircase_noslip()
            } else {
                solver
            };
            let u = march(&m, &solver, [1.0, 0.3], 5);
            let u = u.unwrap_or_else(|e| panic!("{dx:?}, hole {hole}, periodic {periodic}: {e}"));
            assert!(divergence(&m, &u, |_| true) < tol);
        }
    }
    for hole in [2, 3] {
        for periodic in [false, true] {
            check::<f64>([1.0, 1.0], hole, periodic, 1e-9);
            check::<f64>([0.8, 1.3], hole, periodic, 1e-9);
            check::<f32>([1.0, 1.0], hole, periodic, 1e-4);
            check::<Float106>([1.0, 1.0], hole, periodic, 1e-9);
        }
    }
}

/// The first cells behind the inflow leave no room for the no-slip condition of the cut faces where
/// the body stands on the wall. The staircase has no cut-face rows, so they cannot refuse it.
#[test]
fn a_staircase_configuration_admits_an_inflow_that_the_cut_faces_refuse() {
    let bump = Primitive::ball([5.0, 0.5], 3.5);
    let m = lattice_around::<2, f64>([14, 10], [false; 2], [1.0; 2], bump);
    let zones = || {
        (
            Inflow::new(0, false, 1.0).unwrap(),
            Outflow::new(0, true).unwrap(),
        )
    };
    let config = || CfdConfigBuilder::dec_ns().viscosity(0.05).time_step(0.02);
    let cut_faces = config().build().unwrap();
    let refused = cut_faces.materialize_with_zones(&m, zones());
    assert_refused(refused, "contradicts the no-slip condition", "cut faces");

    let staircase = config().staircase_noslip().build().unwrap();
    let solver = staircase.materialize_with_zones(&m, zones()).unwrap();
    let u = march(&m, &solver, [1.0, 0.0], 3).unwrap();
    assert!(divergence(&m, &u, |p| p[0] > 0 && p[0] < 13) < 1e-8);
    let registry = m.metric().unwrap().cut_registry().unwrap();
    let solid = registry.solid_incident_edges(m.complex());
    assert!(!solid.is_empty() && solid.iter().all(|&e| u[e] == 0.0));
    assert!(u.iter().any(|&u| u > 1.5));
}

/// A cut cell at the inflow face puts no condition on the staircase, an edge of the solid does.
#[test]
fn a_staircase_admits_a_cut_cell_at_the_inflow() {
    let zones = || {
        (
            Inflow::new(0, false, 1.0).unwrap(),
            Outflow::new(0, true).unwrap(),
        )
    };
    let config = || CfdConfigBuilder::dec_ns().viscosity(0.05).time_step(0.02);
    let staircase = config().staircase_noslip().build().unwrap();
    let around = |x: f64| {
        lattice_around::<2, f64>(
            [14, 10],
            [false; 2],
            [1.0; 2],
            Primitive::ball([x, 4.5], 1.8),
        )
    };

    let m = around(2.6);
    let refused = config().build().unwrap();
    let refused = refused.materialize_with_zones(&m, zones());
    assert_refused(refused, "runs into the immersed body", "cut faces");
    let solver = staircase.materialize_with_zones(&m, zones()).unwrap();
    let u = march(&m, &solver, [1.0, 0.0], 3).unwrap();
    assert!(divergence(&m, &u, |p| p[0] > 0 && p[0] < 13) < 1e-8);

    let m = around(1.0);
    let refused = staircase.materialize_with_zones(&m, zones());
    assert_refused(
        refused,
        "runs into the immersed body",
        "solid at the inflow",
    );
}

/// An inflow of zero after one of another value for the same edges.
struct Overridden(Vec<(usize, f64)>);

impl BoundaryZone<2, f64> for Overridden {
    fn collect_lift(&self, _: &Lattice<2, f64>, _: usize, out: &mut Vec<(usize, f64)>) {
        out.extend(self.0.iter().map(|&(e, _)| (e, 1.0)));
        out.extend_from_slice(&self.0);
    }
    fn collect_prescribed_edges(&self, _: &Lattice<2, f64>, out: &mut Vec<usize>) {
        out.extend(self.0.iter().map(|&(e, _)| e));
    }
}

/// The last value of an edge decides whether the inflow runs into the body.
#[test]
fn the_last_of_several_inflow_values_counts() {
    let body = Primitive::ball([1.0, 4.5], 1.8);
    let m = lattice_around::<2, f64>([14, 10], [false; 2], [1.0; 2], body);
    let face = m.complex().iter_cells(1).enumerate();
    let face = face.filter(|(_, e)| e.orientation() == 1 && e.position()[0] == 0);
    let face: Vec<usize> = face.map(|(i, _)| i).collect();
    let build = |value: f64| {
        let zone = Overridden(face.iter().map(|&e| (e, value)).collect());
        let outflow = Outflow::new(0, true).unwrap();
        DecNsSolver::with_zones(&m, 0.05, 0.02, (zone, outflow))
    };
    assert_refused(build(1.0), "runs into the immersed body", "flow");
    assert!(build(0.0).is_ok());
}
