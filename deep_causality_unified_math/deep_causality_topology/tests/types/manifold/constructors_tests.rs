/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for Manifold constructors covering all error paths in constructors_impl.rs

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    CubicalReggeGeometry, LatticeComplex, Manifold, PointCloud, ReggeGeometry, TopologyErrorEnum,
};

/// Helper to create a valid manifold complex and data
fn setup_valid_manifold_parts() -> (
    deep_causality_topology::SimplicialComplex<f64>,
    CausalTensor<f64>,
) {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let point_cloud = PointCloud::new(points, metadata, 0).unwrap();

    let complex = point_cloud.triangulate(1.2).unwrap();
    // Complex has 3 vertices, 3 edges, 1 face. Total 7 simplices.
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], vec![7]).unwrap();

    (complex, data)
}

// =============================================================================
// new() error paths
// =============================================================================

#[test]
fn test_new_success() {
    let (complex, data) = setup_valid_manifold_parts();
    let manifold = Manifold::new(complex.clone(), data.clone(), 6).expect("a valid manifold");
    assert_eq!(manifold.complex(), &complex);
    assert_eq!(manifold.data(), &data);
    assert_eq!(manifold.metric(), None);
    assert_eq!(manifold.cursor(), 6, "the last cell is a legal cursor");
}

#[test]
fn test_new_data_size_mismatch() {
    let (complex, _) = setup_valid_manifold_parts();

    // Create data with wrong size (5 instead of 7)
    let wrong_data = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0], vec![5]).unwrap();

    let result = Manifold::new(complex, wrong_data, 0);

    assert!(result.is_err(), "Should fail on data size mismatch");
    let err = result.unwrap_err();
    match err.0 {
        TopologyErrorEnum::InvalidInput(ref msg) => {
            assert!(
                msg.contains("Data size"),
                "Error should mention data size: {}",
                msg
            );
        }
        ref e => panic!("Expected InvalidInput error, got {:?}", e),
    }
}

#[test]
fn test_new_cursor_out_of_bounds() {
    let (complex, data) = setup_valid_manifold_parts();

    // Seven cells, so the first illegal cursor is 7.
    let result = Manifold::new(complex, data, 7);

    assert!(result.is_err(), "Should fail on cursor out of bounds");
    let err = result.unwrap_err();
    match err.0 {
        TopologyErrorEnum::IndexOutOfBounds(ref msg) => {
            assert!(
                msg.contains("cursor"),
                "Error should mention cursor: {}",
                msg
            );
        }
        ref e => panic!("Expected IndexOutOfBounds error, got {:?}", e),
    }
}

// =============================================================================
// with_metric() error paths
// =============================================================================

#[test]
fn test_with_metric_success() {
    let (complex, data) = setup_valid_manifold_parts();

    // Metric with the correct number of edge lengths (3 edges)
    let edge_lengths = CausalTensor::new(vec![1.0, 1.1, 1.2], vec![3]).unwrap();
    let metric = ReggeGeometry::new(edge_lengths);

    let manifold = Manifold::with_metric(complex.clone(), data.clone(), Some(metric.clone()), 6)
        .expect("a valid manifold with metric");
    assert_eq!(manifold.complex(), &complex);
    assert_eq!(manifold.data(), &data);
    assert_eq!(manifold.metric(), Some(&metric));
    assert_eq!(manifold.cursor(), 6, "the last cell is a legal cursor");
}

#[test]
fn test_with_metric_edge_length_mismatch() {
    let (complex, data) = setup_valid_manifold_parts();

    // Create metric with wrong number of edge lengths (2 instead of 3)
    let wrong_edge_lengths = CausalTensor::new(vec![1.0, 1.1], vec![2]).unwrap();
    let wrong_metric = ReggeGeometry::new(wrong_edge_lengths);

    let result = Manifold::with_metric(complex, data, Some(wrong_metric), 0);

    assert!(result.is_err(), "Should fail on edge length mismatch");
    let err = result.unwrap_err();
    match err.0 {
        TopologyErrorEnum::InvalidInput(ref msg) => {
            assert!(
                msg.contains("edge_lengths") || msg.contains("1-simplices"),
                "Error should mention edge lengths: {}",
                msg
            );
        }
        ref e => panic!("Expected InvalidInput error, got {:?}", e),
    }
}

#[test]
fn test_with_metric_none_success() {
    let (complex, data) = setup_valid_manifold_parts();

    // None metric should work fine
    let manifold = Manifold::with_metric(complex, data, None, 0).expect("the metric is optional");
    assert_eq!(manifold.metric(), None);
}

// =============================================================================
// clone_shallow() tests
// =============================================================================

#[test]
fn test_clone_shallow() {
    let (complex, data) = setup_valid_manifold_parts();
    let metric = ReggeGeometry::new(CausalTensor::new(vec![1.0, 1.1, 1.2], vec![3]).unwrap());
    let manifold = Manifold::with_metric(complex, data, Some(metric), 3).unwrap();

    let cloned = manifold.clone_shallow();

    // Everything but the cursor is carried across; the cursor returns to 0.
    assert_eq!(manifold.complex(), cloned.complex());
    assert_eq!(manifold.data(), cloned.data());
    assert_eq!(manifold.metric(), cloned.metric());
    assert_eq!(manifold.cursor(), 3);
    assert_eq!(cloned.cursor(), 0);
}

// =============================================================================
// Cubical constructors (Stage C)
// =============================================================================

#[test]
fn test_from_cubical_no_metric() {
    let complex = LatticeComplex::<2, f64>::new([3, 3], [false, false]);
    let data = CausalTensor::new(vec![0.0_f64; 4], vec![4]).unwrap();

    let manifold: Manifold<LatticeComplex<2, f64>, f64> = Manifold::from_cubical(complex, data, 0);

    assert!(manifold.metric().is_none(), "from_cubical sets metric None");
    assert_eq!(manifold.cursor(), 0);
    assert_eq!(manifold.data().len(), 4);
}

#[test]
fn test_from_cubical_preserves_cursor() {
    let complex = LatticeComplex::<2, f64>::new([4, 4], [true, true]);
    let data = CausalTensor::new(vec![1.0_f64; 16], vec![16]).unwrap();

    let manifold = Manifold::from_cubical(complex, data, 7);
    assert_eq!(manifold.cursor(), 7);
}

#[test]
fn test_from_cubical_with_metric_unit() {
    let complex = LatticeComplex::<2, f64>::new([3, 3], [false, false]);
    let data = CausalTensor::new(vec![0.0_f64; 4], vec![4]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::unit();

    let manifold: Manifold<LatticeComplex<2, f64>, f64> =
        Manifold::from_cubical_with_metric(complex, data, metric, 2);

    assert_eq!(
        manifold.metric(),
        Some(&CubicalReggeGeometry::<2, f64>::unit())
    );
    assert_eq!(manifold.cursor(), 2);
}

// =============================================================================
// Non-manifold error paths (check_is_manifold_impl)
// =============================================================================

#[test]
fn test_new_non_manifold_three_triangles_sharing_edge() {
    // Three triangles on the edge (0,1).
    use deep_causality_topology::{Simplex, SimplicialComplexBuilder};
    let mut builder = SimplicialComplexBuilder::new(2);
    builder.add_simplex(Simplex::new(vec![0, 1, 2])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1, 3])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1, 4])).unwrap();
    let complex: deep_causality_topology::SimplicialComplex<f64> = builder.build().unwrap();

    // Count total simplices for data size
    let total: usize = complex
        .skeletons()
        .iter()
        .map(|s| s.simplices().len())
        .sum();
    let data = CausalTensor::new(vec![1.0_f64; total], vec![total]).unwrap();

    let res = Manifold::new(complex, data, 0);
    assert!(res.is_err(), "non-manifold complex must error");
    match res.unwrap_err().0 {
        TopologyErrorEnum::ManifoldError(_) => {}
        other => panic!("Expected ManifoldError, got {:?}", other),
    }
}

#[test]
fn test_with_metric_non_manifold_errors() {
    use deep_causality_topology::{Simplex, SimplicialComplexBuilder};
    let mut builder = SimplicialComplexBuilder::new(2);
    builder.add_simplex(Simplex::new(vec![0, 1, 2])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1, 3])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1, 4])).unwrap();
    let complex: deep_causality_topology::SimplicialComplex<f64> = builder.build().unwrap();

    let total: usize = complex
        .skeletons()
        .iter()
        .map(|s| s.simplices().len())
        .sum();
    let data = CausalTensor::new(vec![1.0_f64; total], vec![total]).unwrap();

    let res = Manifold::with_metric(complex, data, None, 0);
    assert!(res.is_err());
    match res.unwrap_err().0 {
        TopologyErrorEnum::ManifoldError(_) => {}
        other => panic!("Expected ManifoldError, got {:?}", other),
    }
}

#[test]
fn test_with_metric_cursor_out_of_bounds() {
    let (complex, data) = setup_valid_manifold_parts();
    let edge_lengths = CausalTensor::new(vec![1.0, 1.1, 1.2], vec![3]).unwrap();
    let metric = ReggeGeometry::new(edge_lengths);

    let result = Manifold::with_metric(complex, data, Some(metric), 7);
    assert!(result.is_err());
    match result.unwrap_err().0 {
        TopologyErrorEnum::IndexOutOfBounds(_) => {}
        other => panic!("Expected IndexOutOfBounds, got {:?}", other),
    }
}

#[test]
fn test_from_cubical_with_metric_3d() {
    let complex = LatticeComplex::<3, f64>::cubic_torus(2);
    let data = CausalTensor::new(vec![0.0_f64; 8], vec![8]).unwrap();
    let metric = CubicalReggeGeometry::<3, f64>::uniform(0.5);

    let manifold = Manifold::from_cubical_with_metric(complex, data, metric, 0);
    assert_eq!(
        manifold.metric(),
        Some(&CubicalReggeGeometry::<3, f64>::uniform(0.5))
    );
    assert_eq!(manifold.data().len(), 8);
}

// =============================================================================
// Size and emptiness checks
// =============================================================================

#[test]
fn test_with_metric_data_size_mismatch() {
    let (complex, _) = setup_valid_manifold_parts();
    let wrong_data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap(); // 3 != 7
    let edge_lengths = CausalTensor::new(vec![1.0, 1.1, 1.2], vec![3]).unwrap();
    let metric = ReggeGeometry::new(edge_lengths);

    let result = Manifold::with_metric(complex, wrong_data, Some(metric), 0);
    assert!(result.is_err());
    match result.unwrap_err().0 {
        TopologyErrorEnum::InvalidInput(ref msg) => {
            assert!(msg.contains("Data size"));
        }
        other => panic!("Expected InvalidInput, got {:?}", other),
    }
}

#[test]
fn test_with_metric_on_complex_without_1_simplices_with_non_empty_edge_lengths() {
    use deep_causality_topology::{Simplex, SimplicialComplex, Skeleton};

    // Build a SimplicialComplex with only a 0-skeleton (vertices), no 1-simplices.
    let vertices = vec![Simplex::new(vec![0])];
    let skeletons = vec![Skeleton::new(0, vertices)];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(skeletons, vec![], vec![], Vec::new());

    let data = CausalTensor::new(vec![1.0], vec![1]).unwrap();
    let edge_lengths = CausalTensor::new(vec![1.0], vec![1]).unwrap(); // non-empty
    let metric = ReggeGeometry::new(edge_lengths);

    let result = Manifold::with_metric(complex, data, Some(metric), 0);
    assert!(result.is_err());
    match result.unwrap_err().0 {
        TopologyErrorEnum::InvalidInput(ref msg) => {
            assert_eq!(msg, "Metric provided but complex has no 1-simplices");
        }
        other => panic!("Expected InvalidInput, got {:?}", other),
    }
}

#[test]
fn test_new_on_empty_complex_has_no_cell_for_the_cursor() {
    use deep_causality_topology::SimplicialComplex;
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(vec![], vec![], vec![], Vec::new());
    let data = CausalTensor::<f64>::new(vec![], vec![0]).expect("an empty tensor");
    let err = Manifold::new(complex, data, 0).unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::IndexOutOfBounds(_)));
}

#[test]
fn test_new_on_an_empty_vertex_skeleton_has_no_cell_for_the_cursor() {
    use deep_causality_topology::{SimplicialComplex, Skeleton};
    let skeletons = vec![Skeleton::new(0, vec![])]; // empty vertex skeleton
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(skeletons, vec![], vec![], Vec::new());
    let data = CausalTensor::<f64>::new(vec![], vec![0]).expect("an empty tensor");
    let err = Manifold::new(complex, data, 0).unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::IndexOutOfBounds(_)));
}

#[test]
fn test_new_rejects_a_complex_without_vertices() {
    // A complex carrying an edge over an empty 0-skeleton has no vertices, so
    // it describes no manifold. The data still matches the simplex count (one
    // edge, one value), so the size and cursor checks pass and the rejection
    // comes from the manifold criteria.
    use deep_causality_topology::{Simplex, Skeleton};

    let skeletons = vec![
        Skeleton::new(0, Vec::new()),
        Skeleton::new(1, vec![Simplex::new(vec![0, 1])]),
    ];
    let complex: deep_causality_topology::SimplicialComplex<f64> =
        deep_causality_topology::SimplicialComplex::new(skeletons, vec![], vec![], Vec::new());
    let data = CausalTensor::new(vec![1.0], vec![1]).unwrap();

    let err = Manifold::new(complex, data, 0).unwrap_err();
    match err.0 {
        TopologyErrorEnum::ManifoldError(_) => {}
        ref other => panic!("Expected ManifoldError, got {:?}", other),
    }
}

/// A complex built with fewer pre-supplied Hodge ⋆ operators than skeletons is
/// refused when a metric is attached, instead of panicking in a later
/// differential operator.
#[test]
fn test_with_metric_refuses_a_short_hodge_star_list() {
    use deep_causality_linear::CsrMatrix;
    use deep_causality_topology::{Simplex, SimplicialComplex, Skeleton};

    let sk0 = Skeleton::new(0, vec![Simplex::new(vec![0]), Simplex::new(vec![1])]);
    let sk1 = Skeleton::new(1, vec![Simplex::new(vec![0, 1])]);
    let stars = vec![CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0f64), (1, 1, 1.0)]).unwrap()];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(vec![sk0, sk1], vec![], vec![], stars);
    let regge = ReggeGeometry::new(CausalTensor::new(vec![1.0f64], vec![1]).unwrap());
    let data = CausalTensor::new(vec![0.0f64; 3], vec![3]).unwrap();

    let err = Manifold::with_metric(complex, data, Some(regge), 0).unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::DimensionMismatch(_)));
}
