/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Quotients by a divisor whose components span more than the range of the scalar.
//!
//! `a / b = a·b̄ / |b|²` is linear in `b̄`. With one component `2^m` and every other one below
//! `ε·2^m`, `|b|²` is `2^(2m)` to all digits, so a component of the quotient that only the small
//! ones reach follows by hand from the exponents.

use core::fmt::Debug;
use core::ops::Div;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_num_complex::{Complex, Octonion, Quaternion};

/// `m · 2^k`, exact in every scalar whose range holds it.
fn scaled<T: FromPrimitive>(m: f64, k: i32) -> T {
    let p = 2f64.powi(k / 2) * 2f64.powi(k - k / 2);
    T::from_f64(m * p).expect("every scalar here represents the value")
}

fn assert_near<T: RealField + FromPrimitive + Debug>(got: T, want: T, what: &str) {
    let ulps = scaled::<T>(1.0, 4);
    assert!(
        (got - want).abs() <= ulps * T::epsilon() * want.abs(),
        "{what}: got {got:?}, want {want:?}"
    );
}

/// `a·2^i / (b·2^m + c·2^s·e)` for every imaginary unit `e` has the component `−a·c·2^(i+s−2m)` on
/// `e` and `a·2^(i−m)` on the real axis.
fn check<T, A, const N: usize>(make: impl Fn([T; N]) -> A, parts: impl Fn(A) -> [T; N], top: i32)
where
    T: RealField + FromPrimitive + Debug,
    A: Div<Output = A> + Copy,
{
    // |b|² from above the range of the scalar down to near one.
    for (i, m, s) in [
        (top, top / 2 - 4, -top),
        (top, top / 2 + 4, -top / 2 - 8),
        (top - 4, top / 24, -top),
        (top - 4, 0, -top),
        (top - 8, -4, -top - 4),
    ] {
        for unit in 1..N {
            let mut dividend = [T::zero(); N];
            dividend[0] = scaled(3.0, i);
            let mut divisor = [T::zero(); N];
            divisor[0] = scaled(1.0, m);
            divisor[unit] = scaled(5.0, s);
            let quotient = parts(make(dividend) / make(divisor));
            let what = format!("N = {N}, unit {unit}, ({i}, {m}, {s})");
            assert_near(quotient[0], scaled(3.0, i - m), &what);
            assert_near(quotient[unit], scaled(-15.0, i + s - 2 * m), &what);
            for (other, &q) in quotient.iter().enumerate() {
                assert!(other == 0 || other == unit || q == T::zero(), "{what}");
            }

            // With the roles exchanged, b̄ = c·2^s − 2^m·e: the large component is imaginary.
            divisor.swap(0, unit);
            let quotient = parts(make(dividend) / make(divisor));
            assert_near(quotient[unit], scaled(-3.0, i - m), &what);
            assert_near(quotient[0], scaled(15.0, i + s - 2 * m), &what);
        }
    }
}

fn check_all<T: RealField + FromPrimitive + Debug>(top: i32) {
    check(|[a, b]: [T; 2]| Complex::new(a, b), |z| [z.re, z.im], top);
    check(
        |[w, x, y, z]: [T; 4]| Quaternion::new(w, x, y, z),
        |q| [q.w, q.x, q.y, q.z],
        top,
    );
    check(
        |[a, b, c, d, e, f, g, h]: [T; 8]| Octonion::new(a, b, c, d, e, f, g, h),
        |o| [o.s, o.e1, o.e2, o.e3, o.e4, o.e5, o.e6, o.e7],
        top,
    );
}

#[test]
fn a_small_component_of_the_divisor_reaches_the_quotient() {
    check_all::<f32>(124);
    check_all::<f64>(1020);
    check_all::<BFloat16>(124);
    check_all::<Float106>(900);
}

/// Two small components of the divisor, on units that anticommute, against a dividend with two
/// components: `(1 + i)(−s·j − t·k) = −(s − t)·j − (s + t)·k`.
#[test]
fn small_components_keep_the_order_of_the_product() {
    let big = scaled::<f64>(1.0, 1000);
    let one = scaled::<f64>(1.0, 600);
    let (s, t) = (scaled::<f64>(3.0, -700), scaled::<f64>(1.0, -700));
    let q = Quaternion::new(big, big, 0.0, 0.0) / Quaternion::new(one, 0.0, s, t);
    assert_eq!((q.w, q.x), (scaled(1.0, 400), scaled(1.0, 400)));
    // −(1 + i)(3j + k) = −3j − k − 3k + j = −2j − 4k, at 2^(1000 − 700 − 1200).
    assert_eq!((q.y, q.z), (scaled(-2.0, -900), scaled(-4.0, -900)));
    let mut assigned = Quaternion::new(big, big, 0.0, 0.0);
    assigned /= Quaternion::new(one, 0.0, s, t);
    assert_eq!(assigned, q);
}

/// `(1 + i + 2^s·j)⁻¹·2^i`, where two components of the divisor give `|b|² = 2^(2m + 1)`.
#[test]
fn a_small_component_is_divided_by_the_whole_squared_norm() {
    // |b|² in the range of the scalar, and below it.
    for (i, m, s) in [(1000, 0, -900), (-500, -800, -1070)] {
        let divisor = Quaternion::new(scaled(1.0, m), scaled(1.0, m), scaled(1.0, s), 0.0);
        let q = Quaternion::new(scaled(1.0, i), 0.0, 0.0, 0.0) / divisor;
        assert_near::<f64>(q.w, scaled(1.0, i - m - 1), "w");
        assert_near::<f64>(q.x, scaled(-1.0, i - m - 1), "x");
        assert_near::<f64>(q.y, scaled(-1.0, i + s - 2 * m - 1), "y");
        assert_eq!(q.z, 0.0);
    }
}

/// Infinite operands keep the quotient by the direct formula beside a small component. For an infinite
/// divisor that formula has no value.
#[test]
fn a_small_component_beside_an_infinite_operand() {
    let inf = f64::INFINITY;
    let q = Complex::new(1.0, 1.0) / Complex::new(inf, 1.0);
    assert!(q.re.is_nan() && q.im.is_nan(), "{q:?}");
    let q = Complex::new(inf, 0.0) / Complex::new(scaled(1.0, 600), scaled(1.0, -700));
    assert!(!q.re.is_finite(), "{q:?}");
}

/// A small component of the divisor keeps its sign and its infinite product with the dividend.
#[test]
fn an_infinite_dividend_reaches_every_component() {
    let inf = f64::INFINITY;
    let q = Complex::new(0.0, inf) / Complex::new(1.0, scaled(1.0, -800));
    assert_eq!((q.re, q.im), (inf, inf));
    let q = Quaternion::new(0.0, inf, 0.0, 0.0) / Quaternion::new(1.0, 0.0, scaled(1.0, -800), 0.0);
    assert_eq!((q.x, q.z), (inf, -inf));
}
