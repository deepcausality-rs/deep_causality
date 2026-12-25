/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Manifold, PointCloud, ReggeGeometry, Simplex, SimplicialManifold};

// Helper to create a manifold with a known metric i.e. Regge geometry
fn setup_manifold_with_metric() -> SimplicialManifold<f64, f64> {
    // Create a single triangle (0-1-2) with known edge lengths.
    // Let's use a 3-4-5 right triangle for easy area calculation.
    // Lengths: 0-1 = 3, 0-2 = 4, 1-2 = 5 (hypotenuse)

    let points = CausalTensor::new(vec![0.0, 0.0, 3.0, 0.0, 0.0, 4.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let point_cloud = PointCloud::new(points, metadata, 0).unwrap();

    let complex = point_cloud.triangulate(6.0).unwrap();

    // We need to manually build the metric (edge lengths).
    // The metric must be a CausalTensor<f64> (1D array of edge lengths).
    // The order corresponds to the order of simplices in the 1-skeleton.

    let skeleton1 = complex.skeletons().get(1).unwrap();
    let num_edges = skeleton1.simplices().len();
    let mut edge_lengths_vec = Vec::with_capacity(num_edges);

    for simplex in skeleton1.simplices() {
        let u = simplex.vertices()[0];
        let v = simplex.vertices()[1];

        // Determine length based on vertices
        let len = if (u == 0 && v == 1) || (u == 1 && v == 0) {
            3.0
        } else if (u == 0 && v == 2) || (u == 2 && v == 0) {
            4.0
        } else if (u == 1 && v == 2) || (u == 2 && v == 1) {
            5.0
        } else {
            1.0 // Should not happen in a single triangle
        };

        edge_lengths_vec.push(len);
    }

    let edge_lengths_tensor = CausalTensor::new(edge_lengths_vec, vec![num_edges]).unwrap();
    let regge = ReggeGeometry::new(edge_lengths_tensor);

    let data_len = complex.total_simplices();
    let data = CausalTensor::new(vec![0.0; data_len], vec![data_len]).unwrap();

    Manifold::with_metric(complex, data, Some(regge), 0).unwrap()
}

#[test]
fn test_simplex_volume_squared_0d() {
    let manifold = setup_manifold_with_metric();
    // Get a vertex (0-simplex)
    let s0 = manifold.complex().skeletons()[0].simplices()[0].clone();

    // Volume squared of a point is 1.0
    let vol_sq = manifold.simplex_volume_squared(&s0).unwrap();
    assert!((vol_sq - 1.0).abs() < 1e-9);
}

#[test]
fn test_simplex_volume_squared_1d() {
    let manifold = setup_manifold_with_metric();
    // Get edge (0,1) which has length 3. Squared = 9.
    let s1 = manifold.complex().skeletons()[1]
        .simplices()
        .iter()
        .find(|s: &&Simplex| s.vertices().contains(&0) && s.vertices().contains(&1))
        .unwrap()
        .clone();

    let vol_sq = manifold.simplex_volume_squared(&s1).unwrap();
    assert!((vol_sq - 9.0).abs() < 1e-9);

    // Edge (0,2) length 4. Squared = 16.
    let s2 = manifold.complex().skeletons()[1]
        .simplices()
        .iter()
        .find(|s: &&Simplex| s.vertices().contains(&0) && s.vertices().contains(&2))
        .unwrap()
        .clone();
    let vol_sq2 = manifold.simplex_volume_squared(&s2).unwrap();
    assert!((vol_sq2 - 16.0).abs() < 1e-9);
}

#[test]
fn test_simplex_volume_squared_2d() {
    let manifold = setup_manifold_with_metric();
    // Triangle (0,1,2). Area = 0.5 * 3 * 4 = 6.
    // Squared Area = 36.
    let s2 = manifold.complex().skeletons()[2].simplices()[0].clone();

    let vol_sq = manifold.simplex_volume_squared(&s2).unwrap();
    assert!(
        (vol_sq - 36.0).abs() < 1e-9,
        "Expected 36.0, got {}",
        vol_sq
    );
}

// =============================================================================
// Coverage: simplex_volume_squared error paths and degenerate cases
// =============================================================================

use deep_causality_topology::TopologyErrorEnum;

/// Construct a manifold without a metric (Manifold::with_metric(_, _, None, _)).
fn setup_manifold_no_metric() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 3.0, 0.0, 0.0, 4.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();
    let complex = pc.triangulate(6.0).unwrap();
    let data_len = complex.total_simplices();
    let data = CausalTensor::new(vec![0.0; data_len], vec![data_len]).unwrap();
    Manifold::with_metric(complex, data, None, 0).unwrap()
}

#[test]
fn test_simplex_volume_squared_no_metric_errors() {
    let manifold = setup_manifold_no_metric();
    let s1 = manifold.complex().skeletons()[1].simplices()[0].clone();
    let err = manifold.simplex_volume_squared(&s1).unwrap_err();
    match err.0 {
        TopologyErrorEnum::ManifoldError(ref msg) => {
            assert!(msg.contains("Metric not found"));
        }
        ref other => panic!("Expected ManifoldError, got {:?}", other),
    }
}

#[test]
fn test_simplex_volume_squared_degenerate_collinear_returns_zero() {
    // The unit (axis-aligned) triangle constructs a non-degenerate complex
    // and passes the triangulate degeneracy checks. The test then injects an
    // edge-length tensor that violates the triangle inequality (1, 1, 5), so
    // the Cayley-Menger determinant inside `Manifold::simplex_volume_squared`
    // has the wrong sign → vol_sq < 0 → returns C::zero() via the clamp.
    // What is under test is the manifold's metric-driven clamp, not the
    // triangulator's geometric rejection. Coordinates only need to satisfy
    // triangulate; the synthetic ReggeGeometry below carries the degeneracy.
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();
    let complex = pc.triangulate(6.0).unwrap();

    let skeleton1 = complex.skeletons().get(1).unwrap();
    let mut edge_lengths_vec = Vec::with_capacity(skeleton1.simplices().len());
    for s in skeleton1.simplices() {
        let u = s.vertices()[0];
        let v = s.vertices()[1];
        let len = match (u.min(v), u.max(v)) {
            (0, 1) => 1.0,
            (0, 2) => 1.0,
            (1, 2) => 5.0, // violates triangle inequality (1 + 1 < 5)
            _ => 1.0,
        };
        edge_lengths_vec.push(len);
    }
    let regge = ReggeGeometry::new(
        CausalTensor::new(edge_lengths_vec, vec![skeleton1.simplices().len()]).unwrap(),
    );
    let data_len = complex.total_simplices();
    let data = CausalTensor::new(vec![0.0; data_len], vec![data_len]).unwrap();
    let manifold = Manifold::with_metric(complex, data, Some(regge), 0).unwrap();

    let s2 = manifold.complex().skeletons()[2].simplices()[0].clone();
    let vol_sq = manifold.simplex_volume_squared(&s2).unwrap();
    assert_eq!(vol_sq, 0.0, "degenerate simplex should clamp to zero");
}

/// The manifold of one `n`-simplex, with the length of each edge given by `length(u, v)`, `u < v`.
fn simplex_with_edge_lengths(
    n: usize,
    length: impl Fn(usize, usize) -> f64,
) -> SimplicialManifold<f64, f64> {
    let mut builder = SimplicialComplexBuilder::new(n);
    builder
        .add_simplex(Simplex::new((0..=n).collect()))
        .expect("one simplex");
    let built: SimplicialComplex<f64> = builder.build().expect("a closed complex");
    // The volume reads edge lengths alone, so unit Hodge operators complete the complex.
    let stars = built
        .skeletons()
        .iter()
        .map(|s| {
            let m = s.simplices().len();
            let diagonal: Vec<_> = (0..m).map(|i| (i, i, 1.0)).collect();
            CsrMatrix::from_triplets(m, m, &diagonal).expect("identity")
        })
        .collect();
    let lengths: Vec<f64> = built.skeletons()[1]
        .simplices()
        .iter()
        .map(|e| length(e.vertices()[0], e.vertices()[1]))
        .collect();
    let edges = lengths.len();
    let regge = ReggeGeometry::new(CausalTensor::new(lengths, vec![edges]).unwrap());
    let boundaries = (1..=n)
        .map(|k| built.boundary_matrix(k).into_owned())
        .collect();
    let complex = SimplicialComplex::new(built.skeletons().clone(), boundaries, vec![], stars);
    let total = complex.total_simplices();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    Manifold::with_metric(complex, data, Some(regge), 0).expect("one simplex is a manifold")
}

/// A regular `n`-simplex of edge `a` has `V² = a²ⁿ (n + 1) / (2ⁿ (n!)²)`
/// (Coxeter, *Regular Polytopes*, §7.7).
#[test]
fn test_simplex_volume_squared_of_regular_simplices() {
    for a in [1.0_f64, 2.0, 0.5] {
        for (n, unit) in [
            (1usize, 1.0),
            (2, 3.0 / 16.0),
            (3, 1.0 / 72.0),
            (4, 5.0 / 9216.0),
            (5, 6.0 / 460_800.0),
        ] {
            let m = simplex_with_edge_lengths(n, |_, _| a);
            let want = unit * a.powi(2 * n as i32);
            let got = m
                .simplex_volume_squared(&Simplex::new((0..=n).collect()))
                .expect("every edge has a length");
            // Relative rounding of a determinant of size n + 2 with entries of order a².
            assert!(
                (got - want).abs() <= 1e-12 * want,
                "n = {n}, a = {a}: got {got}, want {want}"
            );
        }
    }
}

/// A corner of a box with legs 1, 2 and 3 along the axes has volume `1·2·3 / 6 = 1`, and its
/// faces are three right triangles and one oblique one with `4 A² = 1·4 + 4·9 + 9·1 = 49`.
#[test]
fn test_simplex_volume_squared_of_a_box_corner() {
    let leg = [0.0, 1.0, 2.0, 3.0];
    let m = simplex_with_edge_lengths(3, |u, v| {
        if u == 0 {
            leg[v]
        } else {
            f64::hypot(leg[u], leg[v])
        }
    });
    for (simplex, want) in [
        (vec![0, 1, 2, 3], 1.0),
        (vec![0, 1, 2], 1.0),
        (vec![0, 1, 3], 2.25),
        (vec![0, 2, 3], 9.0),
        (vec![1, 2, 3], 12.25),
        (vec![2, 3], 13.0),
    ] {
        let got = m
            .simplex_volume_squared(&Simplex::new(simplex.clone()))
            .expect("every edge has a length");
        assert!((got - want).abs() <= 1e-12 * want, "{simplex:?}: got {got}");
    }
}

// ---------------------------------------------------------------------------
// Edge-length lookup: the key normalisation, the missing 1-skeleton, and a
// metric whose tensor is not the flat per-edge vector the lookup indexes.
// ---------------------------------------------------------------------------

use deep_causality_linear::CsrMatrix;
use deep_causality_topology::{
    ChainComplex, SimplicialComplex, SimplicialComplexBuilder, Skeleton,
};

/// A repeated vertex makes the two ends of a pair compare equal, so the
/// edge-length key is built from the second-then-first ordering. It has to name
/// the same edge as the ordinary case, and a simplex with a repeated vertex has
/// zero volume.
#[test]
fn repeated_vertex_pair_resolves_to_the_same_edge_key() {
    let sk0 = Skeleton::new(0, vec![Simplex::new(vec![0]), Simplex::new(vec![1])]);
    // The 1-skeleton carries the self-pair [0,0] alongside the ordinary edge.
    let sk1 = Skeleton::new(1, vec![Simplex::new(vec![0, 0]), Simplex::new(vec![0, 1])]);
    let sk2 = Skeleton::new(2, vec![Simplex::new(vec![0, 0, 1])]);

    let stars = vec![
        CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0f64), (1, 1, 1.0)]).unwrap(),
        CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0f64), (1, 1, 1.0)]).unwrap(),
        CsrMatrix::from_triplets(1, 1, &[(0, 0, 1.0f64)]).unwrap(),
    ];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(vec![sk0, sk1, sk2], vec![], vec![], stars);

    // |0,0| = 0 and |0,1| = 1.
    let regge = ReggeGeometry::new(CausalTensor::new(vec![0.0f64, 1.0], vec![2]).unwrap());
    let data = CausalTensor::new(vec![0.0f64; 5], vec![5]).unwrap();
    let m: SimplicialManifold<f64, f64> =
        Manifold::with_metric(complex, data, Some(regge), 0).unwrap();

    let vol_sq = m
        .simplex_volume_squared(&Simplex::new(vec![0, 0, 1]))
        .expect("every pair of the simplex resolves to a stored edge");
    assert!(
        vol_sq.abs() < 1e-12,
        "a simplex with a repeated vertex is degenerate; got {vol_sq}"
    );
}

/// Edge lengths are read out of the 1-skeleton, so a complex that has none
/// cannot answer a volume query for anything above a point.
#[test]
fn volume_of_an_edge_without_a_one_skeleton_is_a_dimension_mismatch() {
    let sk0 = Skeleton::new(0, vec![Simplex::new(vec![0]), Simplex::new(vec![1])]);
    let stars = vec![CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0f64), (1, 1, 1.0)]).unwrap()];
    let complex: SimplicialComplex<f64> = SimplicialComplex::new(vec![sk0], vec![], vec![], stars);

    // An empty metric is accepted against a complex with no 1-simplices.
    let regge = ReggeGeometry::new(CausalTensor::new(Vec::<f64>::new(), vec![0]).unwrap());
    let data = CausalTensor::new(vec![0.0f64; 2], vec![2]).unwrap();
    let m: SimplicialManifold<f64, f64> =
        Manifold::with_metric(complex, data, Some(regge), 0).unwrap();

    let err = m
        .simplex_volume_squared(&Simplex::new(vec![0, 1]))
        .unwrap_err();
    match err.0 {
        deep_causality_topology::TopologyErrorEnum::DimensionMismatch(msg) => {
            assert_eq!(msg, "1-skeleton not found");
        }
        other => panic!("expected DimensionMismatch, got {other:?}"),
    }
}

/// The metric is indexed by a single edge index, so its tensor has to be rank 1.
/// A rank-2 tensor of the right element count passes the construction-time size
/// check and then fails the lookup, which is reported rather than panicking.
#[test]
fn rank_two_metric_tensor_fails_the_edge_length_lookup() {
    let points = CausalTensor::new(vec![0.0, 0.0, 3.0, 0.0, 0.0, 4.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let point_cloud = PointCloud::new(points, metadata, 0).unwrap();
    let complex = point_cloud.triangulate(6.0).unwrap();

    let num_edges = complex.skeletons()[1].simplices().len();
    // Same three lengths, shaped as a column instead of a flat vector.
    let regge =
        ReggeGeometry::new(CausalTensor::new(vec![3.0f64, 4.0, 5.0], vec![num_edges, 1]).unwrap());
    let data_len = complex.total_simplices();
    let data = CausalTensor::new(vec![0.0; data_len], vec![data_len]).unwrap();
    let m: SimplicialManifold<f64, f64> =
        Manifold::with_metric(complex, data, Some(regge), 0).unwrap();

    let err = m
        .simplex_volume_squared(&Simplex::new(vec![0, 1]))
        .unwrap_err();
    match err.0 {
        deep_causality_topology::TopologyErrorEnum::IndexOutOfBounds(msg) => {
            assert_eq!(msg, "Edge length not found");
        }
        other => panic!("expected IndexOutOfBounds, got {other:?}"),
    }
}
