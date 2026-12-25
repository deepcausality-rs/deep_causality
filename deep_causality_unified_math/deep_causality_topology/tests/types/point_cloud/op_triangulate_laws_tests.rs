/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the Vietoris-Rips complex.
//!
//! The k-simplices at radius `r` are the `(k + 1)`-subsets of the points whose pairwise distances
//! are all at most `r`, for `k` up to the ambient dimension. The tests enumerate those subsets
//! directly and compare them with the clique expansion.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    Cell, CellularComplex, ChainComplex, HomologyField, PointCloud, Simplex, SimplicialComplex,
    TopologyErrorEnum,
};
use std::collections::BTreeSet;

fn cloud<const M: usize>(points: &[[f64; M]]) -> PointCloud<f64, f64> {
    let n = points.len();
    let coords = CausalTensor::new(points.concat(), vec![n, M]).expect("n x M coordinates");
    let metadata = CausalTensor::new(vec![0.0; n], vec![n]).expect("n metadata items");
    PointCloud::new(coords, metadata, 0).expect("a non-empty cloud")
}

fn rips<const M: usize>(points: &[[f64; M]], radius: f64) -> SimplicialComplex<f64> {
    cloud(points)
        .triangulate(radius)
        .expect("distinct points triangulate")
}

fn betti(complex: &SimplicialComplex<f64>) -> Vec<usize> {
    (0..=complex.max_dim())
        .map(|k| complex.betti_number(k))
        .collect()
}

/// Every subset of `0..n` with `size` elements whose pairwise distances are at most `radius`, in
/// lexicographic order.
fn cliques<const M: usize>(points: &[[f64; M]], radius: f64, size: usize) -> Vec<Simplex> {
    let near = |i: usize, j: usize| {
        let squared: f64 = (0..M).map(|a| (points[i][a] - points[j][a]).powi(2)).sum();
        squared.sqrt() <= radius
    };
    let mut found: Vec<Vec<usize>> = (0u32..1 << points.len())
        .filter(|mask| mask.count_ones() as usize == size)
        .map(|mask| (0..points.len()).filter(|i| mask >> i & 1 == 1).collect())
        .filter(|s: &Vec<usize>| s.iter().all(|&i| s.iter().all(|&j| near(i, j))))
        .collect();
    found.sort();
    found.into_iter().map(Simplex::new).collect()
}

/// Ten points in no special position: a Weyl sequence with irrational steps.
fn scattered<const M: usize>() -> Vec<[f64; M]> {
    let steps = [2.0_f64.sqrt(), 3.0_f64.sqrt(), 7.0_f64.sqrt()];
    (1..=10)
        .map(|i| std::array::from_fn(|a| (i as f64 * steps[a]).fract()))
        .collect()
}

fn assert_is_the_rips_complex<const M: usize>(points: &[[f64; M]], radius: f64) {
    let complex = rips(points, radius);
    let skeletons = complex.skeletons();
    for k in 0..=M {
        let expected = cliques(points, radius, k + 1);
        match skeletons.get(k) {
            Some(s) => {
                assert_eq!(s.dim(), k);
                assert_eq!(s.simplices(), &expected, "grade {k} at radius {radius}");
            }
            None => assert!(
                expected.is_empty(),
                "grade {k} is missing at radius {radius}"
            ),
        }
    }
    assert!(skeletons.len() <= M.max(1) + 1);

    // The operators are the simplicial boundary and its transpose.
    assert_eq!(complex.boundary_operators().len(), skeletons.len() - 1);
    assert_eq!(complex.coboundary_operators().len(), skeletons.len() - 1);
    for (k, d) in complex.boundary_operators().iter().enumerate() {
        let (lower, upper) = (skeletons[k].simplices(), skeletons[k + 1].simplices());
        assert_eq!(d.shape(), (lower.len(), upper.len()));
        for (col, simplex) in upper.iter().enumerate() {
            let faces = simplex.boundary();
            for (row, face) in lower.iter().enumerate() {
                let sign = faces.iter().find(|(f, _)| f == face).map_or(0, |(_, s)| *s);
                assert_eq!(d.get_value_at(row, col), sign);
            }
        }
        assert_eq!(&complex.coboundary_operators()[k], &d.transpose());
    }
}

#[test]
fn test_simplices_are_exactly_the_cliques_within_the_radius() {
    for radius in [0.0, 0.2, 0.35, 0.5, 0.7, 2.0] {
        assert_is_the_rips_complex(&scattered::<1>(), radius);
        assert_is_the_rips_complex(&scattered::<2>(), radius);
        assert_is_the_rips_complex(&scattered::<3>(), radius);
    }
}

#[test]
fn test_a_distance_equal_to_the_radius_is_an_edge() {
    // The 3-4-5 triangle has exact distances.
    let points = [[0.0, 0.0], [3.0, 0.0], [0.0, 4.0]];
    let counts = |r: f64| {
        let c = rips(&points, r);
        [c.num_cells(1), c.num_cells(2)]
    };
    assert_eq!(counts(3.0_f64.next_down()), [0, 0]);
    assert_eq!(counts(3.0), [1, 0]);
    assert_eq!(counts(4.0_f64.next_down()), [1, 0]);
    assert_eq!(counts(4.0), [2, 0]);
    assert_eq!(counts(5.0_f64.next_down()), [2, 0]);
    assert_eq!(counts(5.0), [3, 1]);
}

#[test]
fn test_six_points_on_a_circle() {
    // The hexagon of side 1 has short diagonals of length sqrt(3) and long ones of length 2.
    let points: Vec<[f64; 2]> = (0..6)
        .map(|i| {
            let (s, c) = (i as f64 * std::f64::consts::FRAC_PI_3).sin_cos();
            [c, s]
        })
        .collect();
    assert_eq!(betti(&rips(&points, 0.9)), [6, 0], "six points");
    assert_eq!(betti(&rips(&points, 1.1)), [1, 1], "a circle");
    // With the short diagonals the clique complex is the boundary of the octahedron.
    let sphere = rips(&points, 1.8);
    assert_eq!(betti(&sphere), [1, 0, 1], "a sphere");
    assert_eq!(sphere.euler_characteristic(), 2);
}

#[test]
fn test_the_octahedron_vertices_give_a_sphere() {
    // Neighbours are at sqrt(2), antipodes at 2.
    let points = [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    let sphere = rips(&points, 1.5);
    let counts: Vec<usize> = (0..=3).map(|k| sphere.num_cells(k)).collect();
    assert_eq!(counts, [6, 12, 8, 0]);
    assert_eq!(betti(&sphere), [1, 0, 1]);
    for k in 0..=2 {
        assert_eq!(
            sphere.betti_number_over(k, HomologyField::Gf2),
            Ok([1, 0, 1][k])
        );
    }
}

#[test]
fn test_two_distant_clusters_are_two_components() {
    let points = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [9.0, 9.0], [9.0, 8.0]];
    let complex = rips(&points, 1.5);
    assert_eq!(betti(&complex), [2, 0, 0]);
}

#[test]
fn test_relabelling_the_points_relabels_the_complex() {
    let points = scattered::<3>();
    let n = points.len();
    // i -> 7 i + 3 is a bijection modulo 10.
    let label = |i: usize| (7 * i + 3) % n;
    let relabelled: Vec<[f64; 3]> = (0..n).map(|i| points[label(i)]).collect();
    let (a, b) = (rips(&points, 0.6), rips(&relabelled, 0.6));

    assert_eq!(betti(&a), betti(&b));
    assert!(a.num_cells(2) > 0, "the radius admits triangles");
    for k in 0..=a.max_dim() {
        let original: BTreeSet<Simplex> = a.cells(k).collect();
        let mapped: BTreeSet<Simplex> = b
            .cells(k)
            .map(|s| Simplex::new(s.vertices().iter().map(|&v| label(v)).collect()))
            .collect();
        assert_eq!(original, mapped, "grade {k}");
    }
}

/// The indices a duplicate-point rejection names, or `None` when the cloud triangulates.
fn duplicate<const M: usize>(points: &[[f64; M]]) -> Option<String> {
    match cloud(points).triangulate(0.0) {
        Ok(_) => None,
        Err(e) => match e.0 {
            TopologyErrorEnum::PointCloudError(msg) if msg.contains("duplicate point") => Some(msg),
            other => panic!("expected a duplicate-point rejection, got {other:?}"),
        },
    }
}

#[test]
fn test_the_duplicate_threshold_is_epsilon_times_the_largest_extent() {
    // Two points at distance d near the origin, and a third that sets the extent of 4 on either
    // axis and in either direction. Listing the far point first or last moves the running
    // minimum and maximum of the bounding box in turn.
    let limit = 4.0 * f64::EPSILON;
    for far in [[4.0, 0.0], [-4.0, 0.0], [0.0, 4.0], [0.0, -4.0]] {
        let sideways = |d: f64| if far[0] == 0.0 { [d, 0.0] } else { [0.0, d] };
        for d in [0.0, limit / 2.0, limit.next_down()] {
            let last = duplicate(&[[0.0, 0.0], sideways(d), far]).expect("a duplicate");
            assert!(last.contains("index 0 matches index 1"), "{last}");
            let first = duplicate(&[far, [0.0, 0.0], sideways(d)]).expect("a duplicate");
            assert!(first.contains("index 1 matches index 2"), "{first}");
        }
        assert_eq!(duplicate(&[[0.0, 0.0], sideways(limit), far]), None);
        assert_eq!(duplicate(&[far, [0.0, 0.0], sideways(limit)]), None);
    }
}

#[test]
fn test_the_extent_is_a_difference_of_coordinates() {
    // Both axes are offset by 8 and span 1, so the threshold is epsilon and not 9 epsilon. The
    // spacing of the numbers just above 8 is 8 epsilon.
    let near = 8.0_f64.next_up();
    assert_eq!(near - 8.0, 8.0 * f64::EPSILON);
    assert_eq!(duplicate(&[[8.0, 8.0], [near, 8.0], [9.0, 9.0]]), None);
}

#[test]
fn test_coincident_points_are_duplicates_without_any_extent() {
    let msg = duplicate(&[[2.0, 5.0], [2.0, 5.0], [2.0, 5.0]]).expect("a duplicate");
    assert!(msg.contains("index 0 matches index 1"), "{msg}");
}

/// Every bound on the dimension gives exactly the cliques up to that size.
#[test]
fn test_cliques_above_the_ambient_dimension_are_simplices() {
    fn check<const M: usize>(radius: f64) {
        let points = scattered::<M>();
        let n = points.len();
        let largest = (1..=n)
            .rev()
            .find(|&size| !cliques(&points, radius, size).is_empty())
            .expect("a vertex is a clique");
        assert!(largest > M + 1, "the radius admits cliques above the cap");
        for max_dimension in [1, M, M + 1, n - 1] {
            let complex = cloud(&points)
                .triangulate_up_to(radius, max_dimension)
                .expect("distinct points triangulate");
            let top = max_dimension.min(largest - 1);
            assert_eq!(complex.skeletons().len(), top + 1);
            for (k, skeleton) in complex.skeletons().iter().enumerate() {
                assert_eq!(skeleton.simplices(), &cliques(&points, radius, k + 1));
            }
            // The boundary of a boundary vanishes in the added grades too.
            for pair in complex.boundary_operators().windows(2) {
                let (rows, cols) = (pair[0].shape().0, pair[1].shape().1);
                for (row, col) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
                    let sum: i32 = (0..pair[1].shape().0)
                        .map(|m| {
                            pair[0].get_value_at(row, m) as i32
                                * pair[1].get_value_at(m, col) as i32
                        })
                        .sum();
                    assert_eq!(sum, 0);
                }
            }
        }
        assert_eq!(
            rips(&points, radius),
            cloud(&points).triangulate_up_to(radius, M).expect("cap")
        );
    }
    check::<1>(0.5);
    check::<2>(0.6);
    check::<3>(0.8);
}

#[test]
fn test_a_full_clique_is_contractible() {
    // Six points of a plane within reach of each other fill the 5-simplex. The complex that stops
    // at the plane is its 2-skeleton, with the ten independent spheres that carries.
    let points = &scattered::<2>()[..6];
    let full = cloud(points).triangulate_up_to(2.0, 5).expect("distinct");
    assert_eq!(betti(&full), [1, 0, 0, 0, 0, 0]);
    assert_eq!(full.euler_characteristic(), 1);
    assert_eq!(betti(&rips(points, 2.0)), [1, 0, 10]);
}

#[test]
fn test_simplices_above_the_ambient_dimension_have_no_volume() {
    let points = scattered::<2>();
    let complex = cloud(&points[..5])
        .triangulate_up_to(2.0, 3)
        .expect("distinct");
    assert_eq!(complex.max_simplex_dimension(), 3);
    let err = complex.hodge_star_operators().expect_err("no volume");
    assert!(err.to_string().contains("top-dimensional simplex"), "{err}");
}

#[test]
fn test_triangulate_up_to_checks_the_shape_and_the_points() {
    let coords = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).expect("a vector");
    let metadata = CausalTensor::new(vec![0.0; 3], vec![3]).expect("metadata");
    let flat: PointCloud<f64, f64> = PointCloud::new(coords, metadata, 0).expect("a cloud");
    assert!(flat.triangulate_up_to(1.0, 2).is_err());
    assert!(
        cloud(&[[0.0, 1.0], [0.0, 1.0]])
            .triangulate_up_to(1.0, 2)
            .is_err()
    );
}
