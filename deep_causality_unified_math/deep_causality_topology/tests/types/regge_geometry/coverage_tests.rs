/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Coverage tests for the simplicial `ReggeGeometry<R>` curvature and signature
//! paths: the successful 3D tetrahedron dihedral computation, `euclidean_metric_at`,
//! the `SimplexNotFound` lookup error, and the `compute_signature` /
//! `compute_eigenvalues` degenerate / negative-eigenvalue branches.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::utils_tests::create_triangle_complex;
use deep_causality_topology::{BaseTopology, ReggeGeometry, Simplex, SimplicialComplexBuilder};

// --- regge_geometry/curvature.rs ------------------------------------------------------

#[test]
fn test_3d_internal_edge_valid_dihedral_curvature() {
    // Three regular (unit-edge) tetrahedra glued around the shared edge (0,1).
    // The edge (0,1) is internal (every incident face is shared by two tets), so
    // the curvature routine measures the dihedral angle of each of the three.
    let mut builder = SimplicialComplexBuilder::new(3);
    builder.add_simplex(Simplex::new(vec![0, 1, 2, 3])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1, 3, 4])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1, 4, 2])).unwrap();
    let complex = builder.build::<f64>().unwrap();

    let num_edges = complex.num_elements_at_grade(1).unwrap();
    // All-unit edges: every tetrahedron is regular, every face area > 0 and
    // every volume > 0.
    let tensor = CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap();
    let geometry = ReggeGeometry::new(tensor);

    let curvature = geometry
        .calculate_ricci_curvature(&complex)
        .expect("regular-tet curvature must compute");

    // Bones are 1-simplices (edges) in 3D.
    let num_bones = complex.num_elements_at_grade(1).unwrap();
    assert_eq!(curvature.shape(), vec![num_bones]);

    // Three regular tetrahedra cover 3·arccos(1/3) of the full turn around (0,1).
    let idx_01 = complex.skeletons()[1]
        .get_index(&Simplex::new(vec![0, 1]))
        .expect("edge (0,1) present");
    let k = curvature.data()[idx_01];
    let expected = std::f64::consts::TAU - 3.0 * (1.0_f64 / 3.0).acos();
    assert!((k - expected).abs() < 1e-14, "got {k}, expected {expected}");
}

// --- regge_geometry/mod.rs ------------------------------------------------------------

#[test]
fn test_euclidean_metric_at_returns_grade_dim() {
    // euclidean_metric_at is the fast Euclidean fallback: it ignores edge
    // geometry and returns Metric::Euclidean(grade).
    let tensor = CausalTensor::new(vec![1.0; 3], vec![3]).unwrap();
    let geometry = ReggeGeometry::new(tensor);

    assert_eq!(
        geometry.euclidean_metric_at(2),
        deep_causality_multivector::Metric::Euclidean(2)
    );
    assert_eq!(
        geometry.euclidean_metric_at(0),
        deep_causality_multivector::Metric::Euclidean(0)
    );
}

#[test]
fn test_metric_at_non_euclidean_signature_negative_eigenvalue() {
    // A triangle whose edge lengths violate the (Euclidean) triangle inequality
    // produces a Gram matrix with a negative eigenvalue, exercising the `q += 1`
    // (negative / timelike) counting branch in `compute_signature`. Edges of
    // `create_triangle_complex` are (0,1), (0,2), (1,2). With (1,2) far longer
    // than (0,1)+(0,2) the embedding is pseudo-Euclidean.
    let complex = create_triangle_complex();
    let edge_lengths = CausalTensor::new(vec![1.0, 1.0, 5.0], vec![3]).unwrap();
    let geometry = ReggeGeometry::new(edge_lengths);

    // The Gram matrix is [[1, −11.5], [−11.5, 1]] with eigenvalues 12.5 and −10.5, so the
    // signature is (1, 1, 0).
    let metric = geometry.metric_at(&complex, 2, 0);
    assert_eq!(metric.signature(), (1, 1, 0));
}
