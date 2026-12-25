/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Queries for simplices the manifold does not hold: a volume over an unknown edge, and
//! `contains_simplex` for the empty simplex and for a grade above the complex.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    Manifold, PointCloud, ReggeGeometry, Simplex, SimplicialManifold, SimplicialTopology,
    TopologyErrorEnum,
};

fn triangle_with_metric() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();
    let complex = pc.triangulate(1.5).unwrap();
    let skel1 = complex.skeletons()[1].clone();
    let regge = ReggeGeometry::new(
        CausalTensor::new(
            vec![1.0_f64; skel1.simplices().len()],
            vec![skel1.simplices().len()],
        )
        .unwrap(),
    );
    let total = complex.total_simplices();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    Manifold::with_metric(complex, data, Some(regge), 0).unwrap()
}

// ---------------------------------------------------------------------------
// Edge-length lookup error path.
// A probed simplex referencing an edge absent from the 1-skeleton triggers
// SimplexNotFound.
// ---------------------------------------------------------------------------

#[test]
fn simplex_volume_squared_with_unknown_edge_is_simplex_not_found() {
    let m = triangle_with_metric();
    // Vertices 0 and 999: the edge (0, 999) is not in the 1-skeleton.
    let bogus = Simplex::new(vec![0, 999]);
    let err = m.simplex_volume_squared(&bogus).unwrap_err();
    assert!(
        matches!(err.0, TopologyErrorEnum::SimplexNotFound),
        "expected SimplexNotFound, got {:?}",
        err.0
    );
}

// ---------------------------------------------------------------------------
// contains_simplex on an empty simplex.
// ---------------------------------------------------------------------------

#[test]
fn contains_simplex_on_empty_simplex_is_false() {
    let m = triangle_with_metric();
    let empty = Simplex::new(vec![]);
    assert!(
        !m.contains_simplex(&empty),
        "an empty simplex is never contained"
    );
}

// ---------------------------------------------------------------------------
// contains_simplex when no skeleton exists for the
// probed simplex's grade (a high-grade simplex on a low-dimensional complex).
// ---------------------------------------------------------------------------

#[test]
fn contains_simplex_for_absent_grade_is_false() {
    let m = triangle_with_metric();
    // A 4-simplex (grade 4) has no skeleton on a 2-complex.
    let high = Simplex::new(vec![0, 1, 2, 3, 4]);
    assert!(
        !m.contains_simplex(&high),
        "no skeleton for the probed grade ⇒ not contained"
    );
}
