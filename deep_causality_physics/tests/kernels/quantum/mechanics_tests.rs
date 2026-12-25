/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{PhysicsErrorEnum, klein_gordon_kernel};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    Manifold, PointCloud, ReggeGeometry, Simplex, SimplicialComplexBuilder, SimplicialManifold,
};

// Helper to create a simple manifold for Klein-Gordon test with a unit-edge
// metric attached (required by R4.5: `klein_gordon_kernel` calls
// `manifold.laplacian()` which now requires a metric).
fn create_simple_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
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

// =============================================================================
// Klein-Gordon Kernel Tests
// =============================================================================

#[test]
fn test_klein_gordon_of_a_constant_field_is_the_mass_term() {
    // The Laplacian of a constant vanishes, so every vertex carries m² ψ = 2.25.
    let kg = klein_gordon_kernel(&create_simple_manifold(), 1.5).unwrap();
    assert_eq!(kg.shape(), [3]);
    for v in kg.as_slice() {
        assert!((v - 2.25).abs() < 1e-14, "got {v}");
    }
}

#[test]
fn test_massless_klein_gordon_is_the_positive_laplacian() {
    // On an equilateral triangle every vertex is equivalent, so the Hodge Laplacian is
    // λ(ψ - mean ψ), and it is positive semi-definite, so λ > 0. The fixture rounds the height
    // √3/2 to 0.866, which sets the tolerance.
    let mut data = vec![0.0f64; 7];
    data[..3].copy_from_slice(&[1.0, 2.0, 6.0]);
    let kg = klein_gordon_kernel(&create_manifold_with_data(data), 0.0).unwrap();
    let v = kg.as_slice();
    let lambda = v[2] / 3.0;
    assert!(lambda > 0.0, "got {v:?}");
    assert!((v[0] + 2.0 * lambda).abs() < 1e-3 * lambda, "got {v:?}");
    assert!((v[1] + lambda).abs() < 1e-3 * lambda, "got {v:?}");
}

#[test]
fn test_klein_gordon_kernel_nan_mass() {
    let manifold = create_simple_manifold();
    let mass = f64::NAN;
    let result = klein_gordon_kernel(&manifold, mass);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_klein_gordon_kernel_inf_mass() {
    let manifold = create_simple_manifold();
    let mass = f64::INFINITY;
    let result = klein_gordon_kernel(&manifold, mass);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// Builds a triangular manifold whose stored field data is supplied by the
// caller, so non-finite or oversized vertex values can be injected to
// exercise the Klein-Gordon finiteness guards.
fn create_manifold_with_data(data: Vec<f64>) -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    assert_eq!(data.len(), num_simplices);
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
fn test_klein_gordon_kernel_nonfinite_laplacian() {
    // NaN vertex data propagates through the exterior derivative into the
    // Hodge-Laplacian, tripping the "Laplacian contains non-finite entries"
    // guard.
    let manifold = create_manifold_with_data(vec![f64::NAN; 7]);
    let result = klein_gordon_kernel(&manifold, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_klein_gordon_kernel_m2_psi_overflow() {
    // Finite-but-huge uniform vertex data combined with a huge (finite) mass
    // makes m^2 * psi overflow to +inf, tripping the "m^2 * psi produced
    // non-finite entries" guard. A uniform field yields a finite (~0)
    // laplacian, so the earlier laplacian guard does not fire, and
    // m^2 = (1e60)^2 = 1e120 is finite, so the m^2 guard does not fire either.
    // 1e120 * 1e200 = 1e320 = +inf (> f64::MAX ~ 1.8e308) trips the guard.
    let manifold = create_manifold_with_data(vec![1e200; 7]);
    let result = klein_gordon_kernel(&manifold, 1e60);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// NOTE on three defensively-unreachable Klein-Gordon guards
// (`klein_gordon_kernel`):
//   * "psi_data is smaller than laplacian data".
//     `vertex_count == laplacian.len()` is the number of 0-simplices (vertices),
//     and `Manifold` stores one datum per simplex, so `psi_data.len() ==
//     total_simplices >= vertex_count` always. The guard never fires.
//   * "psi data contains non-finite entries". To reach this, the *laplacian*
//     guard must first pass. But the Hodge-Laplacian of a 0-form is built from
//     the vertex values; a non-finite vertex value propagates into the
//     laplacian and is caught by the earlier guard, so a finite laplacian
//     implies finite vertex psi. The two conditions are mutually exclusive.
//   * "Klein-Gordon result contains non-finite entries" (`laplacian + m2_psi`).
//     Both summands are already guaranteed finite. The sum overflows to ±inf
//     only if both summands are ~1e308; but a uniform field (which keeps m2_psi
//     large) yields laplacian ≈ 0, and a non-uniform field large enough to push
//     the laplacian near 1e308 overflows the laplacian first. No data
//     configuration makes both summands simultaneously near MAX, so the
//     result-overflow guard is unreachable. An offline scan over magnitudes
//     1e150..1e308 confirmed only the laplacian and m2_psi guards ever fire.

#[test]
fn test_klein_gordon_is_affine_in_the_mass_squared() {
    // KG = laplacian(psi) + m^2 psi. The Laplacian does not depend on the mass, so
    //
    //     KG(m)[i] = KG(0)[i] + m^2 psi[i]
    //
    // vertex by vertex. That pins the square on the mass and the sign of the sum without
    // reimplementing the Hodge Laplacian, which is what left this kernel on `is_ok()` alone.
    //
    // A triangle has three vertices, and the kernel reads the first three slab entries as psi.
    let psi = [1.0_f64, 2.0, 3.0];
    let mut data = vec![0.5f64; 7];
    data[..3].copy_from_slice(&psi);
    let manifold = create_manifold_with_data(data);

    let base = klein_gordon_kernel(&manifold, 0.0).unwrap();
    for m in [0.5_f64, 1.5, 3.0] {
        let kg = klein_gordon_kernel(&manifold, m).unwrap();
        let b: &[f64] = base.as_slice();
        let v: &[f64] = kg.as_slice();
        for i in 0..psi.len() {
            let want = b[i] + m * m * psi[i];
            assert!(
                (v[i] - want).abs() < 1e-12,
                "m = {m}, vertex {i}: KG = {}, expected KG(0) + m^2 psi = {want}",
                v[i]
            );
        }
    }
}

#[test]
fn test_klein_gordon_mass_term_is_quadratic_not_linear() {
    // Doubling the mass must quadruple the mass-dependent part; a term built as m + m only
    // doubles it.
    let psi = [1.0_f64, 2.0, 3.0];
    let mut data = vec![0.5f64; 7];
    data[..3].copy_from_slice(&psi);
    let manifold = create_manifold_with_data(data);

    let k0 = klein_gordon_kernel(&manifold, 0.0).unwrap();
    let k1 = klein_gordon_kernel(&manifold, 1.5).unwrap();
    let k2 = klein_gordon_kernel(&manifold, 3.0).unwrap();

    let a: &[f64] = k0.as_slice();
    let b: &[f64] = k1.as_slice();
    let c: &[f64] = k2.as_slice();
    for i in 0..psi.len() {
        let single = b[i] - a[i];
        let doubled = c[i] - a[i];
        assert!(
            (doubled - 4.0 * single).abs() < 1e-12,
            "vertex {i}: doubling the mass gave {doubled}, expected 4 x {single}"
        );
    }
}

#[test]
fn test_klein_gordon_on_isolated_points_is_the_mass_term() {
    // Without edges the Laplacian vanishes and the manifold stores exactly one value for each vertex.
    let mut builder = SimplicialComplexBuilder::new(0);
    for vertex in 0..3 {
        builder.add_simplex(Simplex::new(vec![vertex])).unwrap();
    }
    let psi = CausalTensor::new(vec![1.0, -2.0, 4.0], vec![3]).unwrap();
    let points: SimplicialManifold<f64, f64> =
        Manifold::new(builder.build().unwrap(), psi, 0).unwrap();
    let kg = klein_gordon_kernel(&points, 3.0).unwrap();
    assert_eq!(kg.as_slice(), [9.0, -18.0, 36.0]);
}

#[test]
fn test_klein_gordon_refuses_a_triangle_without_a_metric() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let complex = PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0)
        .unwrap()
        .triangulate(1.1)
        .unwrap();
    let n = complex.total_simplices();
    let bare: SimplicialManifold<f64, f64> = Manifold::new(
        complex,
        CausalTensor::new(vec![1.0; n], vec![n]).unwrap(),
        0,
    )
    .unwrap();
    let err = klein_gordon_kernel(&bare, 1.0).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::CalculationError(m) if m.contains("with_metric")),
        "{err:?}"
    );
}
