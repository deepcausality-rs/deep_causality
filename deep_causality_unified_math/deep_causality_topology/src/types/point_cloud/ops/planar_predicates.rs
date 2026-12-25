/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Signs of the planar orientation and in-circle determinants.
//!
//! Each predicate evaluates its determinant in `T` first and returns that sign when it exceeds the
//! rounding bound. Otherwise it evaluates the determinant again as an expansion, a sum of
//! components of `T` that carries no rounding error, and returns the sign of that. The bounds and
//! the expansion arithmetic follow Shewchuk, "Adaptive Precision Floating-Point Arithmetic and
//! Fast Robust Geometric Predicates", Discrete Comput. Geom. 18, 305-363 (1997).
//!
//! The signs are exact for the types that round to nearest, `BFloat16`, `f32` and `f64`, while no
//! intermediate product underflows or overflows. The in-circle determinant has products of four
//! coordinate differences, so callers pass coordinates of magnitude about one. `Float106`
//! arithmetic is not exactly rounded, so its expansions are accurate to its own precision relative
//! to the terms.

use deep_causality_num::Float;
use std::cmp::Ordering;

/// `a + b` and its rounding error.
fn two_sum<T: Float>(a: T, b: T) -> (T, T) {
    let sum = a + b;
    let b_part = sum - a;
    let a_part = sum - b_part;
    (sum, (a - a_part) + (b - b_part))
}

/// The expansion of `e + b`. Components are ordered by magnitude and zeros are left out, so the
/// last component carries the sign.
fn grow<T: Float>(e: &[T], b: T) -> Vec<T> {
    let mut out = Vec::with_capacity(e.len() + 1);
    let mut carry = b;
    for &component in e {
        let (sum, error) = two_sum(carry, component);
        if error != T::zero() {
            out.push(error);
        }
        carry = sum;
    }
    if carry != T::zero() {
        out.push(carry);
    }
    out
}

fn sum<T: Float>(e: &[T], f: &[T]) -> Vec<T> {
    f.iter().fold(e.to_vec(), |acc, &b| grow(&acc, b))
}

fn difference<T: Float>(e: &[T], f: &[T]) -> Vec<T> {
    f.iter().fold(e.to_vec(), |acc, &b| grow(&acc, -b))
}

fn product<T: Float>(e: &[T], f: &[T]) -> Vec<T> {
    let mut out = Vec::new();
    for &a in e {
        for &b in f {
            let rounded = a * b;
            out = grow(&out, a.mul_add(b, -rounded));
            out = grow(&out, rounded);
        }
    }
    out
}

fn sign<T: Float>(e: &[T]) -> Ordering {
    e.last()
        .and_then(|top| top.partial_cmp(&T::zero()))
        .unwrap_or(Ordering::Equal)
}

/// `a[0] · b[1] − a[1] · b[0]` for vectors of expansions.
fn exact_cross<T: Float>(a: &[Vec<T>; 2], b: &[Vec<T>; 2]) -> Vec<T> {
    difference(&product(&a[0], &b[1]), &product(&a[1], &b[0]))
}

fn exact_offset<T: Float>(a: [T; 2], origin: [T; 2]) -> [Vec<T>; 2] {
    [0, 1].map(|k| grow(&grow(&[], a[k]), -origin[k]))
}

/// The side of the directed line `a → b` on which `p` lies: `Greater` for left, `Less` for right
/// and `Equal` for a point on the line.
pub(super) fn side_of_line<T: Float>(a: [T; 2], b: [T; 2], p: [T; 2]) -> Ordering {
    let left = (a[0] - p[0]) * (b[1] - p[1]);
    let right = (a[1] - p[1]) * (b[0] - p[0]);
    let det = left - right;
    let size = left.abs() + right.abs();
    // The rounding error is below 1.5 epsilon times `size`.
    if det.abs() > T::epsilon() * (size + size) {
        return sign(&[det]);
    }
    sign(&exact_cross(&exact_offset(a, p), &exact_offset(b, p)))
}

/// Whether `d` lies strictly inside the circumcircle of the counter-clockwise triangle
/// `(a, b, c)`. A cocircular point does not.
pub(super) fn in_circumcircle<T: Float>(a: [T; 2], b: [T; 2], c: [T; 2], d: [T; 2]) -> bool {
    let ax = a[0] - d[0];
    let ay = a[1] - d[1];
    let bx = b[0] - d[0];
    let by = b[1] - d[1];
    let cx = c[0] - d[0];
    let cy = c[1] - d[1];
    let a_sq = ax * ax + ay * ay;
    let b_sq = bx * bx + by * by;
    let c_sq = cx * cx + cy * cy;
    let det = a_sq * (bx * cy - by * cx) + b_sq * (cx * ay - cy * ax) + c_sq * (ax * by - ay * bx);
    let size = a_sq + b_sq + c_sq;
    // The rounding error is below 6 epsilon times the sum of the magnitudes of the products, and
    // that sum is at most a third of `size` squared.
    if det.abs() > T::epsilon() * (size + size) * size {
        return det > T::zero();
    }

    let [a, b, c] = [a, b, c].map(|v| exact_offset(v, d));
    let term = |u: &[Vec<T>; 2], v: &[Vec<T>; 2], w: &[Vec<T>; 2]| {
        let square = sum(&product(&u[0], &u[0]), &product(&u[1], &u[1]));
        product(&square, &exact_cross(v, w))
    };
    let exact = sum(
        &sum(&term(&a, &b, &c), &term(&b, &c, &a)),
        &term(&c, &a, &b),
    );
    sign(&exact) == Ordering::Greater
}
