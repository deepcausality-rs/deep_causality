/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::utils_tests::tetrahedron;
use deep_causality_topology::{
    Manifold, PointCloud, Simplex, SimplicialManifold, SimplicialTopology, TopologyErrorEnum,
};

// Setup function to create a manifold from a point cloud
fn setup_triangle_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let point_cloud = PointCloud::new(points, metadata, 0).unwrap();

    let complex = point_cloud.triangulate(1.2).unwrap();
    // Complex has 3 vertices, 3 edges, 1 face. Total 7 simplices.
    let data = CausalTensor::new(vec![10.0, 20.0, 30.0, 1.0, 2.0, 3.0, 100.0], vec![7]).unwrap();

    Manifold::new(complex, data, 0).unwrap()
}

#[test]
fn test_max_simplex_dimension() {
    let manifold = setup_triangle_manifold();
    // The highest dimension is 2 (the face).
    assert_eq!(manifold.max_simplex_dimension(), 2);
}

#[test]
fn test_num_simplices_at_grade() {
    let manifold = setup_triangle_manifold();

    // Grade 0: 3 vertices
    assert_eq!(manifold.num_simplices_at_grade(0).unwrap(), 3);

    // Grade 1: 3 edges
    assert_eq!(manifold.num_simplices_at_grade(1).unwrap(), 3);

    // Grade 2: 1 face
    assert_eq!(manifold.num_simplices_at_grade(2).unwrap(), 1);

    // Grade 3: Error
    let err = manifold.num_simplices_at_grade(3).unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::DimensionMismatch(_)));
}

#[test]
fn test_get_simplex() {
    let manifold = setup_triangle_manifold();

    assert_eq!(manifold.get_simplex(0, 2).unwrap().vertices(), &[2]);
    assert_eq!(manifold.get_simplex(1, 1).unwrap().vertices(), &[0, 2]);
    assert_eq!(manifold.get_simplex(2, 0).unwrap().vertices(), &[0, 1, 2]);

    let err = manifold.get_simplex(0, 3).unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::IndexOutOfBounds(_)));
    let err = manifold.get_simplex(3, 0).unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::DimensionMismatch(_)));
}

#[test]
fn test_contains_simplex() {
    let manifold = setup_triangle_manifold();

    for present in [vec![0], vec![1, 2], vec![0, 1, 2]] {
        assert!(manifold.contains_simplex(&Simplex::new(present)));
    }
    for absent in [vec![3], vec![1, 3], vec![0, 1, 3]] {
        assert!(!manifold.contains_simplex(&Simplex::new(absent)));
    }
}

/// A tetrahedron has a different cell count at each of the grades 0, 1 and 3, so a grade that
/// reads its neighbour's skeleton shows up.
fn setup_tetrahedron_manifold() -> SimplicialManifold<f64, f64> {
    Manifold::new(
        tetrahedron(),
        CausalTensor::new((0..15).map(f64::from).collect(), vec![15]).unwrap(),
        0,
    )
    .unwrap()
}

#[test]
fn tetrahedron_counts_per_grade() {
    let manifold = setup_tetrahedron_manifold();
    assert_eq!(manifold.max_simplex_dimension(), 3);
    let counts: Vec<_> = (0..4)
        .map(|g| manifold.num_simplices_at_grade(g).unwrap())
        .collect();
    assert_eq!(counts, [4, 6, 4, 1]);
}
