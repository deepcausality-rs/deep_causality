/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Triangulations and Hodge stars of clouds whose size is far from one.
//!
//! The combinatorics of a triangulation do not depend on the unit of length, and the mass of a
//! `k`-simplex in `n` dimensions scales with the unit to the power `n − 2k`.

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float, Float106, FromPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{PointCloud, SimplicialComplex};
use std::iter::Sum;

trait Scalar: RealField + Float + FromPrimitive + Sum + Default + core::fmt::Debug {}
impl<T: RealField + Float + FromPrimitive + Sum + Default + core::fmt::Debug> Scalar for T {}

fn cloud<R: Scalar, const M: usize>(points: &[[f64; M]], unit: R) -> PointCloud<R, f64> {
    let n = points.len();
    let coords = points
        .concat()
        .iter()
        .map(|&x| lift::<R>(x) * unit)
        .collect();
    let coords = CausalTensor::new(coords, vec![n, M]).expect("n x M coordinates");
    let metadata = CausalTensor::new(vec![0.0; n], vec![n]).expect("n metadata items");
    PointCloud::new(coords, metadata, 0).expect("a non-empty cloud")
}

/// The masses of one grade, in simplex order.
fn masses<R: Scalar>(complex: &SimplicialComplex<R>, k: usize) -> Vec<R> {
    let ops = complex.hodge_star_operators().expect("sound cells");
    let n = complex.skeletons()[k].simplices().len();
    (0..n).map(|i| ops[k].get_value_at(i, i)).collect()
}

/// Seven points in the unit square, two of them on its bottom edge.
const PLANAR: [[f64; 2]; 7] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [1.0, 1.0],
    [0.0, 1.0],
    [0.5, 0.0],
    [0.3, 0.4],
    [0.7, 0.55],
];

#[test]
fn test_the_delaunay_triangulation_does_not_depend_on_the_unit_of_length() {
    fn check<R: Scalar>(units: &[R]) {
        let want = cloud(&PLANAR, R::one())
            .triangulate_delaunay()
            .expect("unit");
        for &unit in units {
            let got = cloud(&PLANAR, unit)
                .triangulate_delaunay()
                .unwrap_or_else(|e| panic!("unit {unit:?}: {e}"));
            assert_eq!(got.skeletons(), want.skeletons(), "unit {unit:?}");
        }
    }
    check::<f32>(&[1e-36, 1e-20, 1e-5, 1e5, 1e20, 1e38]);
    check::<f64>(&[1e-300, 1e-160, 1e-90, 1e-9, 1e9, 1e90, 1e160, 1e308]);
}

/// Coordinates on both ends of the range differ by more than the largest number.
#[test]
fn test_a_square_across_the_whole_range_is_triangulated() {
    let points = [
        [-1.0, -1.0],
        [1.0, -1.0],
        [1.0, 1.0],
        [-1.0, 1.0],
        [0.1, 0.2],
    ];
    let complex = cloud(&points, f64::MAX)
        .triangulate_delaunay()
        .expect("a square");
    assert_eq!(complex.skeletons()[2].simplices().len(), 4);
}

#[test]
fn test_the_rips_complex_does_not_depend_on_the_unit_of_length() {
    let want = cloud(&PLANAR, 1.0_f64).triangulate(0.7).expect("unit");
    assert_eq!(want.skeletons()[2].simplices().len(), 3);
    for exponent in [-1000, -600, -30, 30, 600, 1000] {
        let unit = 2.0_f64.powi(exponent);
        let got = cloud(&PLANAR, unit)
            .triangulate(0.7 * unit)
            .unwrap_or_else(|e| panic!("unit 2^{exponent}: {e}"));
        assert_eq!(got.skeletons(), want.skeletons(), "unit 2^{exponent}");
    }
}

/// Points on a line far from the origin, at distances that vanish in units of their coordinates.
#[test]
fn test_a_cloud_far_from_the_origin_keeps_its_distances() {
    for offset in [1e300, -1e300] {
        let points = [[offset, 0.0], [offset, 1e-30], [offset, 3e-30]];
        let complex = cloud(&points, 1.0_f64)
            .triangulate(2.5e-30)
            .expect("distinct points");
        let edges = complex.skeletons()[1].simplices();
        let edges: Vec<_> = edges.iter().map(|e| e.vertices().clone()).collect();
        assert_eq!(edges, [[0, 1], [1, 2]]);
        for (mass, length) in masses(&complex, 1).iter().zip([1e-30, 2e-30]) {
            assert!((mass * length - 1.0).abs() < 1e-14, "{mass:e}");
        }
    }
}

/// Points in general position in three dimensions, one tetrahedron and a neighbour.
#[test]
fn test_masses_scale_with_the_unit_of_length() {
    fn check<R: Scalar, const M: usize>(points: &[[f64; M]], radius: f64, exponents: &[i32]) {
        let build = |unit: R| {
            cloud(points, unit)
                .triangulate(lift::<R>(radius) * unit)
                .expect("distinct points")
        };
        let reference = build(R::one());
        for &exponent in exponents {
            let two = lift::<R>(2.0);
            let unit = Float::powi(two, exponent);
            let scaled = build(unit);
            for k in 0..=M {
                let factor = Float::powi(two, exponent * (M as i32 - 2 * k as i32));
                let want: Vec<R> = masses(&reference, k).iter().map(|&m| m * factor).collect();
                assert_eq!(masses(&scaled, k), want, "grade {k}, unit 2^{exponent}");
            }
        }
    }
    let solid = [
        [0.0, 0.0, 0.0],
        [1.0, 0.1, 0.0],
        [0.2, 0.9, 0.1],
        [0.3, 0.2, 0.8],
        [0.9, 0.9, 0.9],
    ];
    check::<f64, 2>(
        &[[0.0, 0.0], [1.0, 0.2], [0.3, 0.8]],
        9.0,
        &[-500, -40, 40, 500],
    );
    check::<f64, 3>(&solid, 1.3, &[-300, -20, 20, 300]);
    check::<f32, 3>(&solid, 1.3, &[-40, -20, 20, 40]);
}

/// Six well-shaped small triangles around a point, inside a coarse hull.
#[test]
fn test_a_small_interior_triangle_has_a_hodge_star() {
    for spacing in [1e-7, 1e-9, 1e-12] {
        let mut points = vec![
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
            [0.0, 0.0],
        ];
        points.extend((0..6).map(|i| {
            let (s, c) = (f64::from(i) * std::f64::consts::FRAC_PI_3).sin_cos();
            [spacing * c, spacing * s]
        }));
        let complex = cloud(&points, 1.0_f64)
            .triangulate_delaunay()
            .expect("a cloud");
        let inverse_areas = masses(&complex, 2);
        let want = 4.0 / (3.0_f64.sqrt() * spacing * spacing);
        let small = inverse_areas
            .iter()
            .filter(|&m| (m / want - 1.0).abs() < 1e-9)
            .count();
        assert_eq!(small, 6, "spacing {spacing:e}");
    }
}

/// Triangles that the triangulation keeps have a Hodge star, also when they are thin and lie
/// askew to the axes, where the rounding of the squared area exceeds the area itself.
#[test]
fn test_a_thin_slanted_triangle_has_a_hodge_star() {
    for height in [1e-5, 1e-7, 1e-9, 1e-11] {
        for turn in 1..30 {
            let (s, c) = (0.2 * f64::from(turn)).sin_cos();
            let points = [
                [0.0, 0.0],
                [c, s],
                [0.4 * c - height * s, 0.4 * s + height * c],
            ];
            let complex = cloud(&points, 1.0_f64)
                .triangulate_delaunay()
                .expect("thin");
            let inverse_area = masses(&complex, 2)[0];
            let [_, p, q] = points;
            let area = (p[0] * q[1] - p[1] * q[0]).abs() / 2.0;
            assert!(
                (inverse_area * area - 1.0).abs() < 1e-3,
                "height {height:e}, turn {turn}: {inverse_area} for area {area:e}"
            );
        }
    }
}

/// A cell is degenerate relative to its own longest edge, at every scale.
#[test]
fn test_a_flat_cell_is_refused_at_every_scale() {
    for unit in [1e-100, 1e-6, 1.0, 1e6, 1e100] {
        let points = [[0.0, 0.0], [1.0, 0.0], [0.0, 4e-15]];
        let complex = cloud(&points, unit)
            .triangulate(1.5 * unit)
            .expect("distinct");
        let err = complex.hodge_star_operators().expect_err("a flat triangle");
        assert!(err.to_string().contains("below tolerance"), "{err}");
        assert!(
            cloud(&points, unit).triangulate_delaunay().is_err(),
            "unit {unit:e}"
        );
    }
}

/// Two interior points at `1e-14` of the size of the cloud are distinct. The triangle on them that
/// reaches the hull is a cell of the triangulation, and only its Hodge star is refused.
#[test]
fn test_a_needle_on_two_nearly_equal_points_is_kept_without_a_hodge_star() {
    let points = [
        [-1.0, -1.0],
        [1.0, -1.0],
        [0.1, 1.0],
        [0.0, 0.0],
        [1e-14, 0.0],
    ];
    let complex = cloud(&points, 1.0_f64)
        .triangulate_delaunay()
        .expect("distinct");
    assert_eq!(complex.skeletons()[2].simplices().len(), 5);
    let err = complex.hodge_star_operators().expect_err("a needle");
    assert!(err.to_string().contains("below tolerance"), "{err}");
}

/// The inverse area of a sound triangle of size `1e-30` is `1e60`, which `f32` does not hold.
#[test]
fn test_a_mass_outside_the_range_of_the_scalar_is_an_error() {
    let points = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    for unit in [1e-30_f32, 1e30] {
        let complex = cloud(&points, unit)
            .triangulate_delaunay()
            .expect("a triangle");
        let err = complex.hodge_star_operators().expect_err("out of range");
        assert!(err.to_string().contains("outside the range"), "{err}");
    }
}

/// Regular simplices are far from flat at every precision, also where `100·ε` is close to one.
#[test]
fn test_regular_simplices_are_sound_cells_in_every_precision() {
    fn check<R: Scalar>(slack: f64) {
        for unit in [0.125, 1.0, 8.0] {
            let unit = lift::<R>(unit);
            let complex = cloud(&[[0.0, 0.0], [1.0, 0.0], [0.5, 0.875]], unit)
                .triangulate_delaunay()
                .expect("a triangle");
            let inverse_area = masses(&complex, 2)[0] * unit * unit;
            let want = R::one() / lift::<R>(0.4375);
            assert!(
                Float::abs(inverse_area - want) < lift(slack),
                "{inverse_area:?}"
            );

            // Four unit vectors and (φ/2)(1, 1, 1, 1) are the corners of a regular 4-simplex.
            let g = 1.618;
            let corners = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [g / 2.0, g / 2.0, g / 2.0, g / 2.0],
            ];
            let complex = cloud(&corners, unit)
                .triangulate(lift::<R>(2.0) * unit)
                .expect("a 4-simplex");
            assert_eq!(complex.skeletons()[4].simplices().len(), 1);
            assert!(complex.hodge_star_operators().is_ok());
        }
    }
    check::<BFloat16>(0.1);
    check::<f32>(1e-5);
    check::<f64>(1e-13);
    check::<Float106>(1e-28);
}
