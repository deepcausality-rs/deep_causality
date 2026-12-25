/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::PointCloud;
use deep_causality_topology::TopologyErrorEnum;

#[test]
fn test_point_cloud_triangulate_success() {
    // Isosceles Right Triangle points (0,0), (1,0), (0,1)
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    // Radius 1.1 covers edges of length 1.0.
    // Distance (1,0)-(0,1) is sqrt(2) approx 1.414.
    // So with 1.1, we get edges (0,1) and (0,2), but not (1,2).
    let complex = pc.triangulate(1.1);
    assert!(complex.is_ok());
    let sc = complex.unwrap();

    // Expect 3 vertices (0-simplices)
    assert_eq!(sc.skeletons()[0].simplices().len(), 3);
    // Expect 2 edges (1-simplices): (0,1) and (0,2)
    assert_eq!(sc.skeletons()[1].simplices().len(), 2);
    // No 2-simplices (face) expected because not all edges form a clique
    assert_eq!(sc.skeletons().len(), 2);
}

#[test]
fn test_point_cloud_triangulate_complete_triangle() {
    // Equilateral triangle side 1.0
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    // Radius 1.1 should connect everything
    let complex = pc.triangulate(1.1).unwrap();

    assert_eq!(complex.skeletons()[0].simplices().len(), 3);
    assert_eq!(complex.skeletons()[1].simplices().len(), 3); // 3 edges
    assert_eq!(complex.skeletons()[2].simplices().len(), 1); // 1 face
    assert_eq!(complex.max_simplex_dimension(), 2);
}

#[test]
fn test_point_cloud_triangulate_tetrahedron() {
    // Regular tetrahedron-ish (0,0,0), (1,0,0), (0,1,0), (0,0,1)
    // Edges are length 1 or sqrt(2). sqrt(2) ~ 1.414.
    // If we pick radius 1.5, all points should connect.
    let points = CausalTensor::new(
        vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        vec![4, 3],
    )
    .unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0, 1.0], vec![4]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    let complex = pc.triangulate(1.5).unwrap();

    // 0-simplices: 4 vertices
    assert_eq!(complex.skeletons()[0].simplices().len(), 4);

    // 1-simplices: 4 choose 2 = 6 edges
    assert_eq!(complex.skeletons()[1].simplices().len(), 6);

    // 2-simplices: 4 choose 3 = 4 faces
    assert_eq!(complex.skeletons()[2].simplices().len(), 4);

    // 3-simplices: 4 choose 4 = 1 tetrahedron
    assert_eq!(complex.skeletons()[3].simplices().len(), 1);

    assert_eq!(complex.max_simplex_dimension(), 3);
}

#[test]
fn test_point_cloud_triangulate_at_radius_zero_has_no_edges() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    let complex = pc.triangulate(0.0).unwrap();
    assert_eq!(complex.skeletons()[0].simplices().len(), 2);
    assert_eq!(complex.skeletons()[1].simplices().len(), 0);

    // The 0- and 1-skeletons are always present, so the dimension reads 1 without any edge.
    assert_eq!(complex.max_simplex_dimension(), 1);
}

#[test]
fn test_point_cloud_triangulate_caps_top_grade_at_ambient_dim_for_coplanar_2d_corners() {
    // Four coplanar corners of a unit square in 2D ambient. All six pairwise
    // distances are ≤ √2, so with radius 1.5 every edge clique is included.
    // A 3-simplex on the four corners would be flat, so `triangulate` stops
    // at grade 2, the ambient dimension: 4 vertices, 6 edges, 4 triangles.
    let points =
        CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0], vec![4, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0, 1.0], vec![4]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    let complex = pc.triangulate(1.5).unwrap();

    assert_eq!(complex.max_simplex_dimension(), 2);
    assert_eq!(complex.skeletons().len(), 3);
    assert_eq!(complex.skeletons()[0].simplices().len(), 4);
    // Six edges: four sides + two diagonals (both diagonals fit under radius 1.5).
    assert_eq!(complex.skeletons()[1].simplices().len(), 6);
    // Four triangles: the six edges form a complete graph K4, every 3-clique
    // is a 2-simplex.
    assert_eq!(complex.skeletons()[2].simplices().len(), 4);

    // Every corner lies on three of the four triangles, each of area 1/2, so its lumped mass is
    // 3 (1/2) / 3 = 1/2.
    let star_0 = &complex.hodge_star_operators().unwrap()[0];
    for v in 0..4 {
        let mass: f64 = star_0.get_value_at(v, v);
        assert!((mass - 0.5).abs() < 1e-15, "vertex {v}: {mass}");
    }
}

#[test]
fn test_point_cloud_triangulate_caps_top_grade_at_ambient_dim_for_5_coplanar_2d_points() {
    // Five generic-position 2D points with sufficient radius to form many
    // higher-arity cliques. Without the cap, clique expansion would push
    // max_dim to 4 (a flat 4-simplex). With the cap, max_dim is 2.
    //
    // The interior point at (0.5, 0.4) is deliberately off the (0,0)-(1,1)
    // diagonal, so no induced 3-clique forms a collinear triangle. Every
    // 2-simplex the cap admits has strictly positive area, keeping the
    // triangulator's top-volume rejection inactive on this fixture.
    let points = CausalTensor::new(
        vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.5, 0.4],
        vec![5, 2],
    )
    .unwrap();
    let metadata = CausalTensor::new(vec![1.0; 5], vec![5]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    let complex = pc.triangulate(1.5).unwrap();

    assert_eq!(complex.max_simplex_dimension(), 2);
    assert_eq!(complex.skeletons().len(), 3);
}

#[test]
fn test_point_cloud_triangulate_cap_does_not_fire_for_matching_dim_tetrahedron() {
    // 4 points in 3D ambient — the legitimate tetrahedron case. The cap
    // (ambient_dim = 3) does not fire and the 3-simplex is built as before.
    // This is the regression guard for the existing tetrahedron test path.
    let points = CausalTensor::new(
        vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        vec![4, 3],
    )
    .unwrap();
    let metadata = CausalTensor::new(vec![1.0; 4], vec![4]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    let complex = pc.triangulate(1.5).unwrap();
    assert_eq!(complex.max_simplex_dimension(), 3);
}

// -----------------------------------------------------------------------------
// Shape-contract rejection
//
// `PointCloud::new` validates emptiness, matching row counts and cursor range
// only, so a `points` tensor of any rank constructs. `triangulate` reads the
// ambient dimension off axis 1 and must report a `PointCloudError` rather than
// index a shape slice that has no axis 1.
// -----------------------------------------------------------------------------

#[test]
fn test_point_cloud_triangulate_rejects_rank_one_points_tensor() {
    use deep_causality_topology::TopologyError;

    let points = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![4]).unwrap();
    let metadata = CausalTensor::new(vec![0.0; 4], vec![4]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).expect("rank-1 cloud constructs");

    let err = pc.triangulate(1.5).unwrap_err();
    assert!(
        matches!(err, TopologyError(TopologyErrorEnum::PointCloudError(_))),
        "rank-1 coordinates are a documented precondition violation; got: {:?}",
        err
    );
    let msg = format!("{}", err);
    assert!(
        msg.contains("rank-2") && msg.contains("rank 1"),
        "message must name the required and the supplied rank; got: {}",
        msg
    );
}

#[test]
fn test_point_cloud_triangulate_rejects_rank_three_points_tensor() {
    use deep_causality_topology::TopologyError;

    // Shape [2, 2, 2] has an axis 1, so reading the ambient dimension off that axis alone gives
    // 2 and silently triangulates 2 of the 8 coordinates. The rank is refused instead.
    let points =
        CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![2, 2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![0.0; 2], vec![2]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).expect("rank-3 cloud constructs");

    let err = pc.triangulate(2.0).unwrap_err();
    assert!(
        matches!(err, TopologyError(TopologyErrorEnum::PointCloudError(_))),
        "rank-3 coordinates are a precondition violation; got: {:?}",
        err
    );
    assert!(
        format!("{}", err).contains("rank 3"),
        "message must name the supplied rank; got: {}",
        err
    );
}

#[test]
fn test_point_cloud_triangulate_accepts_rank_two_points_tensor_unchanged() {
    // Control for the two rejections above: the N x M path is untouched.
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    let complex = pc.triangulate(1.5).unwrap();
    assert_eq!(complex.max_simplex_dimension(), 2);
}
