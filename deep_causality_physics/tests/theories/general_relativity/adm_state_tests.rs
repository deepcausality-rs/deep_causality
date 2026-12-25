/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for adm_state.rs - ADM State structure and operations

use deep_causality_physics::theories::general_relativity::{AdmOps, AdmState};
use deep_causality_physics::{PhysicsError, PhysicsErrorEnum};
use deep_causality_tensor::{CausalTensor, Tensor};
use std::f64::consts::PI;

type Matrix = [[f64; 3]; 3];

fn tensor(m: &Matrix) -> CausalTensor<f64> {
    CausalTensor::from_vec(m.concat(), &[3, 3])
}

/// A slice with unit lapse and no shift.
fn slice(gamma: CausalTensor<f64>, k: CausalTensor<f64>, ricci: f64) -> AdmState<f64> {
    AdmState::new(
        gamma,
        k,
        CausalTensor::ones(&[1]),
        CausalTensor::zeros(&[3]),
        ricci,
    )
}

fn assert_dimension_mismatch(result: Result<CausalTensor<f64>, PhysicsError>) {
    let error = result.unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "{error:?}"
    );
}

fn assert_numerical_instability(result: Result<CausalTensor<f64>, PhysicsError>) {
    let error = result.unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)),
        "{error:?}"
    );
}

/// The metric of oblique axes in flat space.
const OBLIQUE: Matrix = [[2.0, 0.5, 0.3], [0.5, 3.0, -1.0], [0.3, -1.0, 4.0]];

#[test]
fn test_accessors_return_the_constructor_arguments() {
    let (gamma, k) = (tensor(&OBLIQUE), CausalTensor::ones(&[3, 3]));
    let lapse = CausalTensor::from_vec(vec![0.7], &[1]);
    let shift = CausalTensor::from_vec(vec![0.1, 0.2, 0.3], &[3]);
    let christoffel = CausalTensor::ones(&[3, 3, 3]);
    let state = AdmState::with_christoffel(
        gamma.clone(),
        k.clone(),
        lapse.clone(),
        shift.clone(),
        1.5,
        christoffel.clone(),
    );
    assert_eq!(state.spatial_metric(), &gamma);
    assert_eq!(state.extrinsic_curvature(), &k);
    assert_eq!(state.lapse(), &lapse);
    assert_eq!(state.shift(), &shift);
    assert_eq!(state.spatial_ricci_scalar(), 1.5);
    assert_eq!(state.spatial_christoffel(), Some(&christoffel));
}

#[test]
fn test_adm_state_default() {
    let state = AdmState::<f64>::default();

    // Default should have identity spatial metric
    let gamma = state.spatial_metric();
    assert_eq!(gamma.shape(), &[3, 3]);

    // Default should have zero extrinsic curvature
    let k = state.extrinsic_curvature();
    assert_eq!(k.shape(), &[3, 3]);

    // Default should have unit lapse
    let alpha = state.lapse();
    assert_eq!(alpha.as_slice()[0], 1.0);

    // Default should have zero shift
    let beta = state.shift();
    assert_eq!(beta.shape(), &[3]);

    // Default should have zero Ricci scalar
    assert_eq!(state.spatial_ricci_scalar(), 0.0);

    // Default should have no Christoffel symbols
    assert!(state.spatial_christoffel().is_none());
}

#[test]
fn test_adm_hamiltonian_with_matter() {
    let gamma = CausalTensor::identity(&[3, 3]).unwrap();
    let k = CausalTensor::zeros(&[3, 3]);
    let alpha = CausalTensor::ones(&[1]);
    let beta = CausalTensor::zeros(&[3]);

    let state = AdmState::new(gamma, k, alpha, beta, 0.0);

    // With matter density ρ = 1
    let rho = CausalTensor::from_vec(vec![1.0], &[1]);
    let h = state.hamiltonian_constraint(Some(&rho)).unwrap();

    // H = R + K² - K_ij K^ij - 16πρ = 0 + 0 - 0 - 16π ≈ -50.265
    let expected = -16.0 * PI;
    assert!(
        (h.as_slice()[0] - expected).abs() < 1e-10,
        "H with matter should be -16π, got {}",
        h.as_slice()[0]
    );
}

#[test]
fn test_adm_hamiltonian_constraint_singular_metric() {
    // Create a singular (zero) spatial metric
    let gamma = CausalTensor::zeros(&[3, 3]);
    let k = CausalTensor::zeros(&[3, 3]);
    let alpha = CausalTensor::ones(&[1]);
    let beta = CausalTensor::zeros(&[3]);

    let state = AdmState::new(gamma, k, alpha, beta, 0.0);

    let result = state.hamiltonian_constraint(None);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_adm_momentum_with_matter() {
    let gamma = CausalTensor::identity(&[3, 3]).unwrap();
    let k = CausalTensor::zeros(&[3, 3]);
    let alpha = CausalTensor::ones(&[1]);
    let beta = CausalTensor::zeros(&[3]);
    let christoffel = CausalTensor::zeros(&[3, 3, 3]);

    let state = AdmState::with_christoffel(gamma, k, alpha, beta, 0.0, christoffel);

    // With matter momentum j_i = (1, 0, 0)
    let j = CausalTensor::from_vec(vec![1.0, 0.0, 0.0], &[3]);
    let m = state.momentum_constraint(Some(&j)).unwrap();

    // M_i = connection_terms - 8π j_i
    // For flat space with K=0 and zero Christoffel, M_0 = -8π
    let expected_m0 = -8.0 * PI;
    assert!(
        (m.as_slice()[0] - expected_m0).abs() < 1e-10,
        "M_0 should be -8π, got {}",
        m.as_slice()[0]
    );
    assert!(m.as_slice()[1].abs() < 1e-10, "M_1 should be 0");
    assert!(m.as_slice()[2].abs() < 1e-10, "M_2 should be 0");
}

#[test]
fn test_adm_momentum_constraint_wrong_christoffel_shape() {
    let gamma = CausalTensor::identity(&[3, 3]).unwrap();
    let k = CausalTensor::zeros(&[3, 3]);
    let alpha = CausalTensor::ones(&[1]);
    let beta = CausalTensor::zeros(&[3]);

    // Wrong shape: 8 elements instead of 27
    let bad_christoffel = CausalTensor::zeros(&[2, 2, 2]);

    let state = AdmState::with_christoffel(gamma, k, alpha, beta, 0.0, bad_christoffel);

    let result = state.momentum_constraint(None);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_adm_inverse_spatial_metric_wrong_size() {
    // Create a state with wrong-sized spatial metric (not 9 elements)
    // This requires us to directly manipulate the internal state
    // Since we cannot easily test the private method, we test via hamiltonian_constraint

    // A 4x4 spatial metric (16 elements, not 9)
    let gamma = CausalTensor::from_vec(vec![1.0; 16], &[4, 4]);
    let k = CausalTensor::zeros(&[3, 3]);
    let alpha = CausalTensor::ones(&[1]);
    let beta = CausalTensor::zeros(&[3]);

    let state = AdmState::new(gamma, k, alpha, beta, 0.0);

    let result = state.hamiltonian_constraint(None);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// ============================================================================
// Solutions of the constraints
// ============================================================================

/// A closed Friedmann universe with scale factor a and expansion rate H has `K_ij = -H γ_ij`,
/// `R = 6/a²` and the density `ρ = 3(H² + 1/a²) / 8π`, on any axes.
#[test]
fn test_constraints_of_a_friedmann_universe() {
    let (a, rate) = (2.0, 0.3);
    let state = slice(
        tensor(&OBLIQUE),
        tensor(&OBLIQUE.map(|row| row.map(|g| -rate * g))),
        6.0 / (a * a),
    );
    let mean = state.mean_curvature().unwrap();
    assert_eq!(mean.shape(), &[1]);
    assert!((mean.as_slice()[0] + 3.0 * rate).abs() < 1e-14);

    let rho = 3.0 * (rate * rate + 1.0 / (a * a)) / (8.0 * PI);
    let rho = CausalTensor::from_vec(vec![rho], &[1]);
    let h = state.hamiltonian_constraint(Some(&rho)).unwrap();
    assert_eq!(h.shape(), &[1]);
    assert!(h.as_slice()[0].abs() < 1e-13, "{:?}", h.as_slice());
}

/// The Painlevé–Gullstrand slice of a black hole is flat space with
/// `K_ij = v/r (δ_ij - 3/2 n_i n_j)` and `v² = 2M/r`. It solves the vacuum constraint.
#[test]
fn test_hamiltonian_constraint_of_a_black_hole() {
    let (mass, r) = (1.0_f64, 5.0_f64);
    let rate = (2.0 * mass / r).sqrt() / r;
    let n = [2.0 / 7.0, 3.0 / 7.0, 6.0 / 7.0];
    let k: Matrix = core::array::from_fn(|i| {
        core::array::from_fn(|j| rate * (f64::from(i == j) - 1.5 * n[i] * n[j]))
    });
    let state = slice(CausalTensor::identity(&[3, 3]).unwrap(), tensor(&k), 0.0);
    assert!((state.mean_curvature().unwrap().as_slice()[0] - 1.5 * rate).abs() < 1e-15);
    assert!(state.hamiltonian_constraint(None).unwrap().as_slice()[0].abs() < 1e-16);
}

/// The Jacobian ∂x/∂(r, θ, φ) of spherical coordinates.
fn jacobian([r, theta, phi]: [f64; 3]) -> Matrix {
    let ((st, ct), (sp, cp)) = (theta.sin_cos(), phi.sin_cos());
    [
        [st * cp, r * ct * cp, -r * st * sp],
        [st * sp, r * ct * sp, r * st * cp],
        [ct, -r * st, 0.0],
    ]
}

/// `Jᵀ A J`, the spherical components of a covariant tensor.
fn pull_back(a: &Matrix, j: &Matrix) -> Matrix {
    core::array::from_fn(|m| {
        core::array::from_fn(|n| {
            (0..9)
                .map(|i| j[i / 3][m] * a[i / 3][i % 3] * j[i % 3][n])
                .sum()
        })
    })
}

/// A tensor that is constant in Cartesian coordinates has no divergence, so in spherical
/// coordinates the connection terms cancel the derivatives `∂_j T^j_i`, which are differenced here.
#[test]
fn test_momentum_constraint_connection_terms_in_spherical_coordinates() {
    let k = [[0.3, 0.1, -0.7], [0.1, -0.2, 0.4], [-0.7, 0.4, 0.5]];
    let trace = 0.6;
    let mut t = k;
    (0..3).for_each(|i| t[i][i] -= trace);
    let point = [2.0_f64, 1.1, 0.7];
    let inverse = |x: [f64; 3]| [1.0, x[0].powi(-2), (x[0] * x[1].sin()).powi(-2)];
    let mixed = |x: [f64; 3], j: usize, i: usize| inverse(x)[j] * pull_back(&t, &jacobian(x))[j][i];

    let (r, (st, ct)) = (point[0], point[1].sin_cos());
    let mut christoffel = vec![0.0; 27];
    for (a, b, c, value) in [
        (0, 1, 1, -r),
        (0, 2, 2, -r * st * st),
        (1, 0, 1, 1.0 / r),
        (1, 2, 2, -st * ct),
        (2, 0, 2, 1.0 / r),
        (2, 1, 2, ct / st),
    ] {
        christoffel[a * 9 + b * 3 + c] = value;
        christoffel[a * 9 + c * 3 + b] = value;
    }
    let j = jacobian(point);
    let identity = core::array::from_fn(|a| core::array::from_fn(|b| f64::from(a == b)));
    let state = AdmState::with_christoffel(
        tensor(&pull_back(&identity, &j)),
        tensor(&pull_back(&k, &j)),
        CausalTensor::ones(&[1]),
        CausalTensor::zeros(&[3]),
        0.0,
        CausalTensor::from_vec(christoffel, &[3, 3, 3]),
    );

    let m = state.momentum_constraint(None).unwrap();
    assert_eq!(m.shape(), &[3]);
    let h = 1e-4;
    for i in 0..3 {
        let divergence: f64 = (0..3)
            .map(|j| {
                let (mut above, mut below) = (point, point);
                above[j] += h;
                below[j] -= h;
                (mixed(above, j, i) - mixed(below, j, i)) / (2.0 * h)
            })
            .sum();
        assert!(divergence.abs() > 1e-2, "component {i} tests nothing");
        let got = m.as_slice()[i];
        assert!(
            (got + divergence).abs() < 1e-7,
            "{got} against {divergence}"
        );
    }
}

/// The determinant of a metric scales with the unit of length and says nothing about its rank.
#[test]
fn test_mean_curvature_of_a_metric_in_small_units() {
    let gamma = OBLIQUE.map(|row| row.map(|g| 1e-10 * g));
    let state = slice(tensor(&gamma), tensor(&gamma), 0.0);
    let mean = state.mean_curvature().unwrap().as_slice()[0];
    assert!((mean - 3.0).abs() < 1e-12, "{mean}");
}

/// The transposed view holds the same elements in another storage order.
#[test]
fn test_constraints_read_permuted_tensors_by_index() {
    let k = [[0.3, 0.1, -0.7], [0.5, -0.2, 0.4], [0.9, 0.2, 0.5]];
    let transposed: Matrix = core::array::from_fn(|i| core::array::from_fn(|j| k[j][i]));
    let permuted = tensor(&transposed).permute_axes(&[1, 0]).unwrap();
    let skew = [[2.0, 0.5, 0.1], [0.2, 3.0, -1.0], [0.0, -0.4, 4.0]];
    let direct = slice(tensor(&skew), tensor(&k), 0.0);
    let viewed = slice(tensor(&skew), permuted, 0.0);
    assert_eq!(
        direct.hamiltonian_constraint(None).unwrap(),
        viewed.hamiltonian_constraint(None).unwrap()
    );
}

// ============================================================================
// Refusals
// ============================================================================

#[test]
fn test_constraints_refuse_a_metric_that_is_not_finite() {
    let mut gamma = OBLIQUE;
    gamma[1][1] = f64::NAN;
    let state = slice(tensor(&gamma), CausalTensor::zeros(&[3, 3]), 0.0);
    assert_numerical_instability(state.hamiltonian_constraint(None));
    assert_numerical_instability(state.mean_curvature());
}

#[test]
fn test_constraints_refuse_an_extrinsic_curvature_of_another_size() {
    let state = AdmState::with_christoffel(
        tensor(&OBLIQUE),
        CausalTensor::zeros(&[2, 2]),
        CausalTensor::ones(&[1]),
        CausalTensor::zeros(&[3]),
        0.0,
        CausalTensor::zeros(&[3, 3, 3]),
    );
    assert_dimension_mismatch(state.hamiltonian_constraint(None));
    assert_dimension_mismatch(state.mean_curvature());
    assert_dimension_mismatch(state.momentum_constraint(None));
}

#[test]
fn test_hamiltonian_constraint_refuses_a_density_of_another_size() {
    let state = slice(tensor(&OBLIQUE), CausalTensor::zeros(&[3, 3]), 0.0);
    for size in [0, 2] {
        let rho = CausalTensor::from_vec(vec![1.0; size], &[size]);
        assert_dimension_mismatch(state.hamiltonian_constraint(Some(&rho)));
    }
}

#[test]
fn test_momentum_constraint_refuses_a_matter_momentum_of_another_size() {
    let state = AdmState::with_christoffel(
        tensor(&OBLIQUE),
        CausalTensor::zeros(&[3, 3]),
        CausalTensor::ones(&[1]),
        CausalTensor::zeros(&[3]),
        0.0,
        CausalTensor::zeros(&[3, 3, 3]),
    );
    for size in [2, 4] {
        let j = CausalTensor::from_vec(vec![1.0; size], &[size]);
        assert_dimension_mismatch(state.momentum_constraint(Some(&j)));
    }
}

#[test]
fn test_momentum_constraint_needs_christoffel_symbols() {
    let state = slice(tensor(&OBLIQUE), CausalTensor::zeros(&[3, 3]), 0.0);
    assert!(matches!(
        state.momentum_constraint(None).unwrap_err().0,
        PhysicsErrorEnum::CalculationError(_)
    ));
}

#[test]
fn test_a_degenerate_f32_metric_is_refused() {
    // Metrics of rank two, γ = u uᵀ + w wᵀ, whose determinant is rounding noise in `f32`.
    for i in 1..200 {
        let t = i as f32 * 0.037;
        let (u, w) = ([1.0, t.sin(), t.cos()], [0.3 * t, 1.1, 0.7]);
        let gamma: Vec<f32> = (0..9)
            .map(|k| u[k / 3] * u[k % 3] + w[k / 3] * w[k % 3])
            .collect();
        let state = AdmState::new(
            CausalTensor::from_vec(gamma, &[3, 3]),
            CausalTensor::ones(&[3, 3]),
            CausalTensor::ones(&[1]),
            CausalTensor::zeros(&[3]),
            0.0,
        );
        assert!(
            matches!(
                state.mean_curvature().unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability(_)
            ),
            "metric {i}"
        );
    }
}
