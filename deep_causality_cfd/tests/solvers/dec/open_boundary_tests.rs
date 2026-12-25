/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Boundary zones where they meet: mass balance of inflow and outflow against no-slip, free-slip and
//! moving side walls in 2D and 3D, the free-slip edge shared with a no-slip wall, and the rejection
//! of a zone that does not fit the lattice. All spacings differ per axis.

use deep_causality_cfd::{
    BodyForceOneForm, BodyForceZone, BoundaryZone, DecNsSolver, Inflow, MovingWall, Outflow,
    SlipWall,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, LatticeCell, LatticeComplex, Manifold,
};

type Lattice<const D: usize> = Manifold<LatticeComplex<D, f64>, f64>;

const NU: f64 = 0.05;
const DT: f64 = 0.02;
const SPEED: f64 = 0.8;

fn lattice<const D: usize>(shape: [usize; D], periodic: [bool; D], dx: [f64; D]) -> Lattice<D> {
    let lattice = LatticeComplex::<D, f64>::new(shape, periodic);
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    Manifold::from_cubical_with_metric(lattice, data, CubicalReggeGeometry::per_axis(dx), 0)
}

fn vertex_field<const D: usize>(
    m: &Lattice<D>,
    f: impl Fn([usize; D]) -> [f64; D],
) -> CausalTensor<f64> {
    let values: Vec<f64> = m
        .complex()
        .iter_cells(0)
        .flat_map(|v| f(*v.position()))
        .collect();
    let len = values.len();
    CausalTensor::new(values, vec![len]).unwrap()
}

/// `(axis, position, edge average of the velocity)` for every edge.
fn edge_velocities<const D: usize>(
    u: &[f64],
    m: &Lattice<D>,
    dx: [f64; D],
) -> Vec<(usize, [usize; D], f64)> {
    m.complex()
        .iter_cells(1)
        .zip(u)
        .map(|(c, value)| {
            let axis = c.orientation().trailing_zeros() as usize;
            (axis, *c.position(), value / dx[axis])
        })
        .collect()
}

/// The volume flux through each cross-section of x-edges: `Σ (⋆u♭)` over the column.
fn column_fluxes<const D: usize>(m: &Lattice<D>, u: &[f64]) -> Vec<f64> {
    let star = m.hodge_star_of(u, 1);
    let mut flux = vec![0.0; m.complex().shape()[0] - 1];
    for (c, f) in m.complex().iter_cells(1).zip(star.as_slice()) {
        if c.orientation() == 1 {
            flux[c.position()[0]] += f;
        }
    }
    flux
}

/// Seeds from rest, marches three steps, and requires the inlet flux `expected` through every
/// cross-section at each instant.
fn assert_flux_balance<const D: usize>(
    m: &Lattice<D>,
    zones: impl BoundaryZone<D, f64>,
    expected: f64,
) {
    let solver = DecNsSolver::with_zones(m, NU, DT, zones).unwrap();
    let mut state = solver
        .seed_from_vertex_vectors(&vertex_field(m, |_| [0.0; D]))
        .unwrap();
    for step in 0..4 {
        for (column, flux) in column_fluxes(m, state.as_one_form().as_slice())
            .into_iter()
            .enumerate()
        {
            assert!(
                (flux - expected).abs() < 1e-9,
                "step {step}, column {column}: flux {flux}, inlet {expected}"
            );
        }
        state = solver.step(&state).unwrap().into_state();
    }
}

fn through_flow<const D: usize>() -> (Inflow<D, f64>, Outflow<D>) {
    (
        Inflow::new(0, false, SPEED).unwrap(),
        Outflow::new(0, true).unwrap(),
    )
}

#[test]
fn inflow_flux_passes_every_section_between_no_slip_walls_2d() {
    let m = lattice([7, 6], [false, false], [0.5, 0.25]);
    assert_flux_balance(&m, through_flow::<2>(), SPEED * 5.0 * 0.25);
}

#[test]
fn inflow_flux_passes_every_section_between_slip_walls_2d() {
    let m = lattice([7, 6], [false, false], [0.5, 0.25]);
    let sides = (
        SlipWall::<2>::new(1, false).unwrap(),
        SlipWall::<2>::new(1, true).unwrap(),
    );
    assert_flux_balance(&m, (through_flow::<2>(), sides), SPEED * 5.0 * 0.25);
}

#[test]
fn inflow_flux_passes_every_section_between_no_slip_walls_3d() {
    let m = lattice([5, 4, 5], [false, true, false], [0.5, 0.3, 0.25]);
    assert_flux_balance(&m, through_flow::<3>(), SPEED * (4.0 * 0.3) * (4.0 * 0.25));
}

/// On the four corner lines of a closed duct the inflow edge keeps the wall value, so the inlet
/// carries the full section less the four corner quarters `¼·dy·dz`.
#[test]
fn inflow_flux_passes_every_section_of_a_no_slip_duct() {
    let m = lattice([4, 4, 5], [false, false, false], [0.5, 0.3, 0.25]);
    let section = (3.0 * 0.3) * (4.0 * 0.25) - 0.3 * 0.25;
    assert_flux_balance(&m, through_flow::<3>(), SPEED * section);
}

#[test]
fn outflow_through_the_low_face_balances_an_inflow_through_the_high_face() {
    let m = lattice([7, 6], [false, false], [0.5, 0.25]);
    let zones = (
        Inflow::<2, f64>::new(0, true, -SPEED).unwrap(),
        Outflow::<2>::new(0, false).unwrap(),
    );
    assert_flux_balance(&m, zones, -SPEED * 5.0 * 0.25);
}

#[test]
fn a_moving_wall_keeps_the_inflow() {
    let dx = [0.5, 0.25];
    let m = lattice([7, 6], [false, false], dx);
    let solver = DecNsSolver::with_zones(&m, NU, DT, through_flow::<2>())
        .unwrap()
        .with_moving_wall(1, true, [0.3, 0.0])
        .unwrap();
    let state = solver
        .seed_from_vertex_vectors(&vertex_field(&m, |_| [0.0; 2]))
        .unwrap();
    for (axis, p, u) in edge_velocities(state.as_one_form().as_slice(), &m, dx) {
        if axis == 0 && p[1] == 5 {
            assert_eq!(u, 0.3, "lid edge {p:?}");
        } else if axis == 0 && p[0] == 0 {
            assert!((u - SPEED).abs() < 1e-15, "inflow edge {p:?} carries {u}");
        }
    }
}

/// Each call sets one wall: the opposite walls of a channel move independently, and repeating a
/// wall replaces its velocity.
#[test]
fn moving_walls_are_set_one_at_a_time() {
    let dx = [0.5, 0.25];
    let m = lattice([4, 5], [true, false], dx);
    let zone = MovingWall::<2, f64>::new(1, false, [9.0, 0.0]).unwrap();
    let solver = DecNsSolver::with_zones(&m, NU, DT, zone)
        .unwrap()
        .with_moving_wall(1, true, [0.7, 0.0])
        .unwrap()
        .with_moving_wall(1, false, [-0.2, 0.0])
        .unwrap();
    let wall_speeds = |solver: &DecNsSolver<'_, 2, f64>, row: usize| -> Vec<f64> {
        let state = solver
            .seed_from_vertex_vectors(&vertex_field(&m, |_| [0.0; 2]))
            .unwrap();
        edge_velocities(state.as_one_form().as_slice(), &m, dx)
            .into_iter()
            .filter(|(axis, p, _)| *axis == 0 && p[1] == row)
            .map(|(_, _, u)| u)
            .collect()
    };
    assert_eq!(wall_speeds(&solver, 4), [0.7; 4]);
    assert_eq!(wall_speeds(&solver, 0), [-0.2; 4]);

    let stopped = solver.with_moving_wall(1, true, [0.0, 0.0]).unwrap();
    assert_eq!(wall_speeds(&stopped, 4), [0.0; 4]);
    assert_eq!(wall_speeds(&stopped, 0), [-0.2; 4]);
}

/// Plane Poiseuille flow between no-slip z-walls is uniform in y, so free-slip y-walls leave it
/// steady: `u(z) = G z (H − z) / 2ν`. The lines where the walls meet belong to the no-slip wall.
/// The drive is small, so the convective truncation error next to the slip walls stays below the
/// tolerance.
#[test]
fn free_slip_side_walls_leave_plane_poiseuille_flow_steady() {
    let dx = [0.5, 0.3, 0.25];
    let m = lattice([3, 4, 5], [true, false, false], dx);
    let (height, drive) = (4.0 * dx[2], 1e-6);
    let profile = |p: [usize; 3]| {
        let z = p[2] as f64 * dx[2];
        drive * z * (height - z) / (2.0 * NU)
    };
    let force: Vec<f64> = m
        .complex()
        .iter_cells(1)
        .map(|c| {
            if c.orientation() == 1 {
                drive * dx[0]
            } else {
                0.0
            }
        })
        .collect();
    let edges = force.len();
    let zones = (
        BodyForceZone::new(CausalTensor::new(force, vec![edges]).unwrap()),
        (
            SlipWall::<3>::new(1, false).unwrap(),
            SlipWall::<3>::new(1, true).unwrap(),
        ),
    );
    let solver = DecNsSolver::with_zones(&m, NU, DT, zones).unwrap();
    let seed = solver
        .seed_from_vertex_vectors(&vertex_field(&m, |p| [profile(p), 0.0, 0.0]))
        .unwrap();
    let end = solver.run_n(seed, 10).unwrap();
    for (axis, p, u) in edge_velocities(end.state().as_one_form().as_slice(), &m, dx) {
        let expected = if axis == 0 { profile(p) } else { 0.0 };
        assert!(
            (u - expected).abs() < 1e-6 * drive,
            "axis {axis} edge {p:?}: {u}, expected {expected}"
        );
    }
}

/// The outflow face frees its tangential edges only off the no-slip side walls.
#[test]
fn an_outflow_face_keeps_the_no_slip_side_walls() {
    let dx = [0.5, 0.3, 0.25];
    let m = lattice([4, 4, 4], [false, true, false], dx);
    let solver = DecNsSolver::with_zones(&m, NU, DT, through_flow::<3>()).unwrap();
    let state = solver
        .seed_from_vertex_vectors(&vertex_field(&m, |_| [0.2, 0.5, 0.0]))
        .unwrap();
    let on_outflow = |row: usize| -> Vec<f64> {
        edge_velocities(state.as_one_form().as_slice(), &m, dx)
            .into_iter()
            .filter(|(axis, p, _)| *axis == 1 && p[0] == 3 && p[2] == row)
            .map(|(_, _, u)| u)
            .collect()
    };
    assert_eq!(on_outflow(0), [0.0; 4]);
    assert_eq!(on_outflow(3), [0.0; 4]);
    for u in on_outflow(1) {
        assert!((u - 0.5).abs() < 1e-9, "free outflow edge carries {u}");
    }
}

/// Every zone that names a face refuses a periodic axis, on either side of a composed pair.
#[test]
fn a_zone_on_a_periodic_axis_is_rejected() {
    let m = lattice([4, 5], [true, false], [0.5, 0.25]);
    fn assert_rejected(m: &Lattice<2>, zone: impl BoundaryZone<2, f64>, name: &str) {
        let err = DecNsSolver::with_zones(m, NU, DT, zone).unwrap_err();
        let text = err.to_string();
        assert!(text.contains(name) && text.contains("axis 0"), "{text}");
    }
    let good = || SlipWall::<2>::new(1, false).unwrap();
    assert_rejected(&m, Inflow::<2, f64>::new(0, false, 1.0).unwrap(), "Inflow");
    assert_rejected(&m, (good(), Outflow::<2>::new(0, true).unwrap()), "Outflow");
    assert_rejected(
        &m,
        (SlipWall::<2>::new(0, true).unwrap(), good()),
        "SlipWall",
    );
    assert_rejected(
        &m,
        MovingWall::<2, f64>::new(0, true, [0.0, 1.0]).unwrap(),
        "MovingWall",
    );
    assert!(DecNsSolver::with_zones(&m, NU, DT, (good(), ())).is_ok());
}

#[test]
fn a_body_force_of_the_wrong_length_is_rejected() {
    let m = lattice([4, 5], [true, false], [0.5, 0.25]);
    let edges = m.complex().num_cells(1);
    for len in [edges - 1, edges + 1] {
        let force = BodyForceZone::new(CausalTensor::new(vec![1.0; len], vec![len]).unwrap());
        let err = DecNsSolver::with_zones(&m, NU, DT, force).unwrap_err();
        assert!(err.to_string().contains(&len.to_string()), "{err}");
    }
    let force = CausalTensor::new(vec![1.0; edges], vec![edges]).unwrap();
    assert!(BodyForceOneForm::new(force.clone(), &m).is_ok());
    assert!(DecNsSolver::with_zones(&m, NU, DT, BodyForceZone::new(force)).is_ok());
}

/// A free-slip patch: single wall edges, not a whole face.
struct SlipPatch(Vec<usize>);

impl BoundaryZone<2, f64> for SlipPatch {
    fn collect_slip_edges(&self, _: &Lattice<2>, out: &mut Vec<usize>) {
        out.extend(&self.0);
    }
}

#[test]
fn a_slip_patch_frees_its_edges_and_no_others() {
    let dx = [0.5, 0.25];
    let m = lattice([6, 5], [true, false], dx);
    let on_wall = |c: &LatticeCell<2>| c.orientation() == 1 && c.position()[1] == 0;
    let patch: Vec<usize> = m
        .complex()
        .iter_cells(1)
        .enumerate()
        .filter(|(_, c)| on_wall(c) && [2, 3].contains(&c.position()[0]))
        .map(|(edge, _)| edge)
        .collect();
    assert_eq!(patch.len(), 2);
    let solver = DecNsSolver::with_zones(&m, NU, DT, SlipPatch(patch.clone())).unwrap();
    let state = solver
        .seed_from_vertex_vectors(&vertex_field(&m, |_| [1.0, 0.0]))
        .unwrap();
    for (edge, (c, u)) in m
        .complex()
        .iter_cells(1)
        .zip(state.as_one_form().as_slice())
        .enumerate()
    {
        if on_wall(&c) {
            assert_eq!(*u != 0.0, patch.contains(&edge), "wall edge {edge}: {u}");
        }
    }
}

/// A uniform force `(a, b)` on a torus accelerates the fluid from rest to `(a, b)·dt`.
#[test]
fn a_force_on_every_edge_accelerates_the_fluid() {
    let dx = [0.5, 0.25];
    let m = lattice([5, 4], [true, true], dx);
    let drive = [0.6, -0.4];
    let force: Vec<f64> = m
        .complex()
        .iter_cells(1)
        .map(|c| {
            let axis = c.orientation().trailing_zeros() as usize;
            drive[axis] * dx[axis]
        })
        .collect();
    let edges = force.len();
    let zone = BodyForceZone::new(CausalTensor::new(force, vec![edges]).unwrap());
    let solver = DecNsSolver::with_zones(&m, NU, DT, zone).unwrap();
    let rest = solver
        .seed_from_vertex_vectors(&vertex_field(&m, |_| [0.0; 2]))
        .unwrap();
    let state = solver.step(&rest).unwrap().into_state();
    for (axis, p, u) in edge_velocities(state.as_one_form().as_slice(), &m, dx) {
        assert!(
            (u - drive[axis] * DT).abs() < 1e-14,
            "axis {axis} {p:?}: {u}"
        );
    }
}

/// Outflow faces alone open the lattice: a uniform stream passes through both ends unchanged, where
/// closed ends would stop it.
#[test]
fn two_outflow_faces_let_a_uniform_stream_pass() {
    let dx = [0.5, 0.25];
    let m = lattice([6, 4], [false, true], dx);
    let ends = (
        Outflow::<2>::new(0, false).unwrap(),
        Outflow::<2>::new(0, true).unwrap(),
    );
    let stream = vertex_field(&m, |_| [0.7, 0.0]);
    let speeds = |solver: DecNsSolver<'_, 2, f64>| -> Vec<f64> {
        let state = solver.seed_from_vertex_vectors(&stream).unwrap();
        edge_velocities(state.as_one_form().as_slice(), &m, dx)
            .into_iter()
            .filter(|(axis, _, _)| *axis == 0)
            .map(|(_, _, u)| u)
            .collect()
    };
    for u in speeds(DecNsSolver::with_zones(&m, NU, DT, ends).unwrap()) {
        assert!((u - 0.7).abs() < 1e-10, "open ends: {u}");
    }
    for u in speeds(DecNsSolver::with_zones(&m, NU, DT, ()).unwrap()) {
        assert!(u.abs() < 1e-10, "closed ends: {u}");
    }
}

#[test]
fn an_inflow_without_an_outflow_fails_at_the_seed() {
    let m = lattice([6, 4], [false, true], [0.5, 0.25]);
    let inflow = Inflow::<2, f64>::new(0, false, SPEED).unwrap();
    let solver = DecNsSolver::with_zones(&m, NU, DT, inflow).unwrap();
    let rest = vertex_field(&m, |_| [0.0; 2]);
    assert!(solver.seed_from_vertex_vectors(&rest).is_err());
}
