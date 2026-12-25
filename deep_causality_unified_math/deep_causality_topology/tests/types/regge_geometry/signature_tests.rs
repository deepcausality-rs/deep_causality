/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Signatures that `ReggeGeometry::metric_at` reads from edge lengths.
//!
//! The signature of the Gram matrix is an inertia, so it does not change with the unit of length
//! or with the numbering of the vertices, and lengths taken from points of a `d`-dimensional
//! Euclidean space give exactly `d` positive directions.

use deep_causality_algebra::RealField;
use deep_causality_metric::Metric;
use deep_causality_num::{BFloat16, Float106, FromPrimitive, ToPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ReggeGeometry, Simplex, SimplicialComplex, SimplicialComplexBuilder,
};

/// The complex of a single tetrahedron, whose edges are ordered (0,1), (0,2), (0,3), (1,2), (1,3),
/// (2,3).
fn tetrahedron<R: RealField + FromPrimitive>() -> SimplicialComplex<R> {
    let mut builder = SimplicialComplexBuilder::new(3);
    builder
        .add_simplex(Simplex::new(vec![0, 1, 2, 3]))
        .expect("the simplex has the dimension of the builder");
    builder.build::<R>().expect("a single simplex is a complex")
}

fn signature_of<R: RealField + FromPrimitive>(lengths: [R; 6]) -> Metric {
    let tensor = CausalTensor::new(lengths.to_vec(), vec![6]).expect("six lengths");
    ReggeGeometry::new(tensor).metric_at(&tetrahedron::<R>(), 3, 0)
}

/// Squared lengths with a known Gram determinant and minors, one per signature. The last two belong to no
/// Euclidean tetrahedron.
///
/// - regular: `(3, 0, 0)`
/// - unit square with its diagonals: `(2, 0, 1)`
/// - the points 0, 1, 2, 3 of a line: `(1, 0, 2)`
/// - vertex 0 at distance 1/2 from each corner of an equilateral triangle of side 1, nearer than
///   the centre at `1/√3`: eigenvalues `1/2, 1/2, −1/4`, so `(2, 1, 0)`
/// - radii 1, 3, 5 with sides 1, 3, 1: the 2×2 minors are negative and the determinant positive,
///   `(1, 2, 0)`
fn cases() -> [([f64; 6], Metric); 5] {
    [
        ([1.0; 6], Metric::Euclidean(3)),
        ([1.0, 2.0, 1.0, 1.0, 2.0, 1.0], Metric::PGA(3)),
        (
            [1.0, 4.0, 9.0, 1.0, 4.0, 1.0],
            Metric::Generic { p: 1, q: 0, r: 2 },
        ),
        ([0.25, 0.25, 0.25, 1.0, 1.0, 1.0], Metric::Lorentzian(3)),
        ([1.0, 9.0, 25.0, 1.0, 9.0, 1.0], Metric::Minkowski(3)),
    ]
}

#[test]
fn each_signature_is_recognized_in_every_scalar_type() {
    fn check<R: RealField + FromPrimitive>(count: usize) {
        for (squares, want) in cases().into_iter().take(count) {
            let lengths = squares.map(|s| lift::<R>(s).sqrt());
            assert_eq!(signature_of(lengths), want, "squares {squares:?}");
        }
    }
    // The eigenvalue −0.76 of the last case is 3 % of the longest squared length, 25. Seven bits
    // of fraction resolve 4.7 % for a tetrahedron.
    check::<BFloat16>(4);
    check::<f32>(5);
    check::<f64>(5);
    check::<Float106>(5);
}

#[test]
fn the_signature_does_not_depend_on_the_unit_of_length() {
    for (squares, want) in cases() {
        let lengths = squares.map(f64::sqrt);
        for scale in [1e-60, 1e-7, 1e-3, 1e5, 1e60] {
            let scaled = lengths.map(|l| l * scale);
            assert_eq!(signature_of(scaled), want, "{lengths:?} times {scale}");
        }
    }
}

/// Relabelling the vertices permutes the Gram matrix congruently, so the inertia stays.
#[test]
fn the_signature_does_not_depend_on_the_numbering_of_the_vertices() {
    let index = |a: usize, b: usize| match (a.min(b), a.max(b)) {
        (0, hi) => hi - 1,
        (1, hi) => hi + 1,
        _ => 5,
    };
    for (squares, want) in cases() {
        let lengths = squares.map(f64::sqrt);
        for code in 0..256usize {
            let order = [code & 3, code >> 2 & 3, code >> 4 & 3, code >> 6];
            if (0..4).any(|v| !order.contains(&v)) {
                continue;
            }
            let permuted = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
                .map(|(a, b)| lengths[index(order[a], order[b])]);
            assert_eq!(
                signature_of(permuted),
                want,
                "{lengths:?} in order {order:?}"
            );
        }
    }
}

/// Points drawn in one, two and three dimensions. The lengths are rounded to the working type, and
/// the directions that vanish must still be counted as vanishing.
#[test]
fn points_of_a_subspace_give_as_many_directions_as_the_subspace_has() {
    fn check<R: RealField + FromPrimitive + ToPrimitive>(thin: f64) {
        let mut state = 99u64;
        let mut uniform = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut seen = [0; 4];
        for round in 0..3000 {
            let dimension = 1 + round % 3;
            let p: [[f64; 3]; 4] =
                [(); 4].map(|_| [0, 1, 2].map(|a| if a < dimension { uniform() } else { 0.0 }));
            let edge = |i: usize, j: usize| {
                let square: f64 = (0..3).map(|a| (p[i][a] - p[j][a]).powi(2)).sum();
                square.sqrt()
            };
            let lengths = [
                edge(0, 1),
                edge(0, 2),
                edge(0, 3),
                edge(1, 2),
                edge(1, 3),
                edge(2, 3),
            ];
            let metric = signature_of(lengths.map(lift::<R>));
            let (p_count, q_count, r_count) = metric.signature();
            // Directions beyond the subspace vanish whatever the points are.
            assert!(
                r_count >= 3 - dimension && q_count == 0,
                "{dimension}-dimensional points {p:?} give {metric:?}"
            );
            // A generic sample fills the subspace. `thin` bounds the share of samples whose
            // extent along one direction is below the resolution of the type.
            if p_count == dimension {
                seen[dimension] += 1;
            }
        }
        for (dimension, &count) in seen.iter().enumerate().skip(1) {
            assert!(
                count as f64 >= 1000.0 * (1.0 - thin),
                "only {count} of 1000 samples fill {dimension} dimensions"
            );
        }
    }
    check::<BFloat16>(0.75);
    check::<f32>(0.01);
    check::<f64>(0.0);
}

/// Four vertices in one point span no direction at all.
#[test]
fn coincident_vertices_have_only_vanishing_directions() {
    assert_eq!(signature_of([0.0_f64; 6]).signature(), (0, 0, 3));
}
