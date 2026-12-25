/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Integration tests for `Manifold::hodge_decompose` (Block H2).
//!
//! Covers the four documented failure modes and a pure-exact-1-form smoke test.
//! The full property-test surface (orthogonality identity, two-backend cross-check,
//! varying precision backends) lives in Block H3.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, HodgeDecomposeOptions, LatticeComplex, Manifold,
    TopologyError, TopologyErrorEnum,
};

const TOL: f64 = 1e-8;

/// Build a `Manifold<LatticeComplex<D, f64>, f64>` with a unit-edge cubical
/// Regge geometry attached and arbitrary per-grade data baked in.
fn manifold_with_data<const D: usize>(
    lattice: LatticeComplex<D, f64>,
    data_vec: Vec<f64>,
) -> Manifold<LatticeComplex<D, f64>, f64> {
    let total = data_vec.len();
    let data = CausalTensor::new(data_vec, vec![total]).unwrap();
    let metric: CubicalReggeGeometry<D, f64> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn zero_manifold<const D: usize>(
    lattice: LatticeComplex<D, f64>,
) -> Manifold<LatticeComplex<D, f64>, f64> {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    manifold_with_data(lattice, vec![0.0; total])
}

fn unwrap_hodge_msg(err: &TopologyError) -> &str {
    match &err.0 {
        TopologyErrorEnum::HodgeDecompositionFailed(msg) => msg.as_str(),
        other => panic!("expected HodgeDecompositionFailed, got {:?}", other),
    }
}

// ---------------------------------------------------------------------------
// Input-validation failures
// ---------------------------------------------------------------------------

#[test]
fn hodge_decompose_rejects_grade_above_max_dim() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(2);
    let m = zero_manifold(lattice);
    let field = CausalTensor::new(vec![0.0; 4], vec![4]).unwrap();
    let err = m
        .hodge_decompose(&field, 99)
        .expect_err("grade 99 > max_dim 2 must fail");
    let msg = unwrap_hodge_msg(&err);
    assert!(msg.contains("grade 99"), "msg = {msg}");
    assert!(msg.contains("max_dim 2"), "msg = {msg}");
}

#[test]
fn hodge_decompose_rejects_field_with_wrong_length() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(2);
    let m = zero_manifold(lattice);
    let expected = m.complex().num_cells(1);
    let wrong_len = expected + 7;
    let field = CausalTensor::new(vec![0.0; wrong_len], vec![wrong_len]).unwrap();
    let err = m
        .hodge_decompose(&field, 1)
        .expect_err("wrong field length must fail");
    let msg = unwrap_hodge_msg(&err);
    assert!(msg.contains(&format!("{}", wrong_len)), "msg = {msg}");
    assert!(msg.contains(&format!("{}", expected)), "msg = {msg}");
}

#[test]
fn hodge_decompose_rejects_manifold_without_metric() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(2);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let n1 = lattice.num_cells(1);
    // Build without metric via `from_cubical`.
    let m: Manifold<LatticeComplex<2, f64>, f64> = Manifold::from_cubical(lattice, data, 0);
    let field = CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap();
    let err = m
        .hodge_decompose(&field, 1)
        .expect_err("missing metric must fail");
    let msg = unwrap_hodge_msg(&err);
    assert!(msg.contains("no metric attached"), "msg = {msg}");
}

// ---------------------------------------------------------------------------
// Non-convergence failure
// ---------------------------------------------------------------------------

#[test]
fn hodge_decompose_reports_nonconvergence_under_artificially_low_iteration_cap() {
    // A 4x4 open lattice gives a 1-form CG large enough that iter_cap = 1 cannot
    // possibly converge for a non-trivial right-hand side.
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(4);
    let n0 = lattice.num_cells(0);
    let n1 = lattice.num_cells(1);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();

    // Inject a non-trivial 0-form (vertex pattern) so that δω of d(this) is non-zero.
    let mut data_vec = vec![0.0_f64; total];
    for (i, slot) in data_vec.iter_mut().enumerate().take(n0) {
        *slot = ((i as f64) * 0.317).sin();
    }
    let m = manifold_with_data(lattice, data_vec);

    // Build ω = df by calling exterior_derivative on the embedded 0-form.
    let omega = m.exterior_derivative(0);
    assert_eq!(omega.as_slice().len(), n1);

    let opts = HodgeDecomposeOptions {
        tolerance: Some(1e-30_f64),
        max_iterations: Some(1),
    };
    let err = m
        .hodge_decompose_opts(&omega, 1, &opts)
        .expect_err("iter cap 1 with tiny tolerance must fail to converge");
    let msg = unwrap_hodge_msg(&err);
    assert!(msg.contains("did not converge"), "msg = {msg}");
    assert!(msg.contains("1 iterations"), "msg = {msg}");
}

// ---------------------------------------------------------------------------
// Smoke tests
// ---------------------------------------------------------------------------

#[test]
fn hodge_decompose_of_zero_field_returns_all_zero_components() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(3);
    let m = zero_manifold(lattice);
    let n1 = m.complex().num_cells(1);
    let zero_field = CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap();
    let result = m.hodge_decompose(&zero_field, 1).expect("decompose zero");
    assert_eq!(result.grade(), 1);
    assert_eq!(result.exact().as_slice().len(), n1);
    assert_eq!(result.co_exact().as_slice().len(), n1);
    assert_eq!(result.harmonic().as_slice().len(), n1);
    for &x in result.exact().as_slice() {
        assert!(x.abs() < TOL);
    }
    for &x in result.co_exact().as_slice() {
        assert!(x.abs() < TOL);
    }
    for &x in result.harmonic().as_slice() {
        assert!(x.abs() < TOL);
    }
}

#[test]
fn hodge_decompose_rejects_zero_tolerance() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(2);
    let m = zero_manifold(lattice);
    let n1 = m.complex().num_cells(1);
    let field = CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap();

    let opts = HodgeDecomposeOptions {
        tolerance: Some(0.0_f64),
        max_iterations: Some(10),
    };
    let err = m
        .hodge_decompose_opts(&field, 1, &opts)
        .expect_err("zero tolerance must be rejected");
    let msg = unwrap_hodge_msg(&err);
    assert!(
        msg.contains("tolerance must be strictly positive"),
        "msg = {msg}"
    );
}

#[test]
fn hodge_decompose_rejects_negative_tolerance() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(2);
    let m = zero_manifold(lattice);
    let n1 = m.complex().num_cells(1);
    let field = CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap();

    let opts = HodgeDecomposeOptions {
        tolerance: Some(-1e-6_f64),
        max_iterations: Some(10),
    };
    let err = m
        .hodge_decompose_opts(&field, 1, &opts)
        .expect_err("negative tolerance must be rejected");
    let msg = unwrap_hodge_msg(&err);
    assert!(
        msg.contains("tolerance must be strictly positive"),
        "msg = {msg}"
    );
}

#[test]
fn hodge_decompose_options_default_yields_none_overrides() {
    let opts: HodgeDecomposeOptions<f64> = HodgeDecomposeOptions::default();
    assert!(opts.tolerance.is_none());
    assert!(opts.max_iterations.is_none());
}

// ---------------------------------------------------------------------------
// A non-positive-definite assembled Laplacian is reported as such, not as a
// solve that ran out of iterations.
// ---------------------------------------------------------------------------

/// A triangle whose grade-1 Hodge ⋆ is `-I`. The codifferential then carries the
/// sign through, so the mass-weighted grade-0 operator the CG solve applies is
/// `-Δ₀`: negative semi-definite, with `pᵀAp ≤ 0` on the very first search
/// direction.
fn triangle_with_negated_edge_masses() -> deep_causality_topology::SimplicialManifold<f64, f64> {
    use deep_causality_linear::CsrMatrix;
    use deep_causality_topology::{ReggeGeometry, Simplex, SimplicialComplex, Skeleton};

    let sk0 = Skeleton::new(
        0,
        vec![
            Simplex::new(vec![0]),
            Simplex::new(vec![1]),
            Simplex::new(vec![2]),
        ],
    );
    let sk1 = Skeleton::new(
        1,
        vec![
            Simplex::new(vec![0, 1]),
            Simplex::new(vec![0, 2]),
            Simplex::new(vec![1, 2]),
        ],
    );
    let sk2 = Skeleton::new(2, vec![Simplex::new(vec![0, 1, 2])]);

    let d1 = CsrMatrix::from_triplets(
        3,
        3,
        &[
            (0, 0, -1i8),
            (1, 0, 1),
            (0, 1, -1),
            (2, 1, 1),
            (1, 2, -1),
            (2, 2, 1),
        ],
    )
    .unwrap();
    let d2 = CsrMatrix::from_triplets(3, 1, &[(0, 0, 1i8), (1, 0, -1), (2, 0, 1)]).unwrap();
    let cob = vec![d1.transpose(), d2.transpose()];

    let star_zero =
        CsrMatrix::from_triplets(3, 3, &[(0, 0, 1.0f64), (1, 1, 1.0), (2, 2, 1.0)]).unwrap();
    let star_one =
        CsrMatrix::from_triplets(3, 3, &[(0, 0, -1.0f64), (1, 1, -1.0), (2, 2, -1.0)]).unwrap();
    let star_two = CsrMatrix::from_triplets(1, 1, &[(0, 0, 1.0f64)]).unwrap();

    let complex = SimplicialComplex::new(
        vec![sk0, sk1, sk2],
        vec![d1, d2],
        cob,
        vec![star_zero, star_one, star_two],
    );
    let regge = ReggeGeometry::new(CausalTensor::new(vec![1.0f64; 3], vec![3]).unwrap());
    let data = CausalTensor::new(vec![0.0f64; 7], vec![7]).unwrap();
    Manifold::with_metric(complex, data, Some(regge), 0).unwrap()
}

#[test]
fn indefinite_mass_matrix_is_reported_as_a_non_positive_definite_laplacian() {
    let m = triangle_with_negated_edge_masses();
    let field = CausalTensor::new(vec![1.0f64, 2.0, 3.0], vec![3]).unwrap();

    let err = m
        .hodge_decompose(&field, 1)
        .expect_err("a negative-semi-definite operator cannot be solved by CG");
    let msg = unwrap_hodge_msg(&err);
    assert!(
        msg.contains("not positive definite"),
        "expected the breakdown to name the operator, got: {msg}"
    );
    assert!(
        msg.contains("iteration 0"),
        "the breakdown happens on the first search direction, got: {msg}"
    );
}
