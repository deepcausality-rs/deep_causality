/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws every Delaunay triangulation of a planar point set satisfies.
//!
//! - It covers the convex hull: the triangle areas add up to the hull area.
//! - Every input point is a vertex. With `h` points on the hull boundary there are `2n − 2 − h`
//!   triangles, and the complex is a disk, so its Betti numbers are `1, 0, 0`.
//! - No input point lies strictly inside the circumcircle of a triangle.
//!
//! The hull comes from a monotone chain and the circumcircle test from an explicit circumcentre,
//! so neither oracle shares a predicate with the triangulation.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{BaseTopology, Cell, ChainComplex, PointCloud, SimplicialComplex};
use std::collections::BTreeSet;

type P = [f64; 2];

fn cloud(points: &[P]) -> PointCloud<f64, f64> {
    let n = points.len();
    let coords = CausalTensor::new(points.concat(), vec![n, 2]).expect("n x 2 coordinates");
    let metadata = CausalTensor::new(vec![0.0; n], vec![n]).expect("n metadata items");
    PointCloud::new(coords, metadata, 0).expect("a non-empty cloud")
}

fn delaunay(points: &[P]) -> SimplicialComplex<f64> {
    cloud(points)
        .triangulate_delaunay()
        .expect("distinct, non-collinear points")
}

fn triangles(complex: &SimplicialComplex<f64>) -> Vec<[usize; 3]> {
    complex.skeletons()[2]
        .simplices()
        .iter()
        .map(|s| [s.vertices()[0], s.vertices()[1], s.vertices()[2]])
        .collect()
}

/// Twice the signed area of `(a, b, c)`.
fn cross(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// The hull corners met on the way through `points`, without the last one.
fn half_hull(points: impl Iterator<Item = P>) -> Vec<P> {
    let mut chain: Vec<P> = Vec::new();
    for p in points {
        while let [.., a, b] = chain[..]
            && cross(a, b, p) <= 0.0
        {
            chain.pop();
        }
        chain.push(p);
    }
    chain.pop();
    chain
}

/// The corners of the convex hull in counter-clockwise order (Andrew's monotone chain).
fn hull(points: &[P]) -> Vec<P> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("finite coordinates"));
    let mut corners = half_hull(sorted.iter().copied());
    corners.extend(half_hull(sorted.iter().rev().copied()));
    corners
}

fn hull_area(points: &[P]) -> f64 {
    let h = hull(points);
    (1..h.len() - 1)
        .map(|i| cross(h[0], h[i], h[i + 1]) / 2.0)
        .sum()
}

/// Asserts every law of the module documentation. `on_hull` is the number of input points on the
/// hull boundary, corners and edge interiors alike.
fn assert_delaunay(points: &[P], on_hull: usize) {
    let n = points.len();
    let complex = delaunay(points);
    let tris = triangles(&complex);

    assert_eq!(complex.num_cells(0), n);
    assert_eq!(tris.len(), 2 * n - 2 - on_hull, "triangle count");
    assert_eq!(complex.num_cells(1), 3 * n - 3 - on_hull, "edge count");
    let betti: Vec<usize> = (0..3).map(|k| complex.betti_number(k)).collect();
    assert_eq!(betti, [1, 0, 0], "a triangulated disk is contractible");

    let used: BTreeSet<usize> = tris.iter().flatten().copied().collect();
    assert_eq!(used, (0..n).collect(), "every point is a triangle vertex");

    let area: f64 = tris
        .iter()
        .map(|t| cross(points[t[0]], points[t[1]], points[t[2]]).abs() / 2.0)
        .sum();
    let expected = hull_area(points);
    // The sum of n rounded areas, each accurate to a few ulp of the hull area.
    assert!(
        (area - expected).abs() <= 1e-12 * expected,
        "the triangles cover {area} of a hull of area {expected}"
    );

    for t in &tris {
        let (a, b, c) = (points[t[0]], points[t[1]], points[t[2]]);
        // Circumcentre relative to `a`.
        let (bx, by) = (b[0] - a[0], b[1] - a[1]);
        let (cx, cy) = (c[0] - a[0], c[1] - a[1]);
        let d = 2.0 * (bx * cy - by * cx);
        let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
        let (ux, uy) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
        let r = ux.hypot(uy);
        for (i, p) in points.iter().enumerate() {
            let dist = (p[0] - a[0] - ux).hypot(p[1] - a[1] - uy);
            // The radius of a thin triangle loses digits in proportion to r² over its area.
            let slack = 1e-12 * r * (1.0 + r * r / d.abs());
            assert!(
                dist >= r - slack,
                "point {i} is inside the circumcircle of {t:?}: {dist} < {r}"
            );
        }
    }
}

/// `n` points of a linear congruential sequence in the unit square (Knuth's MMIX constants).
fn scattered(n: usize, mut state: u64) -> Vec<P> {
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n).map(|_| [next(), next()]).collect()
}

#[test]
fn test_scattered_points_satisfy_every_law() {
    for seed in 0..40 {
        let points = scattered(4 + seed as usize, seed);
        assert_delaunay(&points, hull(&points).len());
    }
}

#[test]
fn test_a_square_grid_satisfies_every_law() {
    // Every unit cell is cocircular and every hull edge carries collinear points.
    for (nx, ny) in [(2, 2), (3, 3), (5, 4), (2, 7)] {
        let points: Vec<P> = (0..nx * ny)
            .map(|i| [(i % nx) as f64, (i / nx) as f64])
            .collect();
        assert_delaunay(&points, 2 * (nx + ny) - 4);
    }
}

#[test]
fn test_a_rotated_grid_satisfies_every_law_and_has_a_hodge_star() {
    // Rounding the rotated coordinates leaves every collinear line and every cocircular cell
    // off by an ulp. The points arrive in a scrambled order.
    for (step, angle) in (1..40).map(|i| (i, f64::from(i) * 0.31)) {
        let (nx, ny) = (4, 5);
        let n = nx * ny;
        let (s, c) = angle.sin_cos();
        let points: Vec<P> = (0..n)
            .map(|i| (7 * i + step as usize) % n)
            .map(|i| ((i % nx) as f64, (i / nx) as f64))
            .map(|(x, y)| [c * x - s * y, s * x + c * y])
            .collect();
        assert_delaunay(&points, 2 * (nx + ny) - 4);

        // Every triangle is half a unit cell, so none is a sliver.
        let complex = delaunay(&points);
        let ops = complex.hodge_star_operators().expect("no degenerate cell");
        for t in 0..complex.num_cells(2) {
            assert!((ops[2].get_value_at(t, t) - 2.0).abs() < 1e-12);
        }
    }
}

#[test]
fn test_four_nearly_collinear_points_and_an_apex_terminate() {
    // Points 1, 3, 0 and 2 follow one line up to the rounding of their coordinates. Predicates
    // that round disagree about that line, and a cavity grown from their answers never closes.
    let points = [
        [3.46558195414919, 5.290533216895579],
        [1.5318637936655972, 5.801154481450778],
        [4.432441034390987, 5.03522258461798],
        [2.4987228739073934, 5.5458438491731785],
        [0.5106212645551991, 1.9337181604835927],
    ];
    assert_delaunay(&points, 5);
    assert_eq!(
        triangles(&delaunay(&points)),
        [[0, 2, 4], [0, 3, 4], [1, 3, 4]]
    );
}

/// Points whose in-circle or orientation determinant rounds to the wrong sign, with their
/// Delaunay triangles from the same determinants in exact rational arithmetic.
#[test]
fn test_determinants_that_round_to_the_wrong_sign() {
    let cases: [(&[P], &[[usize; 3]]); 7] = [
        (
            &[
                [15800.0, 1920.0],
                [-38.4, 31.6],
                [-28.8, 23.7],
                [48.0, -39.5],
            ],
            &[[0, 1, 2], [0, 2, 3]],
        ),
        (
            &[
                [-0.0003, 0.0055],
                [-0.0009, 0.0165],
                [0.0009, -0.0165],
                [11.0, 0.06],
                [0.0006, -0.011],
            ],
            &[[0, 1, 3], [0, 3, 4], [2, 3, 4]],
        ),
        (
            &[[-2.89, 2.12], [1.12, -5.31], [-4.56, 2.37], [-10.32, -1.89]],
            &[[0, 1, 2], [1, 2, 3]],
        ),
        (
            &[
                [-0.1206, -0.0307],
                [-0.0983, -0.0896],
                [-0.041, -0.0275],
                [-0.0617, -0.0084],
            ],
            &[[0, 1, 2], [0, 2, 3]],
        ),
        (
            &[[0.03, 0.86], [0.31, 0.54], [-0.114, 0.508], [0.32, 0.69]],
            &[[0, 1, 2], [0, 1, 3]],
        ),
        (
            &[[78.5, -69.5], [-12.3, -61.9], [82.3, -24.1], [-15.7, -47.9]],
            &[[0, 1, 3], [0, 2, 3]],
        ),
        (
            &[
                [0.0166, 0.0068],
                [0.016, -0.0012],
                [0.0006, 0.008],
                [0.0, 0.0],
            ],
            &[[0, 1, 3], [0, 2, 3]],
        ),
    ];
    for (points, expected) in cases {
        assert_eq!(triangles(&delaunay(points)), expected, "{points:?}");
    }
}

#[test]
fn test_nearly_cocircular_points_at_a_large_scale() {
    // A power of two scales the in-circle determinant without rounding, so its sign stays.
    let points = [[78.5, -69.5], [-12.3, -61.9], [82.3, -24.1], [-15.7, -47.9]]
        .map(|p: P| p.map(|x| x * 2f64.powi(40)));
    assert_eq!(triangles(&delaunay(&points)), [[0, 1, 3], [0, 2, 3]]);
}

#[test]
fn test_regular_polygons_satisfy_every_law() {
    // Every fifth corner in turn, which visits all of them unless 5 divides n.
    for n in (3..40).filter(|n| n % 5 != 0) {
        let points: Vec<P> = (0..n)
            .map(|i| f64::from(5 * i) * std::f64::consts::TAU / f64::from(n))
            .map(|a| [a.cos(), a.sin()])
            .collect();
        assert_delaunay(&points, points.len());
    }
}

#[test]
fn test_a_hull_sliver_is_removed_up_to_one_hundred_epsilon() {
    // Point 4 lies h inside the bottom edge of the square, so the hull triangle (0, 1, 4) has
    // area h / 2. Without it the bottom edge runs through point 4.
    let bottom = |h: f64| {
        let points = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, h]];
        triangles(&delaunay(&points))
    };
    let limit = 200.0 * f64::EPSILON;
    let without = [[0, 3, 4], [1, 2, 4], [2, 3, 4]];
    assert_eq!(bottom(0.0), without);
    assert_eq!(bottom(limit), without);
    let with = [[0, 1, 4], [0, 3, 4], [1, 2, 4], [2, 3, 4]];
    assert_eq!(bottom(limit.next_up()), with);
}

#[test]
fn test_a_coordinate_that_is_not_a_number_is_rejected() {
    let mut points = scattered(6, 9);
    points[4][1] = f64::NAN;
    let err = cloud(&points).triangulate_delaunay().expect_err("NaN");
    assert!(err.to_string().contains("index 4"), "{err}");
}

#[test]
fn test_a_flat_triangle_is_kept() {
    // The circumradius of the triangle of height h over a unit base is about 1 / (8 h), so its
    // circumcircle reaches far outside the bounding box of the cloud.
    for h in [1e-2, 1e-4, 1e-8, 1e-12] {
        assert_eq!(
            triangles(&delaunay(&[[0.0, 0.0], [1.0, 0.0], [0.5, h]])),
            [[0, 1, 2]],
            "height {h}"
        );
    }
}

#[test]
fn test_a_shallow_dent_in_the_hull_is_filled() {
    // Point 4 lies 1e-4 inside the bottom edge of the square, so the hull is still the square
    // and the flat triangle (0, 1, 4) belongs to the triangulation.
    let points = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 1e-4]];
    assert_delaunay(&points, 4);
    assert!(triangles(&delaunay(&points)).contains(&[0, 1, 4]));
}

#[test]
fn test_a_fine_cluster_inside_a_coarse_cloud_is_triangulated() {
    // The in-circle determinant scales as the fourth power of the spacing.
    for spacing in [1e-3, 1e-4, 1e-5] {
        let mut points = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        points.extend(
            scattered(12, 5)
                .iter()
                .map(|p| [0.4 + spacing * p[0], 0.3 + spacing * p[1]]),
        );
        assert_delaunay(&points, 4);
    }
}

#[test]
fn test_leading_collinear_points_are_kept() {
    // The first point off the line comes last.
    let points = [
        [0.0, 0.0],
        [2.0, 0.0],
        [1.0, 0.0],
        [4.0, 0.0],
        [-1.0, 0.0],
        [1.0, 3.0],
    ];
    assert_delaunay(&points, 6);
}

#[test]
fn test_the_triangulation_does_not_depend_on_the_order_of_the_points() {
    let points = scattered(20, 77);
    let n = points.len();
    let expected: BTreeSet<[usize; 3]> = triangles(&delaunay(&points)).into_iter().collect();
    for shift in [1, 7, 13] {
        // i -> 3 i + shift is a bijection modulo 20.
        let label = |i: usize| (3 * i + shift) % n;
        let relabelled: Vec<P> = (0..n).map(|i| points[label(i)]).collect();
        let got: BTreeSet<[usize; 3]> = triangles(&delaunay(&relabelled))
            .into_iter()
            .map(|t| {
                let mut t = t.map(label);
                t.sort_unstable();
                t
            })
            .collect();
        assert_eq!(got, expected, "shift {shift}");
    }
}

#[test]
fn test_boundary_operators_are_the_simplicial_boundary() {
    let complex = delaunay(&scattered(9, 3));
    assert_eq!(complex.dimension(), 2);
    for k in 1..=2 {
        let d = complex.boundary_operator(k).expect("grades 1 and 2");
        let (rows, cols) = d.shape();
        assert_eq!(
            (rows, cols),
            (complex.num_cells(k - 1), complex.num_cells(k))
        );
        for (col, simplex) in complex.skeletons()[k].simplices().iter().enumerate() {
            let faces = simplex.boundary();
            for (row, face) in complex.skeletons()[k - 1].simplices().iter().enumerate() {
                let sign = faces.iter().find(|(f, _)| f == face).map_or(0, |(_, s)| *s);
                assert_eq!(d.get_value_at(row, col), sign, "d_{k}[{row}, {col}]");
            }
        }
        assert_eq!(
            complex.coboundary_operator(k - 1).expect("grades 0 and 1"),
            &d.transpose()
        );
    }
}

#[test]
fn test_collinearity_is_rejected_up_to_one_hundred_epsilon() {
    // Twice the area of (0,0), (1,0), (1/2, h) is h.
    let limit = 100.0 * f64::EPSILON;
    let at = |h: f64| cloud(&[[0.0, 0.0], [1.0, 0.0], [0.5, h]]).triangulate_delaunay();
    assert!(at(limit).is_err());
    assert!(at(-limit).is_err());
    assert_eq!(triangles(&at(limit.next_up()).expect("above")), [[0, 1, 2]]);
    assert_eq!(
        triangles(&at(-limit.next_up()).expect("below")),
        [[0, 1, 2]]
    );
}
