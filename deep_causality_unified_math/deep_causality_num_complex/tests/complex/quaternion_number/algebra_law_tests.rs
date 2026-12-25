/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The laws of the quaternions as an associative composition algebra, and the range over which the
//! norm, the inverse and the quotient hold.

use deep_causality_algebra::DivisionAlgebra;
use deep_causality_num::{One, Zero};
use deep_causality_num_complex::{Quaternion, Quaternion64};

const A: [f64; 4] = [1.0, -2.0, 3.0, 5.0];
const B: [f64; 4] = [-4.0, 1.0, 2.0, -3.0];
const C: [f64; 4] = [2.0, 7.0, -1.0, 4.0];

fn quat(c: [f64; 4]) -> Quaternion64 {
    Quaternion::new(c[0], c[1], c[2], c[3])
}

fn unit(i: usize) -> Quaternion64 {
    let mut c = [0.0; 4];
    c[i] = 1.0;
    quat(c)
}

/// `2^k`, assembled from two factors so that a subnormal result is exact.
fn pow2(k: i32) -> f64 {
    2f64.powi(k / 2) * 2f64.powi(k - k / 2)
}

const SCALES: [i32; 9] = [-1040, -1000, -600, -120, 0, 120, 600, 1000, 1020];

/// Hamilton's relations: `i² = j² = k² = -1`, `ij = k`, `jk = i`, `ki = j`, and the reversed
/// products negated.
#[test]
fn test_hamilton_product_table() {
    let one = Quaternion::<f64>::one();
    for i in 0..4 {
        assert_eq!(one * unit(i), unit(i));
        assert_eq!(unit(i) * one, unit(i));
    }
    for (i, j, k) in [(1, 2, 3), (2, 3, 1), (3, 1, 2)] {
        assert_eq!(unit(i) * unit(i), -one);
        assert_eq!(unit(i) * unit(j), unit(k));
        assert_eq!(unit(j) * unit(i), -unit(k));
    }
}

/// Over the integers every law is exact.
#[test]
fn test_product_is_associative_distributive_and_multiplicative_in_the_norm() {
    let (a, b, c) = (quat(A), quat(B), quat(C));
    assert_eq!((a * b) * c, a * (b * c));
    assert_eq!(a * (b + c), a * b + a * c);
    assert_eq!((a + b) * c, a * c + b * c);
    assert_ne!(a * b, b * a);
    assert_eq!((a * b).norm_sqr(), a.norm_sqr() * b.norm_sqr());
    assert_eq!((a * b).conjugate(), b.conjugate() * a.conjugate());
    assert_eq!(a * a.conjugate(), Quaternion::from_real(a.norm_sqr()));
}

/// `a / b` is `a b⁻¹`, so it undoes a multiplication from the right and not from the left.
#[test]
fn test_quotient_undoes_a_right_multiplication() {
    let (a, b) = (quat(A), quat(B));
    // Eight units of rounding relative to |a|.
    let tol = 8.0 * f64::EPSILON * a.norm();
    assert!((a * b / b - a).norm() <= tol);
    assert!((b * a / b - a).norm() > 1.0);
    let mut c = a * b;
    c /= b;
    assert_eq!(c, a * b / b);
}

/// `|(1, -1, 1, -1)| = 2` and `(1, -1, 1, -1)⁻¹ = (1, 1, -1, 1)/4`, at every scale.
#[test]
fn test_norm_inverse_and_quotient_over_the_whole_range() {
    for k in SCALES {
        let p = pow2(k);
        let q = Quaternion::new(p, -p, p, -p);
        assert_eq!(q.norm(), 2.0 * p, "norm at 2^{k}");
        assert_eq!(
            q.normalize(),
            Quaternion::new(0.5, -0.5, 0.5, -0.5),
            "normalize at 2^{k}"
        );
        assert_eq!(q / q, Quaternion::one(), "quotient at 2^{k}");
        if k.abs() <= 1000 {
            let r = pow2(-k - 2);
            assert_eq!(
                q.inverse(),
                Quaternion::new(r, r, -r, r),
                "inverse at 2^{k}"
            );
        }
    }
}

/// `(ab)/b = a` where the operands are far apart in size.
#[test]
fn test_quotient_with_an_extreme_divisor() {
    let a = Quaternion::new(1.0, 2.0, -1.0, 2.0);
    for k in [-1000, 1000] {
        let b = Quaternion::new(0.0, 0.0, pow2(k), 0.0);
        assert_eq!(a * b / b, a, "at 2^{k}");
    }
}

/// The norm is infinite for an infinite component and `NaN` for a `NaN` one, in every position.
#[test]
fn test_norm_of_non_finite_components() {
    for i in 0..4 {
        let mut c = A;
        c[i] = f64::NEG_INFINITY;
        assert_eq!(quat(c).norm(), f64::INFINITY);
        c[i] = f64::NAN;
        assert!(quat(c).norm().is_nan());
    }
}

/// Scalar division by `/` and by dividing each component agree, also for a subnormal divisor
/// whose reciprocal overflows.
#[test]
fn test_scalar_division_is_componentwise() {
    let q = quat(A);
    let r = q / 3.0;
    assert_eq!([r.w, r.x, r.y, r.z], A.map(|c| c / 3.0));
    let p = pow2(-1060);
    assert_eq!((q * p) / p, q);
}

#[test]
fn test_zero_and_one_are_recognized_by_every_component() {
    for i in 0..4 {
        assert!(!unit(i).is_zero(), "component {i}");
        assert_eq!(unit(i).is_one(), i == 0, "component {i}");
        assert!(!(Quaternion::<f64>::one() + unit(i) * 0.5).is_one());
    }
    assert!(!Quaternion::<f64>::zero().is_one());
}

/// The iterator product multiplies from the left, and no factor is a unit.
#[test]
fn test_iterator_product_multiplies_from_the_left() {
    let product: Quaternion64 = [quat(A), quat(B), quat(C)].into_iter().product();
    assert_eq!(product, quat(A) * quat(B) * quat(C));
    assert_ne!(product, quat(C) * quat(B) * quat(A));
}

/// `1/∞ = 0`, with the signs of the conjugate, for an infinite component in every position.
#[test]
fn test_inverse_of_an_infinite_quaternion_is_zero() {
    for i in 0..4 {
        for infinite in [f64::INFINITY, f64::NEG_INFINITY] {
            let mut c = [2.0, -3.0, 5.0, -7.0];
            c[i] = infinite;
            let q = quat(c).inverse();
            for (j, (got, c)) in [q.w, q.x, q.y, q.z].into_iter().zip(c).enumerate() {
                assert_eq!(got, 0.0, "component {j}, infinite {i}");
                let is_negative = c.is_sign_negative() != (j > 0);
                assert_eq!(got.is_sign_negative(), is_negative, "component {j}");
            }
        }
    }
}

/// `a(1 + i + j - k) / ((1 + i + j + k)/2) = a(1 - i + j - k)`, at an `a` whose partial sums overflow.
#[test]
fn test_quotient_with_overflowing_terms() {
    let a = 1.75 * 2f64.powi(1023);
    let q = quat([a, a, a, -a]) / quat([0.5; 4]);
    assert_eq!(q, quat([a, -a, a, -a]));
    // |1 + (i + j + k)/2|² = 7/4, with a divisor of size one: the operands scale by a finite factor.
    let a = 2f64.powi(1023);
    let b = quat([1.0, 0.5, 0.5, 0.5]);
    let unit = quat([1.75, 1.75, 1.75, -1.75]) / b;
    let q = quat([1.75 * a, 1.75 * a, 1.75 * a, -1.75 * a]) / b;
    for (got, want) in [(q.w, 1.5), (q.x, unit.x), (q.y, unit.y), (q.z, unit.z)] {
        assert!(
            (got / a - want).abs() <= 8.0 * f64::EPSILON,
            "{got:e}, {want}"
        );
    }
}

/// A real divisor divides every component on its own, also where the quotient of one component
/// overflows and the others are smaller by more than the range of the type.
#[test]
fn test_quotient_keeps_the_components_beside_one_that_overflows() {
    let c = 1.0 + pow2(-40);
    for (large, small, divisor) in [(1000, -150, -200), (1020, -60, -10), (1000, -1000, -900)] {
        for i in 0..4 {
            let mut dividend = [c * pow2(small); 4];
            dividend[i] = -pow2(large);
            let mut want = [c * pow2(small - divisor); 4];
            want[i] = f64::NEG_INFINITY;
            let q = quat(dividend) / Quaternion::from_real(pow2(divisor));
            assert_eq!(q, quat(want), "2^{large}, 2^{small} by 2^{divisor}");
        }
    }
    // (2^1000 + x) / (2^-100 (1 + i)) = (2^1000 + x)(1 - i) 2^99: only `y` and `z` stay in range.
    let q = quat([pow2(1000), 0.0, c * pow2(-300), 0.0]) / quat([pow2(-100), pow2(-100), 0.0, 0.0]);
    let small = c * pow2(-201);
    assert_eq!(q, quat([f64::INFINITY, f64::NEG_INFINITY, small, small]));
}
