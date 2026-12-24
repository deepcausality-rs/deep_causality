/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The `Real` and `DivisionAlgebra` surface on `f32`.
//!
//! Every method is a delegation, so the failure to catch is a delegation to the wrong operation.
//! The arguments are chosen to separate the candidates, and the expected values of the
//! transcendental functions are decimal expansions from a 60-digit series evaluation.

use deep_causality_algebra::{DivisionAlgebra, Real};

/// Relative agreement to `4ε`, which is four to eight ulps depending on the place of `want` in its
/// binade. The `libm` and `std` routines behind `Float` each carry about one ulp of error.
fn assert_close(got: f32, want: f64) {
    let err = (f64::from(got) - want).abs();
    assert!(
        err <= 4.0 * f64::from(f32::EPSILON) * want.abs(),
        "got {got}, want {want}"
    );
}

#[test]
fn test_nan() {
    assert!(<f32 as Real>::nan().is_nan());
}

#[test]
fn test_clamp() {
    assert_eq!(Real::clamp(5.5_f32, 1.0, 10.0), 5.5);
    assert_eq!(Real::clamp(0.5_f32, 1.0, 10.0), 1.0);
    assert_eq!(Real::clamp(10.5_f32, 1.0, 10.0), 10.0);
}

#[test]
fn test_sqrt() {
    assert_eq!(Real::sqrt(9.0_f32), 3.0);
    assert_eq!(Real::sqrt(2.0_f32), core::f32::consts::SQRT_2);
    assert!(Real::sqrt(-1.0_f32).is_nan());
}

#[test]
fn test_abs() {
    assert_eq!(Real::abs(-3.25_f32), 3.25);
    assert_eq!(Real::abs(3.25_f32), 3.25);
}

#[test]
fn test_floor() {
    // A negative argument separates the floor from truncation toward zero.
    assert_eq!(Real::floor(3.75_f32), 3.0);
    assert_eq!(Real::floor(-3.25_f32), -4.0);
}

#[test]
fn test_ceil() {
    assert_eq!(Real::ceil(3.25_f32), 4.0);
    assert_eq!(Real::ceil(-3.75_f32), -3.0);
}

#[test]
fn test_round() {
    // To the nearest integer, unlike floor and ceil; half-way cases go away from zero.
    assert_eq!(Real::round(3.25_f32), 3.0);
    assert_eq!(Real::round(3.75_f32), 4.0);
    assert_eq!(Real::round(2.5_f32), 3.0);
    assert_eq!(Real::round(-2.5_f32), -3.0);
}

#[test]
fn test_exp() {
    assert_eq!(Real::exp(0.0_f32), 1.0);
    assert_close(Real::exp(2.0_f32), 7.389_056_098_930_65);
}

#[test]
fn test_ln() {
    assert_eq!(Real::ln(1.0_f32), 0.0);
    assert_close(Real::ln(3.0_f32), 1.098_612_288_668_109_7);
}

#[test]
fn test_log() {
    // log_3(10). The reciprocal, log_10(3) = 0.477, is what exchanged operands would give.
    assert_close(Real::log(10.0_f32, 3.0), 2.095_903_274_289_384_6);
}

#[test]
fn test_log2() {
    assert_close(Real::log2(8.0_f32), 3.0);
    assert_close(Real::log2(10.0_f32), core::f64::consts::LOG2_10);
    assert_eq!(Real::log2(1.0_f32), 0.0);
}

#[test]
fn test_log10() {
    assert_close(Real::log10(1000.0_f32), 3.0);
    assert_close(Real::log10(3.0_f32), 0.477_121_254_719_662_44);
    assert_eq!(Real::log10(1.0_f32), 0.0);
}

#[test]
fn test_powf() {
    // 3^2 and 2^3 differ, so the order of base and exponent is visible.
    assert_close(Real::powf(3.0_f32, 2.0), 9.0);
    assert_close(Real::powf(2.0_f32, 3.0), 8.0);
    assert_close(Real::powf(3.0_f32, 1.25), 3.948_222_038_857_477_6);
}

#[test]
fn test_trig() {
    assert_close(Real::sin(1.0_f32), 0.841_470_984_807_896_5);
    assert_close(Real::cos(1.0_f32), 0.540_302_305_868_139_8);
    assert_close(Real::tan(1.0_f32), 1.557_407_724_654_902_3);
    assert_close(Real::asin(0.25_f32), 0.252_680_255_142_078_65);
    assert_close(Real::acos(0.25_f32), 1.318_116_071_652_818);
    assert_close(Real::atan(2.0_f32), 1.107_148_717_794_090_4);
}

#[test]
fn test_hyperbolic() {
    assert_close(Real::sinh(1.0_f32), 1.175_201_193_643_801_4);
    assert_close(Real::cosh(1.0_f32), 1.543_080_634_815_243_7);
    assert_close(Real::tanh(1.0_f32), 0.761_594_155_955_764_9);
}

#[test]
fn test_atan2() {
    // atan2(y, x): exchanged operands would give pi/2 minus the first value, and a quotient-only
    // form would lose the quadrant of the second.
    assert_close(Real::atan2(1.0_f32, 2.0), 0.463_647_609_000_806_1);
    assert_close(Real::atan2(1.0_f32, -2.0), 2.677_945_044_588_987);
}

#[test]
fn test_division_algebra_f32() {
    for x in [3.0_f32, -3.0, 0.0] {
        assert_eq!(x.conjugate(), x);
    }

    assert_eq!((-3.0_f32).norm_sqr(), 9.0);
    assert_eq!(0.0_f32.norm_sqr(), 0.0);

    assert_eq!((-4.0_f32).inverse(), -0.25);
    // Division by zero follows IEEE 754 and keeps the sign.
    assert_eq!(0.0_f32.inverse(), f32::INFINITY);
    assert_eq!((-0.0_f32).inverse(), f32::NEG_INFINITY);
}

#[test]
fn test_is_nan_inf_finite_traits() {
    // (value, is_nan, is_infinite, is_finite)
    for (x, nan, infinite, finite) in [
        (f32::NAN, true, false, false),
        (f32::INFINITY, false, true, false),
        (f32::NEG_INFINITY, false, true, false),
        (1.0, false, false, true),
        (f32::MAX, false, false, true),
    ] {
        assert_eq!(<f32 as Real>::is_nan(x), nan, "is_nan({x})");
        assert_eq!(<f32 as Real>::is_infinite(x), infinite, "is_infinite({x})");
        assert_eq!(<f32 as Real>::is_finite(x), finite, "is_finite({x})");
    }
}

#[test]
fn test_constants() {
    let f: f32 = Real::pi();
    assert_eq!(f, core::f32::consts::PI);

    let f: f32 = Real::e();
    assert_eq!(f, core::f32::consts::E);

    let f: f32 = Real::epsilon();
    assert_eq!(f, f32::EPSILON);
}
