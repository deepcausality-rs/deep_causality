/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Manifold, PointCloud, ReggeGeometry, SimplicialManifold};

// The triangle (0,0), (1,0), (0.5,1), of area 1/2, with edges (0,1), (0,2), (1,2). The simplicial
// star comes from the coordinates; the attached `ReggeGeometry` only has to have the right length.
fn setup_triangle_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let point_cloud = PointCloud::new(points, metadata, 0).unwrap();

    let complex = point_cloud.triangulate(1.2).unwrap();
    // Complex has 3 vertices, 3 edges, 1 face. Total 7 simplices.
    let data = CausalTensor::new(vec![10.0, 20.0, 30.0, 1.0, 2.0, 3.0, 100.0], vec![7]).unwrap();
    let metric = ReggeGeometry::new(CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap());

    Manifold::with_metric(complex, data, Some(metric), 0).unwrap()
}

fn assert_close(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() <= 1e-12 * (1.0 + e.abs()),
            "{actual:?} vs {expected:?}"
        );
    }
}

#[test]
fn test_exterior_derivative_d0() {
    let d0_form = setup_triangle_manifold().exterior_derivative(0);
    // f = (10, 20, 30) and (df)(i,j) = f(j) - f(i).
    assert_eq!(d0_form.as_slice(), &[10.0, 20.0, 10.0]);
}

#[test]
fn test_exterior_derivative_d1() {
    let d1_form = setup_triangle_manifold().exterior_derivative(1);
    // (dw)(0,1,2) = w(1,2) - w(0,2) + w(0,1) = 3 - 2 + 1.
    assert_eq!(d1_form.as_slice(), &[2.0]);
}

#[test]
fn test_exterior_derivative_nilpotency() {
    let manifold = setup_triangle_manifold();
    let d0_form = manifold.exterior_derivative(0);
    // Now, apply derivative again. We need to put d0_form back into a manifold
    let mut new_data = vec![0.0; 7];
    new_data[3..6].copy_from_slice(d0_form.as_slice());
    let complex = manifold.complex().clone();
    let manifold2 =
        Manifold::new(complex, CausalTensor::new(new_data, vec![7]).unwrap(), 0).unwrap();
    let d1_of_d0 = manifold2.exterior_derivative(1);
    // d(d(f)) should be zero
    assert_eq!(d1_of_d0.len(), 1);
    assert!((d1_of_d0.as_slice()[0] as f64).abs() < 1e-9);
}

#[test]
fn test_exterior_derivative_out_of_bounds() {
    let manifold = setup_triangle_manifold();
    let d3_form = manifold.exterior_derivative(3);
    assert_eq!(d3_form.len(), 0);
}

// The Whitney masses of the triangle: M_0 = |T| / 3 = 1/6 per vertex, M_2 = 1 / |T| = 2, and
//     M_1[e_ij, e_kl] = I_ik g_jl - I_il g_jk - I_jk g_il + I_jl g_ik,
// where g_ab = grad l_a . grad l_b and I_ab = |T| (1 + delta_ab) / 12. With grad l_0 = (-1,-0.5),
// grad l_1 = (1,-0.5), grad l_2 = (0,1), on the edges (01), (02), (12), 48 M_1 is
//     [[13, 3, -3], [3, 11, 1], [-3, 1, 11]].

#[test]
fn test_hodge_star_k0() {
    let star0 = setup_triangle_manifold().hodge_star(0);
    assert_close(star0.as_slice(), &[10.0 / 6.0, 20.0 / 6.0, 30.0 / 6.0]);
}

#[test]
fn test_hodge_star_k1() {
    let star1 = setup_triangle_manifold().hodge_star(1);
    assert_close(star1.as_slice(), &[10.0 / 48.0, 28.0 / 48.0, 32.0 / 48.0]);
}

#[test]
fn test_hodge_star_k2() {
    let star2 = setup_triangle_manifold().hodge_star(2);
    assert_close(star2.as_slice(), &[200.0]);
}

#[test]
fn test_codifferential_of_the_stored_one_form() {
    // M_1 w = (10, 28, 32)/48, summed into each vertex with the incidence sign and divided by 1/6.
    let delta = setup_triangle_manifold().codifferential(1);
    assert_close(delta.as_slice(), &[-38.0 / 8.0, -22.0 / 8.0, 60.0 / 8.0]);
}

#[test]
fn test_hodge_star_out_of_bounds() {
    let manifold = setup_triangle_manifold();
    let star3 = manifold.hodge_star(3);
    assert_eq!(star3.len(), 0);
}

#[test]
fn test_laplacian_scalar_field_geometric() {
    // The field is linear with gradient (10, 15), so the value at vertex i is
    // -|T| grad l_i . (10, 15) / (|T| / 3) with the sign of the positive Laplacian:
    // 3 (-17.5, 2.5, 15).
    let laplacian = setup_triangle_manifold().laplacian(0);
    assert_close(laplacian.as_slice(), &[-52.5, 7.5, 45.0]);
}
