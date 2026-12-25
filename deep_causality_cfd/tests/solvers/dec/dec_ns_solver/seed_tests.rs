/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Seeding tests: the de Rham + one-projection path produces a
//! divergence-free state with the analytic energy; the exact-integrals
//! variant agrees; every rejection branch fires.

use deep_causality_algebra::RealField;
use deep_causality_cfd::{DecNsSolver, dec_divergence_residual, dec_kinetic_energy};
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{ChainComplex, CubicalReggeGeometry, LatticeComplex, Manifold};

fn unit_manifold<R>(n: usize) -> Manifold<LatticeComplex<2, R>, R>
where
    R: RealField + FromPrimitive,
{
    let lattice: LatticeComplex<2, R> = LatticeComplex::square_torus(n);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![R::zero(); total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<2, R> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn tg_vertex_tensor(
    manifold: &Manifold<LatticeComplex<2, f64>, f64>,
    n: usize,
) -> CausalTensor<f64> {
    let k = 2.0 * std::f64::consts::PI / (n as f64);
    let n0 = manifold.complex().num_cells(0);
    let mut vertex = vec![0.0; 2 * n0];
    for (vi, v) in manifold.complex().iter_cells(0).enumerate() {
        let (x, y) = (v.position()[0] as f64, v.position()[1] as f64);
        vertex[2 * vi] = (k * x).sin() * (k * y).cos();
        vertex[2 * vi + 1] = -(k * x).cos() * (k * y).sin();
    }
    CausalTensor::new(vertex, vec![2 * n0]).unwrap()
}

#[test]
fn tg_seed_is_divergence_free_with_analytic_energy() {
    let n = 16usize;
    let manifold = unit_manifold::<f64>(n);
    let solver = DecNsSolver::new(&manifold, 0.01, 0.1, None).unwrap();

    let state = solver
        .seed_from_vertex_vectors(&tg_vertex_tensor(&manifold, n))
        .unwrap();

    let residual = dec_divergence_residual(&manifold, state.as_one_form()).unwrap();
    assert!(residual < 1e-8, "seed not divergence-free: {residual}");

    let e = dec_kinetic_energy(&manifold, state.as_one_form()).unwrap();
    let analytic = (n * n) as f64 / 4.0;
    assert!(
        (e - analytic).abs() / analytic < 0.05,
        "seed energy {e} not within 5% of analytic {analytic}"
    );
}

#[test]
fn integral_seeding_agrees_with_vertex_seeding() {
    let n = 8usize;
    let manifold = unit_manifold::<f64>(n);
    let solver = DecNsSolver::new(&manifold, 0.01, 0.1, None).unwrap();

    let vertex = tg_vertex_tensor(&manifold, n);
    let from_vertices = solver.seed_from_vertex_vectors(&vertex).unwrap();

    // Feeding the de Rham output back through the validating integral
    // passthrough must reproduce the same state.
    let integrals = manifold.de_rham(&vertex).unwrap();
    let from_integrals = solver.seed_from_edge_integrals(&integrals).unwrap();

    assert_eq!(from_vertices, from_integrals);
}

#[test]
fn rejects_wrong_vertex_length() {
    let manifold = unit_manifold::<f64>(6);
    let solver = DecNsSolver::new(&manifold, 0.01, 0.1, None).unwrap();
    let bad = CausalTensor::new(vec![0.0; 5], vec![5]).unwrap();
    let err = solver.seed_from_vertex_vectors(&bad).unwrap_err();
    assert!(err.to_string().contains("de Rham seeding failed"), "{err}");
}

#[test]
fn rejects_wrong_integral_length() {
    let manifold = unit_manifold::<f64>(6);
    let solver = DecNsSolver::new(&manifold, 0.01, 0.1, None).unwrap();
    let bad = CausalTensor::new(vec![0.0; 5], vec![5]).unwrap();
    let err = solver.seed_from_edge_integrals(&bad).unwrap_err();
    assert!(
        err.to_string().contains("de Rham integral seeding failed"),
        "{err}"
    );
}

#[test]
fn rejects_non_finite_samples() {
    let n = 6usize;
    let manifold = unit_manifold::<f64>(n);
    let solver = DecNsSolver::new(&manifold, 0.01, 0.1, None).unwrap();
    let n0 = manifold.complex().num_cells(0);
    let mut vertex = vec![0.0; 2 * n0];
    vertex[3] = f64::NAN;
    let t = CausalTensor::new(vertex, vec![2 * n0]).unwrap();
    let err = solver.seed_from_vertex_vectors(&t).unwrap_err();
    assert!(err.to_string().contains("finite"), "{err}");
}

/// On the fully periodic Stage-1 lattice the seed projection runs the
/// spectral grade-0 solve, which has no convergence-failure mode: a
/// starved CG budget must not fail. CG error propagation is pinned at
/// the topology layer on mixed-periodicity lattices.
#[test]
fn seed_projection_spectral_path_ignores_cg_starvation() {
    use deep_causality_topology::HodgeDecomposeOptions;
    let n = 6usize;
    let manifold = unit_manifold::<f64>(n);
    let starved = DecNsSolver::new(&manifold, 0.01, 0.1, None)
        .unwrap()
        .with_cg_options(HodgeDecomposeOptions {
            tolerance: None,
            max_iterations: Some(1),
        });
    let result = starved.seed_from_vertex_vectors(&tg_vertex_tensor(&manifold, n));
    assert!(result.is_ok(), "{result:?}");
}

/// On a mixed-periodicity (wall-bounded) lattice the seed projection runs
/// the iterative constrained CG, which a one-iteration budget starves: the
/// seed fails and surfaces the projection error.
#[test]
fn seed_projection_reports_cg_failure_on_wall_bounded_lattice() {
    use deep_causality_topology::HodgeDecomposeOptions;

    let lattice = LatticeComplex::<2, f64>::new([8, 6], [true, false]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<2, f64> = CubicalReggeGeometry::unit();
    let manifold = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let n0 = manifold.complex().num_cells(0);
    let mut vertex = vec![0.0; 2 * n0];
    for (vi, v) in manifold.complex().iter_cells(0).enumerate() {
        let (x, y) = (v.position()[0] as f64, v.position()[1] as f64);
        vertex[2 * vi] = (0.7 * x).sin() + 0.3 * y;
        vertex[2 * vi + 1] = (0.5 * y).cos() * 0.2;
    }
    let seed = CausalTensor::new(vertex, vec![2 * n0]).unwrap();

    let starved = DecNsSolver::new(&manifold, 0.01, 0.05, None)
        .unwrap()
        .with_cg_options(HodgeDecomposeOptions {
            tolerance: Some(1e-14),
            max_iterations: Some(1),
        });
    let err = starved.seed_from_vertex_vectors(&seed).unwrap_err();
    let msg = err.to_string().to_lowercase();
    assert!(
        msg.contains("leray") || msg.contains("projection") || msg.contains("converge"),
        "expected a projection CG failure, got: {err}"
    );
}

/// The lift replaces the seeded value of a moving-wall edge, and a non-finite value there is still
/// refused, from vertex samples and from edge integrals.
#[test]
fn a_non_finite_seed_on_a_lifted_edge_is_refused() {
    let lattice = LatticeComplex::<2, f64>::new([6, 5], [true, false]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let m = Manifold::from_cubical_with_metric(lattice, data, CubicalReggeGeometry::unit(), 0);
    let solver = DecNsSolver::new(&m, 0.01, 0.1, None)
        .unwrap()
        .with_moving_wall(1, true, [1.0, 0.0])
        .unwrap();
    let lid = |axis: usize, position: &[usize; 2]| axis == 0 && position[1] == 4;
    let n1 = m.complex().num_cells(1);
    let integrals = |lid_value: f64| {
        let values: Vec<f64> = m
            .complex()
            .iter_cells(1)
            .map(|c| {
                let on_lid = lid(c.orientation().trailing_zeros() as usize, c.position());
                if on_lid { lid_value } else { 0.0 }
            })
            .collect();
        CausalTensor::new(values, vec![n1]).unwrap()
    };
    assert!(solver.seed_from_edge_integrals(&integrals(0.0)).is_ok());
    for bad in [f64::NAN, f64::INFINITY] {
        let err = solver
            .seed_from_edge_integrals(&integrals(bad))
            .unwrap_err();
        assert!(err.to_string().contains("finite"), "{bad}: {err}");

        // The x-samples of the lid vertices enter the lid edges only.
        let samples: Vec<f64> = m
            .complex()
            .iter_cells(0)
            .flat_map(|v| [if v.position()[1] == 4 { bad } else { 0.0 }, 0.0])
            .collect();
        let len = samples.len();
        let samples = CausalTensor::new(samples, vec![len]).unwrap();
        assert!(solver.seed_from_vertex_vectors(&samples).is_err(), "{bad}");
    }
}
