/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The laws of the octonions as an alternative, non-associative composition algebra, the
//! multiplication table of the crate documentation, and the range over which the norm, the inverse
//! and the quotient hold.
//!
//! The operands are small integers, so every product is exact and the laws are checked by equality.

use deep_causality_algebra::{DivisionAlgebra, Rotation};
use deep_causality_num::{One, Zero};
use deep_causality_num_complex::{Octonion, Octonion64};

type Components = [f64; 8];

const X: Components = [1.0, -2.0, 3.0, 5.0, -1.0, 4.0, 2.0, -3.0];
const Y: Components = [-4.0, 1.0, 2.0, -3.0, 6.0, -2.0, 1.0, 5.0];
const Z: Components = [2.0, 7.0, -1.0, 4.0, 3.0, 1.0, -5.0, 2.0];

/// `TABLE[i - 1][j - 1]` is the signed index of `e_i e_j`; `-8` stands for `-1`.
const TABLE: [[i32; 7]; 7] = [
    [-8, 3, -2, 5, -4, -7, 6],
    [-3, -8, 1, 6, 7, -4, -5],
    [2, -1, -8, 7, -6, 5, -4],
    [-5, -6, -7, -8, 1, 2, 3],
    [4, -7, 6, -1, -8, -3, 2],
    [7, 4, -5, -2, 3, -8, -1],
    [-6, 5, 4, -3, -2, 1, -8],
];

fn oct(c: Components) -> Octonion64 {
    Octonion::new(c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7])
}

fn components(o: Octonion64) -> Components {
    [o.s, o.e1, o.e2, o.e3, o.e4, o.e5, o.e6, o.e7]
}

fn unit(i: usize) -> Octonion64 {
    let mut c = [0.0; 8];
    c[i] = 1.0;
    oct(c)
}

/// `e_i e_j` as the table states it.
fn table_product(i: usize, j: usize) -> Octonion64 {
    let entry = TABLE[i - 1][j - 1];
    let sign = f64::from(entry.signum());
    unit(entry.unsigned_abs() as usize % 8) * sign
}

/// `2^k`, assembled from two factors so that a subnormal result is exact.
fn pow2(k: i32) -> f64 {
    2f64.powi(k / 2) * 2f64.powi(k - k / 2)
}

const SCALES: [i32; 9] = [-1040, -1000, -600, -120, 0, 120, 600, 1000, 1020];

#[test]
fn test_basis_products_match_the_documented_table() {
    for i in 1..8 {
        assert_eq!(unit(0) * unit(i), unit(i));
        assert_eq!(unit(i) * unit(0), unit(i));
        for j in 1..8 {
            assert_eq!(unit(i) * unit(j), table_product(i, j), "e{i} e{j}");
        }
    }
}

/// `|xy|² = |x|²|y|²`, exact over the integers.
#[test]
fn test_norm_is_multiplicative() {
    let (x, y) = (oct(X), oct(Y));
    assert_eq!((x * y).norm_sqr(), x.norm_sqr() * y.norm_sqr());
    // 1 + 4 + 9 + 25 + 1 + 16 + 4 + 9
    assert_eq!(x.norm_sqr(), 69.0);
}

/// `x(xy) = (xx)y`, `(yx)x = y(xx)` and `(xy)x = x(yx)`.
#[test]
fn test_product_is_alternative_and_flexible() {
    let (x, y) = (oct(X), oct(Y));
    assert_eq!(x * (x * y), (x * x) * y);
    assert_eq!((y * x) * x, y * (x * x));
    assert_eq!((x * y) * x, x * (y * x));
}

/// The three Moufang identities, which hold for every triple without associativity.
#[test]
fn test_moufang_identities() {
    let (x, y, z) = (oct(X), oct(Y), oct(Z));
    assert_eq!(z * (x * (z * y)), ((z * x) * z) * y);
    assert_eq!(x * (z * (y * z)), ((x * z) * y) * z);
    assert_eq!((z * x) * (y * z), (z * (x * y)) * z);
}

/// `(e1 e2) e4 = e7` and `e1 (e2 e4) = -e7`.
#[test]
fn test_product_is_not_associative() {
    let (e1, e2, e4, e7) = (unit(1), unit(2), unit(4), unit(7));
    assert_eq!((e1 * e2) * e4, e7);
    assert_eq!(e1 * (e2 * e4), -e7);
}

#[test]
fn test_conjugate_reverses_products_and_product_distributes() {
    let (x, y, z) = (oct(X), oct(Y), oct(Z));
    assert_eq!((x * y).conjugate(), y.conjugate() * x.conjugate());
    assert_eq!(x * x.conjugate(), Octonion::from_real(69.0));
    assert_eq!(x * (y + z), x * y + x * z);
    assert_eq!((x + y) * z, x * z + y * z);
}

/// `x⁻¹(xy) = y` and `(yx)x⁻¹ = y`: the inverse cancels from either side despite the missing
/// associativity.
#[test]
fn test_inverse_cancels_from_both_sides() {
    let (x, y) = (oct(X), oct(Y));
    let tol = 16.0 * f64::EPSILON * y.norm();
    assert!((x.inverse() * (x * y) - y).norm() <= tol);
    assert!(((y * x) / x - y).norm() <= tol);
    let mut q = y * x;
    q /= x;
    assert_eq!(q, y * x / x);
}

/// `x = 2^k (1, 1, -1, 1, 1, 1, -1, 3)` has the norm `4 · 2^k`.
#[test]
fn test_norm_inverse_and_quotient_over_the_whole_range() {
    let c = [1.0, 1.0, -1.0, 1.0, 1.0, 1.0, -1.0, 3.0];
    for k in SCALES {
        let p = pow2(k);
        let o = oct(c.map(|v| v * p));
        assert_eq!(o.norm(), 4.0 * p, "norm at 2^{k}");
        // One unit of rounding per component from the scaling by 3 · 2^k.
        let near = |a: Octonion64, b: Octonion64, scale: f64| {
            let (a, b) = (components(a), components(b));
            (0..8).all(|i| (a[i] - b[i]).abs() <= 8.0 * f64::EPSILON * scale)
        };
        assert!(
            near(o.normalize(), oct(c.map(|v| v / 4.0)), 1.0),
            "normalize at 2^{k}"
        );
        assert!(near(o / o, Octonion::one(), 1.0), "quotient at 2^{k}");
        if k.abs() <= 1000 {
            let r = pow2(-k - 4);
            let expected = oct(c.map(|v| v * r)).conjugate();
            assert!(near(o.inverse(), expected, r), "inverse at 2^{k}");
        }
    }
}

/// The norm is infinite for an infinite component and `NaN` for a `NaN` one, in every position.
#[test]
fn test_norm_of_non_finite_components() {
    for i in 0..8 {
        let mut c = X;
        c[i] = f64::NEG_INFINITY;
        assert_eq!(oct(c).norm(), f64::INFINITY);
        c[i] = f64::NAN;
        assert!(oct(c).norm().is_nan());
    }
}

/// `o / s` and `o /= s` both divide each component, also for a subnormal divisor whose reciprocal
/// overflows.
#[test]
fn test_scalar_division_is_componentwise() {
    let o = oct(X);
    for divisor in [3.0, -7.0] {
        let expected = X.map(|c| c / divisor);
        assert_eq!(components(o / divisor), expected);
        let mut assigned = o;
        assigned /= divisor;
        assert_eq!(components(assigned), expected);
    }
    let p = pow2(-1060);
    assert_eq!((o * p) / p, o);
}

#[test]
fn test_zero_and_one_are_recognized_by_every_component() {
    for i in 0..8 {
        assert!(!unit(i).is_zero(), "component {i}");
        assert_eq!(unit(i).is_one(), i == 0, "component {i}");
        assert!(!(Octonion::<f64>::one() + unit(i) * 0.5).is_one());
    }
    assert!(!Octonion::<f64>::zero().is_one());
}

#[test]
fn test_dot_product_polarizes_the_norm() {
    let (x, y) = (oct(X), oct(Y));
    let polarized = ((x + y).norm_sqr() - (x - y).norm_sqr()) / 4.0;
    assert_eq!(x.dot(&y), polarized);
    for (i, component) in X.into_iter().enumerate() {
        assert_eq!(x.dot(&unit(i)), component);
    }
}

/// Conjugation by the rotor of `e_a` fixes `1` and `e_a`, and turns every other unit `v` by the
/// full angle in the plane of `v` and `e_a v`.
#[test]
fn test_rotations_turn_all_three_planes_by_the_full_angle() {
    let angle = 0.7f64;
    let (sin, cos) = angle.sin_cos();
    let rotations: [fn(&Octonion64, f64) -> Octonion64; 3] =
        [Octonion::rotate_x, Octonion::rotate_y, Octonion::rotate_z];
    for (a, rotate) in (1..).zip(rotations) {
        for i in 0..8 {
            let expected = if i == 0 || i == a {
                unit(i)
            } else {
                unit(i) * cos + table_product(a, i) * sin
            };
            let actual = rotate(&unit(i), angle);
            assert!(
                (actual - expected).norm() <= 8.0 * f64::EPSILON,
                "e{i} about e{a}: {actual} and not {expected}"
            );
        }
    }
}

/// The iterator product associates to the left, which matters without associativity.
#[test]
fn test_iterator_product_associates_to_the_left() {
    let (x, y, z) = (oct(X), oct(Y), oct(Z));
    let product: Octonion64 = [x, y, z].into_iter().product();
    assert_eq!(product, (x * y) * z);
    assert_ne!(product, x * (y * z));
}

#[test]
fn test_scalar_product_by_operator_and_by_assignment() {
    let expected = oct([-3.0, 6.0, -9.0, -15.0, 3.0, -12.0, -6.0, 9.0]);
    assert_eq!(oct(X) * -3.0, expected);
    let mut o = oct(X);
    o *= -3.0;
    assert_eq!(o, expected);
}

/// `1/∞ = 0`, with the signs of the conjugate, for an infinite component in every position.
#[test]
fn test_inverse_of_an_infinite_octonion_is_zero() {
    for i in 0..8 {
        for infinite in [f64::INFINITY, f64::NEG_INFINITY] {
            let mut c = X;
            c[i] = infinite;
            let inverse = components(oct(c).inverse());
            for (j, (got, c)) in inverse.into_iter().zip(c).enumerate() {
                assert_eq!(got, 0.0, "component {j}, infinite {i}");
                let is_negative = c.is_sign_negative() != (j > 0);
                assert_eq!(got.is_sign_negative(), is_negative, "component {j}");
            }
        }
    }
}

/// `a(1 + e₁ + e₂ - e₃) / ((1 + e₁ + e₂ + e₃)/2) = a(1 - e₁ + e₂ - e₃)`, at an `a` whose partial sums
/// overflow.
#[test]
fn test_quotient_with_overflowing_terms() {
    let a = 1.75 * pow2(1023);
    let q = oct([a, a, a, -a, 0.0, 0.0, 0.0, 0.0]) / oct([0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(q, oct([a, -a, a, -a, 0.0, 0.0, 0.0, 0.0]));
}

/// A real divisor divides every component on its own, also where the quotient of one component
/// overflows and the others are smaller by more than the range of the type.
#[test]
fn test_quotient_keeps_the_components_beside_one_that_overflows() {
    let c = 1.0 + pow2(-40);
    for (large, small, divisor) in [(1000, -150, -200), (1020, -60, -10), (1000, -1000, -900)] {
        for i in 0..8 {
            let mut dividend = [c * pow2(small); 8];
            dividend[i] = -pow2(large);
            let mut want = [c * pow2(small - divisor); 8];
            want[i] = f64::NEG_INFINITY;
            let q = oct(dividend) / Octonion::from_real(pow2(divisor));
            assert_eq!(q, oct(want), "2^{large}, 2^{small} by 2^{divisor}");
        }
    }
}
