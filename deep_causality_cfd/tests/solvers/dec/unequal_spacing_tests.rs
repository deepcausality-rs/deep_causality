/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The march on lattices whose spacing and extent differ per axis: second order in space against
//! the exact Taylor–Green decay, fourth order in time, and equality of a 3D march of a plane flow
//! with the 2D march in each of the three coordinate planes.

use deep_causality_cfd::{DecNsSolver, SolenoidalField};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{ChainComplex, CubicalReggeGeometry, LatticeComplex, Manifold};
use std::f64::consts::TAU;

type Lattice<const D: usize> = Manifold<LatticeComplex<D, f64>, f64>;

fn torus<const D: usize>(shape: [usize; D], dx: [f64; D]) -> Lattice<D> {
    let lattice = LatticeComplex::<D, f64>::new(shape, [true; D]);
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    Manifold::from_cubical_with_metric(lattice, data, CubicalReggeGeometry::per_axis(dx), 0)
}

fn seed<const D: usize>(
    solver: &DecNsSolver<'_, D, f64>,
    m: &Lattice<D>,
    f: impl Fn([usize; D]) -> [f64; D],
) -> SolenoidalField<f64> {
    let values: Vec<f64> = m
        .complex()
        .iter_cells(0)
        .flat_map(|v| f(*v.position()))
        .collect();
    let len = values.len();
    solver
        .seed_from_vertex_vectors(&CausalTensor::new(values, vec![len]).unwrap())
        .unwrap()
}

/// Largest edge-average error at `t = 0.4` against the exact decay of
/// `ψ = sin(kx x) sin(ky y)`, `u = ∂ψ/∂y`, `v = −∂ψ/∂x`, amplitude `exp(−ν(kx² + ky²)t)`.
fn taylor_green_error(cells: [usize; 2]) -> f64 {
    const NU: f64 = 0.1;
    let length = [3.0, 2.0];
    let dx = [length[0] / cells[0] as f64, length[1] / cells[1] as f64];
    let k = [TAU / length[0], TAU / length[1]];
    let m = torus(cells, dx);
    let (dt, steps) = (0.005, 80);
    let solver = DecNsSolver::new(&m, NU, dt, None).unwrap();
    let velocity = |x: f64, y: f64| {
        [
            k[1] * (k[0] * x).sin() * (k[1] * y).cos(),
            -k[0] * (k[0] * x).cos() * (k[1] * y).sin(),
        ]
    };
    let start = seed(&solver, &m, |p| {
        velocity(p[0] as f64 * dx[0], p[1] as f64 * dx[1])
    });
    let end = solver.run_n(start, steps).unwrap();
    let decay = (-NU * (k[0] * k[0] + k[1] * k[1]) * dt * steps as f64).exp();
    m.complex()
        .iter_cells(1)
        .zip(end.state().as_one_form().as_slice())
        .map(|(c, value)| {
            let axis = c.orientation().trailing_zeros() as usize;
            let mut x = [
                c.position()[0] as f64 * dx[0],
                c.position()[1] as f64 * dx[1],
            ];
            x[axis] += 0.5 * dx[axis];
            (value / dx[axis] - decay * velocity(x[0], x[1])[axis]).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn taylor_green_decay_is_second_order_on_unequal_spacings() {
    let errors = [[12, 10], [24, 20], [48, 40]].map(taylor_green_error);
    let orders = [
        (errors[0] / errors[1]).log2(),
        (errors[1] / errors[2]).log2(),
    ];
    assert!(
        orders.iter().all(|p| (p - 2.0).abs() < 0.2),
        "orders {orders:?}, errors {errors:?}"
    );
}

/// A plane flow without symmetry: three modes of the stream function, so the convective term does
/// not reduce to a gradient.
fn plane_flow(p: [usize; 2], shape: [usize; 2], dx: [f64; 2]) -> [f64; 2] {
    let k = [
        TAU / (shape[0] as f64 * dx[0]),
        TAU / (shape[1] as f64 * dx[1]),
    ];
    let (a, b) = (k[0] * p[0] as f64 * dx[0], k[1] * p[1] as f64 * dx[1]);
    [
        k[1] * (a.sin() * b.cos() - 0.4 * (2.0 * b + 0.3).sin() + 0.2 * (a + 2.0 * b).cos()) * 0.3,
        k[0] * (-a.cos() * b.sin() + 0.3 * (a - 0.5).sin() - 0.1 * (a + 2.0 * b).cos()) * 0.3,
    ]
}

#[test]
fn the_march_is_fourth_order_in_time() {
    let (shape, dx) = ([10, 8], [0.4, 0.3]);
    let m = torus(shape, dx);
    let end = |steps: usize| -> Vec<f64> {
        let solver = DecNsSolver::new(&m, 0.05, 1.6 / steps as f64, None).unwrap();
        let start = seed(&solver, &m, |p| plane_flow(p, shape, dx));
        let run = solver.run_n(start, steps).unwrap();
        run.state().as_one_form().as_slice().to_vec()
    };
    let distance = |a: &[f64], b: &[f64]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max)
    };
    let runs = [8, 16, 32, 64].map(end);
    let gaps: Vec<f64> = runs.windows(2).map(|w| distance(&w[0], &w[1])).collect();
    for pair in gaps.windows(2) {
        let order = (pair[0] / pair[1]).log2();
        assert!(
            (order - 4.0).abs() < 0.3,
            "temporal order {order}, successive differences {gaps:?}"
        );
    }
}

/// The 3D march of a flow that lies in a coordinate plane and is uniform along the normal is the
/// 2D march of that plane.
#[test]
fn a_plane_flow_marches_the_same_in_3d_as_in_2d() {
    let (shape, dx) = ([7, 6], [0.4, 0.3]);
    let (nu, dt, steps) = (0.05, 0.05, 6);
    let plane = torus(shape, dx);
    let solver = DecNsSolver::new(&plane, nu, dt, None).unwrap();
    let start = seed(&solver, &plane, |p| plane_flow(p, shape, dx));
    let end = solver.run_n(start.clone(), steps).unwrap();
    let mut reference = std::collections::BTreeMap::new();
    let mut change = 0.0f64;
    for ((c, u), u0) in plane
        .complex()
        .iter_cells(1)
        .zip(end.state().as_one_form().as_slice())
        .zip(start.as_one_form().as_slice())
    {
        change = change.max((u - u0).abs());
        reference.insert(
            (c.orientation().trailing_zeros() as usize, *c.position()),
            *u,
        );
    }
    assert!(change > 1e-2, "the flow must evolve, changed by {change}");

    for normal in 0..3 {
        let in_plane: Vec<usize> = (0..3).filter(|a| *a != normal).collect();
        let (mut shape3, mut dx3) = ([5; 3], [0.7; 3]);
        for (i, &a) in in_plane.iter().enumerate() {
            shape3[a] = shape[i];
            dx3[a] = dx[i];
        }
        let project = |p: [usize; 3]| [p[in_plane[0]], p[in_plane[1]]];
        let m = torus(shape3, dx3);
        let solver = DecNsSolver::new(&m, nu, dt, None).unwrap();
        let start = seed(&solver, &m, |p| {
            let flow = plane_flow(project(p), shape, dx);
            let mut u = [0.0; 3];
            u[in_plane[0]] = flow[0];
            u[in_plane[1]] = flow[1];
            u
        });
        let end = solver.run_n(start, steps).unwrap();
        for (c, u) in m
            .complex()
            .iter_cells(1)
            .zip(end.state().as_one_form().as_slice())
        {
            let axis = c.orientation().trailing_zeros() as usize;
            let expected = in_plane
                .iter()
                .position(|a| *a == axis)
                .map_or(0.0, |i| reference[&(i, project(*c.position()))]);
            assert!(
                (u - expected).abs() < 1e-12,
                "normal {normal}, axis {axis}, edge {:?}: {u}, 2D gives {expected}",
                c.position()
            );
        }
    }
}
