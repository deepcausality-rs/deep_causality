/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `Default`, `Clone`, `PartialEq` and `map` on `SimplicialComplex`.

use deep_causality_linear::CsrMatrix;
use deep_causality_topology::{Simplex, SimplicialComplex, Skeleton};

fn edge_skeletons() -> Vec<Skeleton> {
    vec![
        Skeleton::new(0, vec![Simplex::new(vec![0]), Simplex::new(vec![1])]),
        Skeleton::new(1, vec![Simplex::new(vec![0, 1])]),
    ]
}

fn boundary() -> CsrMatrix<i8> {
    CsrMatrix::from_triplets(2, 1, &[(0, 0, -1), (1, 0, 1)]).expect("a 2 x 1 matrix")
}

/// One edge of length 4 in the plane.
fn edge() -> SimplicialComplex<f64> {
    SimplicialComplex::with_geometry(
        edge_skeletons(),
        vec![boundary()],
        vec![boundary().transpose()],
        vec![0.0, 0.0, 4.0, 0.0],
        2,
    )
}

#[test]
fn test_simplicial_complex_default_is_empty() {
    let sc: SimplicialComplex<f64> = SimplicialComplex::default();
    assert!(sc.skeletons().is_empty());
    assert!(sc.boundary_operators().is_empty());
    assert!(sc.coboundary_operators().is_empty());
    assert_eq!(sc.total_simplices(), 0);
    assert_eq!(sc.max_simplex_dimension(), 0);
}

#[test]
fn test_equality_reads_every_structural_part() {
    let reference = edge();
    assert_eq!(reference, edge());

    let variant = |skeletons, boundaries, coboundaries, coords, dim| {
        SimplicialComplex::with_geometry(skeletons, boundaries, coboundaries, coords, dim)
    };
    let coords = || vec![0.0, 0.0, 4.0, 0.0];
    let d = boundary;
    let t = || boundary().transpose();
    assert_eq!(
        reference,
        variant(edge_skeletons(), vec![d()], vec![t()], coords(), 2)
    );

    // One part differs at a time.
    let relabelled = vec![
        Skeleton::new(0, vec![Simplex::new(vec![0]), Simplex::new(vec![2])]),
        Skeleton::new(1, vec![Simplex::new(vec![0, 2])]),
    ];
    assert_ne!(
        reference,
        variant(relabelled, vec![d()], vec![t()], coords(), 2)
    );
    assert_ne!(
        reference,
        variant(edge_skeletons(), vec![d().neg()], vec![t()], coords(), 2)
    );
    assert_ne!(
        reference,
        variant(edge_skeletons(), vec![d()], vec![t().neg()], coords(), 2)
    );
    let longer = vec![0.0, 0.0, 5.0, 0.0];
    assert_ne!(
        reference,
        variant(edge_skeletons(), vec![d()], vec![t()], longer, 2)
    );
    assert_ne!(
        reference,
        variant(edge_skeletons(), vec![d()], vec![t()], coords(), 1)
    );
    let bare = SimplicialComplex::new(edge_skeletons(), vec![d()], vec![t()], Vec::new());
    assert_ne!(reference, bare);
}

#[test]
fn test_equality_ignores_the_hodge_star_cache() {
    let built = edge();
    built.hodge_star_operators().expect("an edge of length 4");
    assert_eq!(built, edge());
}

#[test]
fn test_clone_carries_the_structure_and_the_supplied_operators() {
    // Without geometry the operators cannot be rebuilt, so the clone must hold them.
    let star = CsrMatrix::from_triplets(2, 2, &[(0, 0, 3.0), (1, 1, 5.0)]).expect("2 x 2");
    let original: SimplicialComplex<f64> = SimplicialComplex::new(
        edge_skeletons(),
        vec![boundary()],
        vec![boundary().transpose()],
        vec![star.clone()],
    );
    let copy = original.clone();
    assert_eq!(copy, original);
    assert_eq!(copy.hodge_star_operators(), Ok(&vec![star]));

    // With geometry and an empty cache, the clone builds its own.
    let lazy = edge().clone();
    assert_eq!(lazy, edge());
    assert_eq!(lazy.hodge_star_operators(), edge().hodge_star_operators());
}

#[test]
fn test_map_applies_to_the_coordinates_and_keeps_the_structure() {
    let mapped: SimplicialComplex<f32> = edge().map(|x| (x * 0.5) as f32);
    let expected: SimplicialComplex<f32> = SimplicialComplex::with_geometry(
        edge_skeletons(),
        vec![boundary()],
        vec![boundary().transpose()],
        vec![0.0, 0.0, 2.0, 0.0],
        2,
    );
    assert_eq!(mapped, expected);

    // The unbuilt operators come from the mapped coordinates: an edge of length 2.
    let ops = mapped.hodge_star_operators().expect("an edge of length 2");
    assert_eq!(ops[0].values(), &[1.0, 1.0]);
    assert_eq!(ops[1].values(), &[0.5]);

    assert_eq!(edge().map(|x| x), edge(), "the identity law");
}

#[test]
fn test_map_reaches_a_type_without_field_operations() {
    let mapped: SimplicialComplex<i32> = edge().map(|x| x as i32);
    let expected: SimplicialComplex<i32> = SimplicialComplex::with_geometry(
        edge_skeletons(),
        vec![boundary()],
        vec![boundary().transpose()],
        vec![0, 0, 4, 0],
        2,
    );
    assert_eq!(mapped, expected);
}
