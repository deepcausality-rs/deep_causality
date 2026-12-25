/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_par::MaybeParallel;
use deep_causality_physics::{
    PhysicsErrorEnum, lorenz_gauge_kernel, magnetic_helicity_density_kernel,
    maxwell_gradient_kernel, poynting_vector_kernel, proca_equation_kernel,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Manifold, PointCloud, ReggeGeometry, SimplicialManifold};

// Helper to create a simple triangular manifold with a unit-edge metric
// attached (required by R4.5: `codifferential` / `laplacian` panic without
// a metric; simplicial Hodge ⋆ data lives on the complex cache, so any
// correctly-sized `ReggeGeometry` validates).
fn create_simple_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(
        vec![
            0.0, 0.0, // v0
            1.0, 0.0, // v1
            0.5, 0.866, // v2
        ],
        vec![3, 2],
    )
    .unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    let initial_data = vec![1.0; num_simplices];
    let metric =
        ReggeGeometry::new(CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap());
    Manifold::with_metric(
        complex,
        CausalTensor::new(initial_data, vec![num_simplices]).unwrap(),
        Some(metric),
        0,
    )
    .unwrap()
}

#[test]
fn test_poynting_vector_kernel_valid() {
    // `poynting_vector_kernel` delegates to `euclidean_cross_product_3d`, which reads the spatial
    // components from slots 2, 3 and 4 and writes the result back to the same three slots.
    //
    // E = x, B = y, so S = E x B = z, which lands in slot 4.
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    let s = poynting_vector_kernel(&e, &b).unwrap();

    let d: &[f64] = s.data();
    assert!((d[4] - 1.0).abs() < 1e-12, "e3 component = {}", d[4]);
    for (i, v) in d.iter().enumerate() {
        if i != 4 {
            assert!(v.abs() < 1e-12, "blade {i} should vanish, got {v}");
        }
    }
}

#[test]
fn test_poynting_vector_is_antisymmetric_and_vanishes_on_parallel_fields() {
    // E x B = -(B x E), and E x E = 0. Both hold for any field and pin the cross product.
    // Spatial components live in slots 2, 3 and 4.
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, -0.5, 1.5, 0.25, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    let forward = poynting_vector_kernel(&e, &b).unwrap();
    let reversed = poynting_vector_kernel(&b, &e).unwrap();
    let x: &[f64] = forward.data();
    let y: &[f64] = reversed.data();
    for (i, (f, r)) in x.iter().zip(y).enumerate() {
        assert!((f + r).abs() < 1e-12, "blade {i}: {f} and {r}");
    }

    let parallel = poynting_vector_kernel(&e, &e).unwrap();
    let z: &[f64] = parallel.data();
    for (i, v) in z.iter().enumerate() {
        assert!(v.abs() < 1e-12, "E x E blade {i} = {v}");
    }
}

#[test]
fn test_poynting_vector_kernel_dimension_error() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(vec![0.0, 0.0, 1.0, 0.0], Metric::Euclidean(2)).unwrap();

    let result = poynting_vector_kernel(&e, &b);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_poynting_vector_kernel_nan_error() {
    let e = CausalMultiVector::<f64>::new(
        vec![f64::NAN, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    let result = poynting_vector_kernel(&e, &b);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_magnetic_helicity_density_kernel_valid() {
    // Blades are indexed by bitmask: e1 = 1, e2 = 2, e3 = 4.
    // (2, 3, 5) . (7, -11, 13) = 14 - 33 + 65 = 46.
    let vector = |x: f64, y: f64, z: f64| {
        CausalMultiVector::new(vec![0.0, x, y, 0.0, z, 0.0, 0.0, 0.0], Metric::Euclidean(3))
            .unwrap()
    };
    let h = magnetic_helicity_density_kernel(&vector(2.0, 3.0, 5.0), &vector(7.0, -11.0, 13.0));
    assert_eq!(h.unwrap(), 46.0);
}

#[test]
fn test_magnetic_helicity_density_refuses_non_finite_values() {
    let vector =
        |x: f64| CausalMultiVector::new(vec![0.0, x, 0.0, 0.0], Metric::Euclidean(2)).unwrap();
    for (a, b, stage) in [
        (f64::NAN, 1.0, "input"),
        (1.0, f64::INFINITY, "input"),
        (f64::MAX, 2.0, "result"),
    ] {
        let err = magnetic_helicity_density_kernel(&vector(a), &vector(b)).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m) if m.contains(stage)),
            "({a}, {b}): {err:?}"
        );
    }
}

#[test]
fn test_magnetic_helicity_density_error() {
    let a = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(vec![0.0, 1.0, 0.0, 0.0], Metric::Euclidean(2)).unwrap();

    let result = magnetic_helicity_density_kernel(&a, &b);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// Helper: a purely 1-dimensional complex (vertices + edges only, no faces).
// `exterior_derivative(1)` returns an empty 2-form here (k == max_dim), driving
// `maxwell_gradient_kernel` into its empty/invalid-2-form error branch.
fn create_1d_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 1.0, 2.0], vec![3, 1]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.5).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    let metric =
        ReggeGeometry::new(CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap());
    Manifold::with_metric(
        complex,
        CausalTensor::new(vec![1.0; num_simplices], vec![num_simplices]).unwrap(),
        Some(metric),
        0,
    )
    .unwrap()
}

// Helper: a 4D pentatope (5 points) — the same valid manifold used by the
// GRMHD tests, with 10 edges.
fn create_large_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(
        vec![
            0.0, 0.0, 0.0, 0.0, // v0
            1.0, 0.0, 0.0, 0.0, // v1
            0.0, 1.0, 0.0, 0.0, // v2
            0.0, 0.0, 1.0, 0.0, // v3
            0.0, 0.0, 0.0, 1.0, // v4
        ],
        vec![5, 4],
    )
    .unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 5], vec![5]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.5).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    let metric =
        ReggeGeometry::new(CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap());
    Manifold::with_metric(
        complex,
        CausalTensor::new(vec![1.0; num_simplices], vec![num_simplices]).unwrap(),
        Some(metric),
        0,
    )
    .unwrap()
}

/// The equilateral unit triangle carrying `data`, laid out [3 vertices | 3 edges | 1 face].
fn unit_triangle(data: Vec<f64>, with_metric: bool) -> SimplicialManifold<f64, f64> {
    let points =
        CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.75_f64.sqrt()], vec![3, 2]).unwrap();
    let cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = cloud.triangulate(1.1).unwrap();
    let data = CausalTensor::new(data, vec![7]).unwrap();
    if with_metric {
        let regge = ReggeGeometry::new(CausalTensor::new(vec![1.0; 3], vec![3]).unwrap());
        Manifold::with_metric(complex, data, Some(regge), 0).unwrap()
    } else {
        Manifold::new(complex, data, 0).unwrap()
    }
}

/// Index of the edge `[a, b]` among the 1-simplices.
fn edge(m: &SimplicialManifold<f64, f64>, a: usize, b: usize) -> usize {
    m.complex().skeletons()[1]
        .simplices()
        .iter()
        .position(|s| s.vertices().as_slice() == [a, b])
        .unwrap()
}

#[test]
fn test_maxwell_gradient_is_the_circulation_around_the_face() {
    // Stokes on one face: F[0,1,2] = A[0,1] + A[1,2] - A[0,2]. Every slot of the data slab holds
    // a different value, so reading the vertices or the face instead of the edges shows.
    let m = unit_triangle(vec![100.0, 200.0, 400.0, 2.0, 3.0, 7.0, 1000.0], true);
    let a = &m.data().as_slice()[3..6];
    let want = a[edge(&m, 0, 1)] + a[edge(&m, 1, 2)] - a[edge(&m, 0, 2)];

    let f = maxwell_gradient_kernel(&m).unwrap();
    assert_eq!(f.shape(), &[1]);
    assert_eq!(f.as_slice()[0], want);
}

#[test]
fn test_maxwell_gradient_kernel_empty_2form_error() {
    // 1D complex: exterior_derivative(1) is empty (k == max_dim), tripping the
    // DimensionMismatch guard at fields.rs:34-38.
    let manifold = create_1d_manifold();
    let result = maxwell_gradient_kernel(&manifold);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_lorenz_gauge_of_a_uniform_potential() {
    // A uniform potential a restricted to the edges is A[i,j] = a . (x_j - x_i). Its
    // codifferential is <A, d(lambda_v)> / M_v with the barycentric coordinate lambda_v, whose
    // gradient is constant, and the vertex mass M_v = area / 3:
    //
    //     (delta A)_v = 3 a . grad(lambda_v)
    //
    // With h = sqrt(3)/2 the gradients are (-1, -1/2h), (1, -1/2h) and (0, 1/h).
    let h = 0.75_f64.sqrt();
    let x = [[0.0, 0.0], [1.0, 0.0], [0.5, h]];
    let a = [0.7, -1.9];
    let blank = unit_triangle(vec![0.0; 7], true);
    let mut data = vec![50.0, -60.0, 70.0, 0.0, 0.0, 0.0, 80.0];
    for (i, j) in [(0, 1), (0, 2), (1, 2)] {
        data[3 + edge(&blank, i, j)] = a[0] * (x[j][0] - x[i][0]) + a[1] * (x[j][1] - x[i][1]);
    }

    let delta = lorenz_gauge_kernel(&unit_triangle(data, true)).unwrap();
    let gradients = [[-1.0, -0.5 / h], [1.0, -0.5 / h], [0.0, 1.0 / h]];
    assert_eq!(delta.shape(), &[3]);
    for (v, g) in gradients.iter().enumerate() {
        let want = 3.0 * (a[0] * g[0] + a[1] * g[1]);
        let got: f64 = delta.as_slice()[v];
        assert!(
            (got - want).abs() < 1e-12,
            "vertex {v}: {got}, expected {want}"
        );
    }
}

#[test]
fn test_codifferential_kernels_refuse_a_manifold_without_a_metric() {
    let bare = unit_triangle(vec![1.0; 7], false);
    let full = unit_triangle(vec![1.0; 7], true);
    for err in [
        lorenz_gauge_kernel(&bare).unwrap_err(),
        proca_equation_kernel(&bare, &full, 0.5).unwrap_err(),
    ] {
        assert!(
            matches!(&err.0, PhysicsErrorEnum::CalculationError(m) if m.contains("with_metric")),
            "expected a refusal naming the missing metric, got {err:?}"
        );
    }
    // Only the field is differentiated, so the potential needs no metric.
    assert!(proca_equation_kernel(&full, &bare, 0.5).is_ok());
}

#[test]
fn test_maxwell_gradient_refuses_a_non_finite_result() {
    for potential in [f64::NAN, f64::INFINITY] {
        let m = unit_triangle(vec![1.0, 1.0, 1.0, potential, 1.0, 1.0, 1.0], true);
        assert!(matches!(
            maxwell_gradient_kernel(&m).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_lorenz_gauge_refuses_a_non_finite_result() {
    let m = unit_triangle(vec![1.0, 1.0, 1.0, f64::MAX, f64::MAX, f64::MAX, 1.0], true);
    assert!(matches!(
        lorenz_gauge_kernel(&m).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

// =============================================================================
// Proca Equation Kernel Tests
// =============================================================================

#[test]
fn test_proca_mass_term_reads_the_potential_on_the_edges() {
    // J(m) - J(0) = m^2 A edge by edge. The slab is [3 vertices | 3 edges | 1 face], and the
    // vertex and face values differ from the edge values.
    let field = unit_triangle(vec![9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0], true);
    let potential = unit_triangle(vec![100.0, 200.0, 300.0, 1.0, -2.0, 4.0, 500.0], true);
    let j0 = proca_equation_kernel(&field, &potential, 0.0).unwrap();
    let jm = proca_equation_kernel(&field, &potential, 1.5).unwrap();
    assert_eq!(jm.shape(), &[3]);
    for (i, a) in [1.0, -2.0, 4.0].iter().enumerate() {
        let got: f64 = jm.as_slice()[i] - j0.as_slice()[i];
        assert!(
            (got - 2.25 * a).abs() < 1e-12,
            "edge {i}: {got}, expected {}",
            2.25 * a
        );
    }
}

#[test]
fn test_proca_reads_a_potential_on_a_complex_of_edges_only() {
    // Four points on a line: three edges, as many as the triangle has, and no face.
    let points = CausalTensor::new(vec![0.0, 1.0, 2.0, 3.0], vec![4, 1]).unwrap();
    let cloud = PointCloud::new(points, CausalTensor::<f64>::zeros(&[4]), 0).unwrap();
    let complex = cloud.triangulate(1.1).unwrap();
    let data = CausalTensor::new(vec![9.0, 9.0, 9.0, 9.0, 1.0, -2.0, 4.0], vec![7]).unwrap();
    let potential = Manifold::new(complex, data, 0).unwrap();
    let field = unit_triangle(vec![0.0; 7], true);

    // F = 0, so J = m^2 A.
    let j = proca_equation_kernel(&field, &potential, 2.0).unwrap();
    assert_eq!(j.as_slice(), [4.0, -8.0, 16.0]);
}

#[test]
fn test_proca_refuses_a_field_complex_without_faces() {
    let line = create_1d_manifold();
    assert!(matches!(
        proca_equation_kernel(&line, &line, 0.5).unwrap_err().0,
        PhysicsErrorEnum::DimensionMismatch { .. }
    ));
}

#[test]
fn test_proca_equation_kernel_nan_mass() {
    let field_manifold = create_simple_manifold();
    let potential_manifold = create_simple_manifold();
    let mass = f64::NAN;

    let result = proca_equation_kernel(&field_manifold, &potential_manifold, mass);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_proca_equation_kernel_inf_mass() {
    let field_manifold = create_simple_manifold();
    let potential_manifold = create_simple_manifold();
    let mass = f64::INFINITY;

    let result = proca_equation_kernel(&field_manifold, &potential_manifold, mass);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// Helper: build a 2D triangle manifold whose data slab is supplied verbatim,
// so a test can inject non-finite or huge values into specific form slots.
fn manifold_with_data(data: Vec<f64>) -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(
        vec![
            0.0, 0.0, // v0
            1.0, 0.0, // v1
            0.5, 0.866, // v2
        ],
        vec![3, 2],
    )
    .unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    assert_eq!(data.len(), num_simplices, "data must match total simplices");
    let metric =
        ReggeGeometry::new(CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap());
    Manifold::with_metric(
        complex,
        CausalTensor::new(data, vec![num_simplices]).unwrap(),
        Some(metric),
        0,
    )
    .unwrap()
}

#[test]
fn test_proca_equation_kernel_delta_f_non_finite() {
    // Inject NaN into the field manifold's 2-form (face) slot so codifferential(2)
    // -> delta_f carries non-finite entries (fields.rs:159-163).
    // Standard triangle: 3 verts + 3 edges + 1 face = 7 simplices; the face is
    // the last slot.
    let mut field_data = vec![1.0; 7];
    field_data[6] = f64::NAN; // the single 2-simplex (face)
    let field = manifold_with_data(field_data);
    let potential = create_simple_manifold();

    let result = proca_equation_kernel(&field, &potential, 0.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_proca_equation_kernel_refuses_different_complexes() {
    // The pentatope has 10 edges, the triangle 3.
    let field = create_large_manifold();
    let potential = create_simple_manifold();

    let result = proca_equation_kernel(&field, &potential, 0.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_proca_equation_kernel_a_1form_non_finite() {
    // The 1-form occupies slots 3..6: [3 vertices | 3 edges | 1 face].
    let field = create_simple_manifold();
    let mut pot_data = vec![1.0; 7];
    pot_data[4] = f64::NAN;
    let potential = manifold_with_data(pot_data);

    let result = proca_equation_kernel(&field, &potential, 0.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_proca_equation_kernel_m2_a_overflow() {
    // Finite-but-huge potential 1-form (slots 3..6) times a
    // modest m^2 overflows to inf, tripping the m^2 A guard (fields.rs:194-198).
    let field = create_simple_manifold();
    let mut pot_data = vec![1.0; 7];
    pot_data[4] = f64::MAX;
    let potential = manifold_with_data(pot_data);

    // mass = 10 -> m^2 = 100 (finite); MAX * 100 overflows to +inf.
    let result = proca_equation_kernel(&field, &potential, 10.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_proca_equation_kernel_j_sum_overflow() {
    // delta_f (from a huge-but-finite field 2-form) plus a huge-but-finite
    // m^2 A overflows to ±inf when summed, tripping the final J finiteness guard
    // (fields.rs:210-214) — past both the delta_f and m^2 A finiteness checks.
    let big = 1.0e308_f64; // finite, but big + big overflows to +inf
    let mut field_data = vec![1.0; 7];
    field_data[6] = big; // the 2-simplex (face) -> large finite delta_f
    let field = manifold_with_data(field_data);

    // potential 1-form (slots 3..6) large finite; mass = 1 so
    // m^2 = 1 keeps m^2 A finite, but delta_f + m^2 A overflows on summation.
    let mut pot_data = vec![1.0; 7];
    pot_data[3..6].fill(big);
    let potential = manifold_with_data(pot_data);

    let result = proca_equation_kernel(&field, &potential, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// =============================================================================
// Energy Density Kernel Tests
// =============================================================================

use deep_causality_physics::{energy_density_kernel, lagrangian_density_kernel};

#[test]
fn test_energy_density_kernel_sum_overflow_result_rejected() {
    // Each squared magnitude is finite (≈ f64::MAX), but their *sum* overflows
    // to +inf, so the final result `u = 0.5*(E^2 + B^2)` is non-finite,
    // tripping the result guard at fields.rs:263-267 (past the per-term
    // squared-magnitude finiteness checks). Component = sqrt(MAX) so its square
    // is ≈ MAX (finite), placed at a spatial index.
    let huge = f64::MAX.sqrt();
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, huge, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, huge, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    assert!(
        matches!(
            energy_density_kernel(&e, &b).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// NOTE on fields.rs:317-319 (lagrangian non-finite *result* guard): the result
// is `L = 0.5*(E^2 - B^2)`. By the time this guard is reached, both `e_squared`
// and `b_squared` are individually finite and non-negative. The difference of
// two finite non-negative values lies in [-MAX, MAX] and 0.5*(.) cannot
// overflow, so `L` is always finite here. This guard is therefore defensively
// unreachable for any real f64 input; only the squared-magnitude guards
// (lines 306-310, covered) can fire on extreme inputs.

#[test]
fn test_energy_density_kernel_valid() {
    // E = (1, 0, 0) at indices 2,3,4 (4D multivector)
    // B = (0, 1, 0) at indices 2,3,4
    // u = (│E│² + │B│²) / 2 = (1 + 1) / 2 = 1.0
    let e = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();

    let result = energy_density_kernel(&e, &b);
    assert!(result.is_ok());

    let u = result.unwrap();
    assert!((u - 1.0).abs() < 1e-10, "Expected 1.0, got {}", u);
}

#[test]
fn test_energy_density_kernel_zero_fields() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    let result = energy_density_kernel(&e, &b);
    assert!(result.is_ok());
    assert!(result.unwrap().abs() < 1e-10);
}

#[test]
fn test_energy_density_kernel_dimension_mismatch() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(vec![0.0, 0.0, 1.0, 0.0], Metric::Euclidean(2)).unwrap();

    let result = energy_density_kernel(&e, &b);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_energy_density_kernel_nan_error() {
    let e = CausalMultiVector::<f64>::new(
        vec![f64::NAN, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    let result = energy_density_kernel(&e, &b);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// =============================================================================
// Lagrangian Density Kernel Tests
// =============================================================================

#[test]
fn test_lagrangian_density_kernel_valid() {
    // E = (1, 0, 0), B = (0, 1, 0) at indices 2,3,4
    // L = (│E│² - │B│²) / 2 = (1 - 1) / 2 = 0.0
    let e = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();

    let result = lagrangian_density_kernel(&e, &b);
    assert!(result.is_ok());
    assert!(
        result.unwrap().abs() < 1e-10,
        "Expected 0.0 for equal E and B magnitudes"
    );
}

#[test]
fn test_lagrangian_density_kernel_electric_dominated() {
    // E = (2, 0, 0), B = (0, 1, 0) at indices 2,3,4
    // L = (│E│² - │B│²) / 2 = (4 - 1) / 2 = 1.5
    let e = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();

    let result = lagrangian_density_kernel(&e, &b);
    assert!(result.is_ok());

    let l = result.unwrap();
    assert!((l - 1.5).abs() < 1e-10, "Expected 1.5, got {}", l);
}

#[test]
fn test_lagrangian_density_kernel_magnetic_dominated() {
    // E = (1, 0, 0), B = (0, 2, 0) at indices 2,3,4
    // L = (│E│² - │B│²) / 2 = (1 - 4) / 2 = -1.5
    let e = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![
            0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Euclidean(4),
    )
    .unwrap();

    let result = lagrangian_density_kernel(&e, &b);
    assert!(result.is_ok());

    let l = result.unwrap();
    assert!((l - (-1.5)).abs() < 1e-10, "Expected -1.5, got {}", l);
}

#[test]
fn test_poynting_vector_kernel_nan_b_error() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    assert!(
        matches!(
            poynting_vector_kernel(&e, &b).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_energy_density_kernel_nan_b_error() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    assert!(
        matches!(
            energy_density_kernel(&e, &b).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_lagrangian_density_kernel_nan_b_error() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    // The input guard runs before the squared magnitudes, so a NaN in B alone must be reported as
    // a non-finite *input*. Asserting only `is_err()` admitted the later squared-magnitude guard,
    // which also fires on a NaN and made a guard testing only E indistinguishable from one
    // testing both.
    let err = lagrangian_density_kernel(&e, &b).unwrap_err();
    let message = format!("{err}");
    assert!(
        message.contains("Non-finite input"),
        "a NaN in B alone must trip the input guard; got {message}"
    );
}

// =============================================================================
// Overflow guards: finite inputs whose intermediate products overflow to ±inf,
// exercising the post-computation non-finite checks.
// =============================================================================

#[test]
fn test_poynting_vector_kernel_overflow_result_is_rejected() {
    // Finite but huge spatial components: the cross product overflows to ±inf, tripping the
    // non-finite-result guard (distinct from the non-finite-input guard).
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, f64::MAX, f64::MAX, f64::MAX, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, f64::MAX, f64::MAX, f64::MAX, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    assert!(
        matches!(
            poynting_vector_kernel(&e, &b).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_proca_equation_kernel_m_squared_overflow_is_rejected() {
    // `mass` is finite, but `mass * mass` overflows to inf, tripping the m^2 guard.
    let field_manifold = create_simple_manifold();
    let potential_manifold = create_simple_manifold();
    let result = proca_equation_kernel(&field_manifold, &potential_manifold, f64::MAX);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_energy_density_kernel_overflow_squared_magnitude_is_rejected() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, f64::MAX, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    assert!(
        matches!(
            energy_density_kernel(&e, &b).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_lagrangian_density_kernel_overflow_squared_magnitude_is_rejected() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, f64::MAX, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    assert!(
        matches!(
            lagrangian_density_kernel(&e, &b).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_lagrangian_density_kernel_dimension_mismatch() {
    let e = CausalMultiVector::<f64>::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let b = CausalMultiVector::<f64>::new(vec![0.0, 0.0, 1.0, 0.0], Metric::Euclidean(2)).unwrap();

    let result = lagrangian_density_kernel(&e, &b);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// =============================================================================
// Value tests for the Proca current and the finiteness guards
//
// A wrapper delegation assertion compares the wrapper against its kernel, so both sides carry any
// defect the kernel has and it can never pin the kernel itself. These do.
// =============================================================================

#[test]
fn test_proca_current_is_affine_in_the_mass_squared() {
    // J = delta(F) + m^2 A. With the potential's 1-form equal to 1 in every slot, that is
    //
    //     J(m)[i] = J(0)[i] + m^2
    //
    // component by component, which pins both the square on the mass and the sign of the sum
    // without reimplementing the codifferential.
    let field = create_simple_manifold();
    let potential = create_simple_manifold(); // data is 1.0 at every simplex

    let base = proca_equation_kernel(&field, &potential, 0.0).unwrap();
    for m in [0.5_f64, 1.5, 3.0] {
        let j = proca_equation_kernel(&field, &potential, m).unwrap();
        let b: &[f64] = base.as_slice();
        let v: &[f64] = j.as_slice();
        assert_eq!(v.len(), b.len());
        for (i, (got, zero)) in v.iter().zip(b).enumerate() {
            let want = zero + m * m;
            assert!(
                (got - want).abs() < 1e-12,
                "m = {m}, component {i}: J = {got}, expected J(0) + m^2 = {want}"
            );
        }
    }
}

#[test]
fn test_proca_current_grows_quadratically_not_linearly_with_the_mass() {
    // Doubling the mass must quadruple the mass-dependent part. A mass term built as m + m
    // instead of m * m doubles it instead, and matches the correct answer at m = 2 only.
    let field = create_simple_manifold();
    let potential = create_simple_manifold();

    let j0 = proca_equation_kernel(&field, &potential, 0.0).unwrap();
    let j1 = proca_equation_kernel(&field, &potential, 1.5).unwrap();
    let j2 = proca_equation_kernel(&field, &potential, 3.0).unwrap();

    let a: &[f64] = j0.as_slice();
    let b: &[f64] = j1.as_slice();
    let c: &[f64] = j2.as_slice();
    for i in 0..a.len() {
        let single = b[i] - a[i];
        let doubled = c[i] - a[i];
        assert!(
            (doubled - 4.0 * single).abs() < 1e-12,
            "component {i}: doubling the mass gave {doubled}, expected 4 x {single}"
        );
    }
}

#[test]
fn test_energy_density_reports_the_squared_magnitude_guard_for_a_single_overflowing_field() {
    // Both existing overflow tests give E and B the same huge value, so a guard needing only one
    // of them is indistinguishable from a guard needing both. Overflowing one at a time separates
    // them, and the message says which guard fired.
    let huge = f64::MAX;
    let modest = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let overflowing = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, huge, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    for (e, b, which) in [(&overflowing, &modest, "E"), (&modest, &overflowing, "B")] {
        let err = energy_density_kernel(e, b).unwrap_err();
        let message = format!("{err}");
        assert!(
            message.contains("Non-finite squared magnitude"),
            "{which} alone overflows, so the squared-magnitude guard must fire; got {message}"
        );
    }
}

#[test]
fn test_lagrangian_density_reports_the_squared_magnitude_guard_for_a_single_overflowing_field() {
    let huge = f64::MAX;
    let modest = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let overflowing = CausalMultiVector::<f64>::new(
        vec![0.0, 0.0, huge, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    for (e, b, which) in [(&overflowing, &modest, "E"), (&modest, &overflowing, "B")] {
        let err = lagrangian_density_kernel(e, b).unwrap_err();
        let message = format!("{err}");
        assert!(
            message.contains("Non-finite squared magnitude"),
            "{which} alone overflows, so the squared-magnitude guard must fire; got {message}"
        );
    }
}

/// A two-point line: 2 vertices and 1 edge, so `total_simplices() == 3`.
fn two_point_line_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0], vec![2, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 2], vec![2]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.5).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    let metric =
        ReggeGeometry::new(CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap());
    Manifold::with_metric(
        complex,
        CausalTensor::new(vec![2.0; num_simplices], vec![num_simplices]).unwrap(),
        Some(metric),
        0,
    )
    .unwrap()
}

#[test]
fn test_proca_refuses_a_slab_of_one_form_length_on_another_complex() {
    // A two-point line has 3 simplices in total, as many as the triangle has edges, and carries
    // one edge: the 1-form on it is not a 1-form on the triangle.
    let field = create_simple_manifold();
    let potential = two_point_line_manifold();
    assert_eq!(potential.data().as_slice().len(), 3);
    assert_eq!(field.complex().skeletons()[1].simplices().len(), 3);

    assert!(matches!(
        proca_equation_kernel(&field, &potential, 0.5)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::DimensionMismatch { .. }
    ));
}

/// `(x, y, z)` at the slots 2, 3 and 4 the classical EM kernels read.
fn spatial<R: RealField + FromPrimitive>(v: [f64; 3]) -> CausalMultiVector<R> {
    let mut data = vec![R::zero(); 8];
    for (slot, x) in data[2..5].iter_mut().zip(v) {
        *slot = R::from_f64(x).unwrap();
    }
    CausalMultiVector::new(data, Metric::Euclidean(3)).unwrap()
}

fn check_classical_em<R: RealField + FromPrimitive + MaybeParallel + Debug>() {
    // E = (1, 2, 3), B = (4, -5, 6): E x B = (27, 6, -13), |E|^2 = 14, |B|^2 = 77. Every
    // intermediate is an integer below 2^8, so the results are exact at each scalar type.
    let r = |x: f64| R::from_f64(x).unwrap();
    let (e, b) = (
        spatial::<R>([1.0, 2.0, 3.0]),
        spatial::<R>([4.0, -5.0, 6.0]),
    );
    let s = poynting_vector_kernel(&e, &b).unwrap();
    assert_eq!(s.data(), spatial::<R>([27.0, 6.0, -13.0]).data());
    assert_eq!(energy_density_kernel(&e, &b).unwrap(), r(45.5));
    assert_eq!(lagrangian_density_kernel(&e, &b).unwrap(), r(-31.5));
}

#[test]
fn test_classical_em_kernels_at_each_scalar_type() {
    check_classical_em::<BFloat16>();
    check_classical_em::<f32>();
    check_classical_em::<f64>();
    check_classical_em::<Float106>();
}

#[test]
fn test_classical_em_kernels_refuse_a_multivector_without_three_spatial_slots() {
    let plane = CausalMultiVector::<f64>::new(vec![0.0, 1.0, 2.0, 0.0], Metric::Euclidean(2));
    let plane = plane.unwrap();
    for err in [
        poynting_vector_kernel(&plane, &plane).unwrap_err(),
        energy_density_kernel(&plane, &plane).unwrap_err(),
        lagrangian_density_kernel(&plane, &plane).unwrap_err(),
    ] {
        assert!(
            matches!(&err.0, PhysicsErrorEnum::DimensionMismatch(m) if m.contains("4 components")),
            "{err:?}"
        );
    }
}

#[test]
fn test_classical_em_kernels_refuse_one_operand_without_three_spatial_slots() {
    let full = spatial::<f64>([1.0, 2.0, 3.0]);
    // `unchecked` accepts a component count that does not belong to the metric.
    let short = CausalMultiVector::unchecked(vec![0.0, 1.0, 2.0, 0.0], Metric::Euclidean(3));
    for (e, b) in [(&short, &full), (&full, &short)] {
        for err in [
            poynting_vector_kernel(e, b).unwrap_err(),
            energy_density_kernel(e, b).unwrap_err(),
            lagrangian_density_kernel(e, b).unwrap_err(),
        ] {
            assert!(
                matches!(err.0, PhysicsErrorEnum::DimensionMismatch { .. }),
                "{err:?}"
            );
        }
    }
}
