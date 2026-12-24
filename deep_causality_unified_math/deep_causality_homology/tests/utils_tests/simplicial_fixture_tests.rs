/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The simplicial fixture every other suite in this crate relies on.
//!
//! The Betti numbers of the reference spaces are checked in `tests/traits`. They do not identify
//! the spaces: the cylinder and the Möbius band have the same cell counts and the same homology.
//! The manifold structure checked here tells them apart.

use deep_causality_homology::ChainComplex;
use deep_causality_homology::utils_tests::{SimplicialFixture, reference_spaces};
use deep_causality_linear::MatrixView;

fn space(name: &str) -> SimplicialFixture {
    reference_spaces()
        .into_iter()
        .map(|(cx, _, _)| cx)
        .find(|cx| cx.name() == name)
        .expect("the reference set carries the named space")
}

/// How many `k`-simplices contain each `(k−1)`-simplex.
fn cofaces(cx: &SimplicialFixture, k: usize) -> Vec<usize> {
    let d = cx.boundary_matrix(k);
    let (rows, cols) = d.shape();
    (0..rows)
        .map(|r| {
            (0..cols)
                .filter(|&c| d.get(r, c).expect("in range") != 0)
                .count()
        })
        .collect()
}

/// The connected components of the graph formed by the given edges.
fn components(cx: &SimplicialFixture, edges: &[usize]) -> usize {
    let d1 = cx.boundary_matrix(1);
    let mut label: Vec<Option<usize>> = vec![None; cx.num_cells(0)];
    for &e in edges {
        let ends: Vec<usize> = (0..cx.num_cells(0))
            .filter(|&v| d1.get(v, e).expect("in range") != 0)
            .collect();
        assert_eq!(ends.len(), 2, "an edge has two end points");
        let (a, b) = (
            label[ends[0]].unwrap_or(ends[0]),
            label[ends[1]].unwrap_or(ends[1]),
        );
        label[ends[0]] = Some(a);
        label[ends[1]] = Some(b);
        for l in label.iter_mut().filter(|l| **l == Some(b)) {
            *l = Some(a);
        }
    }
    let mut roots: Vec<usize> = label.into_iter().flatten().collect();
    roots.sort_unstable();
    roots.dedup();
    roots.len()
}

/// In a closed `n`-manifold every `(n−1)`-simplex lies in exactly two `n`-simplices.
#[test]
fn test_the_closed_spaces_have_no_boundary() {
    let closed = [
        "circle",
        "sphere_2",
        "torus_2",
        "real_projective_plane",
        "klein_bottle",
        "torus_3",
    ];
    let mut checked = 0;
    for (cx, _, _) in reference_spaces() {
        if closed.contains(&cx.name()) {
            checked += 1;
            assert!(
                cofaces(&cx, cx.max_dim()).iter().all(|&n| n == 2),
                "{} is a closed manifold",
                cx.name()
            );
        }
    }
    // `torus_3` is withheld under Miri.
    assert_eq!(checked, if cfg!(miri) { 5 } else { 6 });
}

/// The cylinder is bounded by two circles and the Möbius band by one.
#[test]
fn test_the_boundary_circles_separate_the_cylinder_from_the_mobius_band() {
    for (name, circles) in [("cylinder", 2), ("mobius_band", 1)] {
        let cx = space(name);
        let counts = cofaces(&cx, 2);
        assert!(counts.iter().all(|&n| n == 1 || n == 2), "{name}");
        let rim: Vec<usize> = (0..counts.len()).filter(|&e| counts[e] == 1).collect();
        assert_eq!(
            rim.len(),
            6,
            "{name}: three rim edges per side of the strip"
        );
        assert_eq!(components(&cx, &rim), circles, "{name}");
    }
}

/// `∂[0,1,2] = [1,2] − [0,2] + [0,1]`, with the edges in ascending order as rows.
#[test]
fn test_the_boundary_of_a_triangle_is_written_out() {
    let cx = SimplicialFixture::new("triangle", &[&[0, 1, 2]]);
    let d2 = cx.boundary_matrix(2);
    assert_eq!(d2.shape(), (3, 1));
    let column: Vec<i8> = (0..3).map(|r| d2.get(r, 0).expect("in range")).collect();
    assert_eq!(column, vec![1, -1, 1], "rows [0,1], [0,2], [1,2]");

    // ∂[a,b] = [b] − [a].
    let d1 = cx.boundary_matrix(1);
    let rows: Vec<Vec<i8>> = (0..3)
        .map(|r| (0..3).map(|c| d1.get(r, c).expect("in range")).collect())
        .collect();
    assert_eq!(rows, vec![vec![-1, -1, 0], vec![1, 0, -1], vec![0, 1, 1]]);
}

/// Vertex order within a facet, facet order, and repeated or nested facets do not matter.
#[test]
fn test_the_facet_list_is_read_as_a_set() {
    let plain = SimplicialFixture::new("a", &[&[0, 1, 2], &[1, 2, 3]]);
    let messy = SimplicialFixture::new("b", &[&[3, 1, 2], &[2, 0, 1], &[1, 0, 2], &[2, 1], &[3]]);
    assert_eq!(plain.name(), "a");
    assert_eq!(messy.name(), "b");
    assert_eq!(plain.max_dim(), messy.max_dim());
    for k in 0..=3 {
        assert_eq!(plain.num_cells(k), messy.num_cells(k), "grade {k}");
        assert_eq!(plain.boundary_matrix(k), messy.boundary_matrix(k));
    }
}

/// An `n`-simplex has `C(n+1, k+1)` faces of dimension `k`.
#[test]
fn test_a_simplex_generates_every_face() {
    let cx = SimplicialFixture::new("simplex_4", &[&[10, 20, 30, 40, 50]]);
    let counts: Vec<usize> = (0..=5).map(|k| cx.num_cells(k)).collect();
    assert_eq!(counts, vec![5, 10, 10, 5, 1, 0]);
    assert_eq!(cx.max_dim(), 4);
}

#[test]
#[should_panic(expected = "bad: facet [0, 1, 0] repeats a vertex")]
fn test_a_facet_repeating_a_vertex_is_refused() {
    SimplicialFixture::new("bad", &[&[0, 1, 0]]);
}

/// `δ_MAX` maps into the zero group: no rows, and one column per cell of the top grade.
#[test]
fn test_the_coboundary_of_the_last_grade_is_empty() {
    let cx = space("sphere_2");
    assert_eq!(cx.coboundary_matrix(usize::MAX).shape(), (0, 0));
    assert_eq!(cx.coboundary_matrix(2).shape(), (0, 4));
}
