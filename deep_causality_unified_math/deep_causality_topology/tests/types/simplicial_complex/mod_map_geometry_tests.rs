/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests targeting the lazy-Hodge / geometric-data branches of
//! `SimplicialComplex`:
//!
//! - `SimplicialComplex::map` cloning a populated Hodge ⋆ cache and the
//!   `geometric_data` coordinates (src/types/simplicial_complex/mod.rs).
//! - `SimplicialComplex::new` pre-populating the Hodge ⋆ cache from a non-empty
//!   operator vector (src/types/simplicial_complex/constructors/constructors_impl.rs).
//! - `SimplicialTopology::max_simplex_dimension` (trait method, distinct from the
//!   inherent getter), exercised through an explicit fully-qualified call.

use deep_causality_linear::CsrMatrix;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    PointCloud, Simplex, SimplicialComplex, SimplicialTopology, Skeleton,
};

fn triangulated_complex() -> SimplicialComplex<f64> {
    // A non-degenerate triangle in 2D; `triangulate` builds via `with_geometry`
    // so coordinates are retained for the lazy Hodge ⋆ build.
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();
    pc.triangulate(1.1).unwrap()
}

#[test]
fn test_map_applies_to_a_populated_hodge_cache() {
    let complex = triangulated_complex();
    let before = complex
        .hodge_star_operators()
        .expect("a non-degenerate triangle")
        .clone();

    // Tripling the stored operators differs from rebuilding them on tripled coordinates, where
    // the grades scale by 9, 1 and 1/9.
    let mapped: SimplicialComplex<f64> = complex.map(|x| 3.0 * x);
    let after = mapped.hodge_star_operators().expect("the mapped cache");
    assert_eq!(after.len(), 3);
    for (a, b) in after.iter().zip(&before) {
        assert_eq!(a, &b.scale(3.0));
    }
}

#[test]
fn test_new_prepopulates_hodge_cache_from_nonempty_vector() {
    // Single edge: two vertices, one 1-simplex.
    let vertices = vec![Simplex::new(vec![0]), Simplex::new(vec![1])];
    let edges = vec![Simplex::new(vec![0, 1])];
    let skeletons = vec![Skeleton::new(0, vertices), Skeleton::new(1, edges)];
    let d1: CsrMatrix<i8> = CsrMatrix::from_triplets(2, 1, &[(1, 0, 1i8), (0, 0, -1)]).unwrap();

    // Non-empty Hodge ⋆ vector: a 2x2 diagonal for grade 0 and a 1x1 for grade 1.
    let star0: CsrMatrix<f64> =
        CsrMatrix::from_triplets(2, 2, &[(0, 0, 0.5f64), (1, 1, 0.5)]).unwrap();
    let star1: CsrMatrix<f64> = CsrMatrix::from_triplets(1, 1, &[(0, 0, 1.0f64)]).unwrap();

    let complex: SimplicialComplex<f64> = SimplicialComplex::new(
        skeletons,
        vec![d1],
        Vec::new(),
        vec![star0.clone(), star1.clone()],
    );

    // Pre-supplied operators populate the cache directly (constructors_impl
    // `cell.set(...)` branch); the accessor returns them unchanged.
    let ops = complex
        .hodge_star_operators()
        .expect("pre-supplied Hodge ⋆ must be returned verbatim");
    assert_eq!(ops, &vec![star0, star1]);
}

#[test]
fn test_simplicial_topology_trait_max_dimension_via_fully_qualified_call() {
    let complex = triangulated_complex();
    // The inherent `max_simplex_dimension` getter shadows the trait method at
    // the call site, so we invoke the trait method explicitly to exercise the
    // `SimplicialTopology` impl body.
    let dim = <SimplicialComplex<f64> as SimplicialTopology>::max_simplex_dimension(&complex);
    assert_eq!(dim, 2);
}

#[test]
fn test_simplicial_topology_trait_max_dimension_empty() {
    // Empty complex exercises the `unwrap_or(0)` fallback of the trait method.
    let complex: SimplicialComplex<f64> = SimplicialComplex::default();
    let dim = <SimplicialComplex<f64> as SimplicialTopology>::max_simplex_dimension(&complex);
    assert_eq!(dim, 0);
}
