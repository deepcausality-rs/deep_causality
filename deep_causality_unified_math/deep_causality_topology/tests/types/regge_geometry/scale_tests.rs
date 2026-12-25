/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Angles and signatures of simplices whose size, or the size of one of their directions, is far
//! from one.
//!
//! Both quantities are ratios of lengths, so every unit of length gives the same answer as long as
//! the lengths themselves are normal numbers. A direction much shorter than the longest edge still
//! counts when the lengths resolve it.

use deep_causality_algebra::RealField;
use deep_causality_metric::Metric;
use deep_causality_num::{BFloat16, Float106, FromPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ReggeGeometry, Simplex, SimplicialComplex, SimplicialComplexBuilder,
};
use std::f64::consts::PI;

/// The boundary of the `(dim + 1)`-simplex, a sphere without boundary bones.
fn sphere<R: RealField>(dim: usize) -> SimplicialComplex<R> {
    let mut builder = SimplicialComplexBuilder::new(dim);
    for skip in 0..dim + 2 {
        let cell = (0..dim + 2).filter(|&v| v != skip).collect();
        builder.add_simplex(Simplex::new(cell)).expect("a cell");
    }
    builder.build().expect("a sphere is a complex")
}

/// The deficits of the sphere whose edges all have length `edge`.
fn regular_deficits<R: RealField>(dim: usize, edge: R) -> Vec<R> {
    let complex = sphere::<R>(dim);
    let n = complex.skeletons()[1].simplices().len();
    let lengths = CausalTensor::new(vec![edge; n], vec![n]).expect("one length per edge");
    ReggeGeometry::new(lengths)
        .calculate_ricci_curvature(&complex)
        .expect("a regular simplex exists at every scale")
        .into_vec()
}

fn signature_of<R: RealField>(vertices: usize, lengths: &[R]) -> Metric {
    let mut builder = SimplicialComplexBuilder::new(vertices - 1);
    builder
        .add_simplex(Simplex::new((0..vertices).collect()))
        .expect("the simplex has the dimension of the builder");
    let complex = builder.build::<R>().expect("a single simplex is a complex");
    let tensor = CausalTensor::new(lengths.to_vec(), vec![lengths.len()]).expect("lengths");
    ReggeGeometry::new(tensor).metric_at(&complex, vertices - 1, 0)
}

/// Edge lengths of the points in the order `(0,1), (0,2), …, (n-2,n-1)`.
fn lengths_of<const M: usize>(points: &[[f64; M]]) -> Vec<f64> {
    let mut lengths = Vec::new();
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            let d = |a: usize| points[i][a] - points[j][a];
            lengths.push((0..M).fold(0.0_f64, |r, a| r.hypot(d(a))));
        }
    }
    lengths
}

// -- Angles --------------------------------------------------------------------------------------

/// Four equilateral triangles: three angles of `π/3` at each vertex.
#[test]
fn triangle_angles_hold_from_the_smallest_to_the_largest_length() {
    for edge in [5e-324, 1e-310, 1e-200, 1e-100, 1.0, 1e100, 1e200, f64::MAX] {
        for deficit in regular_deficits(2, edge) {
            assert!((deficit - PI).abs() < 1e-14, "edge {edge:e}: {deficit}");
        }
    }
    for edge in [1e-44_f32, 1e-30, 1e30, f32::MAX] {
        for deficit in regular_deficits(2, edge) {
            assert!(
                (deficit - std::f32::consts::PI).abs() < 1e-5,
                "edge {edge:e}"
            );
        }
    }
}

/// Five regular tetrahedra: three angles of `arccos(1/3)` at each edge.
#[test]
fn tetrahedron_angles_hold_from_the_smallest_to_the_largest_length() {
    let want = 2.0 * PI - 3.0 * (1.0_f64 / 3.0).acos();
    for edge in [5e-324, 1e-310, 1e-200, 1.0, 1e200, 1e308, f64::MAX] {
        for deficit in regular_deficits(3, edge) {
            assert!((deficit - want).abs() < 1e-14, "edge {edge:e}: {deficit}");
        }
    }
    for edge in [1e-44_f32, 1e-30, 1e30, f32::MAX] {
        for deficit in regular_deficits(3, edge) {
            assert!((deficit - want as f32).abs() < 1e-5, "edge {edge:e}");
        }
    }
}

/// The curvature needs nothing from the scalar beyond the field of real numbers.
#[test]
fn geometry_methods_need_only_a_real_field() {
    fn check<R: RealField>() {
        assert_eq!(regular_deficits(2, R::one()).len(), 4);
        assert_eq!(signature_of(3, &[R::one(); 3]), Metric::Euclidean(2));
    }
    check::<BFloat16>();
    check::<f64>();
    check::<Float106>();
}

// -- Signatures ----------------------------------------------------------------------------------

#[test]
fn the_signature_holds_from_the_smallest_to_the_largest_length() {
    for unit in [1e-300, 1e-200, 1e-160, 1e160, 1e200, 1e307] {
        let of = |l: [f64; 6]| signature_of(4, &l.map(|x| x * unit));
        assert_eq!(of([1.0; 6]), Metric::Euclidean(3), "unit {unit:e}");
        let near = [0.5, 0.5, 0.5, 1.0, 1.0, 1.0];
        assert_eq!(of(near), Metric::Lorentzian(3), "unit {unit:e}");
        let line = [1.0, 2.0, 3.0, 1.0, 2.0, 1.0];
        assert_eq!(of(line).signature(), (1, 0, 2), "unit {unit:e}");
    }
}

/// A needle with two unit sides spans a plane however short its base is, and so does each
/// numbering of its vertices.
#[test]
fn a_needle_triangle_spans_a_plane() {
    fn check<R: RealField + FromPrimitive>(bases: &[f64]) {
        for &base in bases {
            let (one, base) = (R::one(), lift::<R>(base));
            for lengths in [[one, one, base], [one, base, one], [base, one, one]] {
                assert_eq!(signature_of(3, &lengths), Metric::Euclidean(2));
            }
        }
    }
    check::<BFloat16>(&[0.5, 0.1]);
    check::<f32>(&[1e-2, 1e-4, 1e-6]);
    check::<f64>(&[1e-3, 1e-7, 1e-9, 1e-12]);
    check::<Float106>(&[1e-9, 1e-20, 1e-28]);
}

/// Two or three directions of very different extent, in every numbering of the vertices.
#[test]
fn a_simplex_with_short_axes_has_full_rank() {
    for [y, z] in [[1e-5, 1e-5], [1e-9, 1e-9], [1e-3, 1e-9], [1e-9, 1e-10]] {
        // The base is a small triangle in the plane of the short axes; the long axis stands on it.
        let points = [
            [0.0, 0.0, 0.0],
            [0.0, y, 0.0],
            [0.0, 0.3 * y, z],
            [1.0, 0.4 * y, 0.3 * z],
        ];
        for turn in 0..4 {
            let mut turned = points;
            turned.rotate_left(turn);
            let got = signature_of(4, &lengths_of(&turned));
            assert_eq!(
                got,
                Metric::Euclidean(3),
                "axes 1, {y:e}, {z:e}, turn {turn}"
            );
        }
    }
}

/// A small simplex with an indefinite form, joined to a vertex far away, keeps its negative
/// direction: a point at half the unit distance from the corners of an equilateral triangle.
#[test]
fn a_short_negative_direction_is_counted() {
    let small = 1e-9;
    let mut lengths = vec![0.5 * small, 0.5 * small, 0.5 * small, 1.0];
    lengths.extend([small, small, 1.0, small, 1.0, 1.0]);
    assert_eq!(signature_of(5, &lengths).signature(), (3, 1, 0));
}

/// A short edge whose direction the rounding of the long edges hides is not counted: two pairs of
/// close points at unit distance, where the angle between the pairs is lost.
#[test]
fn a_direction_hidden_by_rounding_is_not_counted() {
    let d = 1e-9;
    let metric = signature_of(4, &[d, 1.0, 1.0, 1.0, 1.0, d]);
    let (p, q, r) = metric.signature();
    assert_eq!(p + q + r, 3);
    assert!(q == 0 && r >= 1, "{metric:?}");
}
