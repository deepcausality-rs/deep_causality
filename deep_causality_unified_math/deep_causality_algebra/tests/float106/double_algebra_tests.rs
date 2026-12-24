/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The `Real` and `DivisionAlgebra` surface on `Float106`, checked beyond `f64` precision.
//!
//! A delegation that detours through `f64` keeps the high half and loses the low one, so every
//! expectation here carries both halves. The transcendental references are the double-double
//! rounding of a 60-digit series evaluation.

use deep_causality_algebra::{DivisionAlgebra, Real};
use deep_causality_num::{Float, Float106};

/// 2^-60: below the last bit of `1.0_f64`, and exact in the low half of a `Float106`.
const TINY: f64 = 1.0 / ((1_u64 << 60) as f64);

const fn dd(hi: f64, lo: f64) -> Float106 {
    Float106::from_raw(hi, lo)
}

/// Relative agreement to 1e-30, which is 20 units of the 2^-106 significand and fourteen orders
/// of magnitude below what an `f64` result can reach.
fn assert_close(name: &str, got: Float106, want: Float106) {
    let err = Float::abs(got - want);
    assert!(
        err <= Float::abs(want) * Float106::from(1e-30),
        "{name}: got ({}, {}), want ({}, {})",
        got.hi(),
        got.lo(),
        want.hi(),
        want.lo()
    );
}

// =============================================================================
// Special values and classification
// =============================================================================

#[test]
fn test_realfield_nan() {
    assert!(<Float106 as Real>::nan().is_nan());
}

#[test]
fn test_realfield_classification() {
    // (value, is_nan, is_infinite, is_finite)
    for (x, nan, infinite, finite) in [
        (<Float106 as Float>::nan(), true, false, false),
        (<Float106 as Float>::infinity(), false, true, false),
        (<Float106 as Float>::neg_infinity(), false, true, false),
        (dd(1.0, TINY), false, false, true),
    ] {
        assert_eq!(<Float106 as Real>::is_nan(x), nan, "is_nan({x})");
        assert_eq!(
            <Float106 as Real>::is_infinite(x),
            infinite,
            "is_infinite({x})"
        );
        assert_eq!(<Float106 as Real>::is_finite(x), finite, "is_finite({x})");
    }
}

// =============================================================================
// Clamp (all branches)
// =============================================================================

#[test]
fn test_clamp() {
    // The bounds differ from the outer arguments only in the low half.
    let (min, max) = (dd(1.0, TINY), dd(10.0, -TINY));
    let inside = dd(5.0, TINY);
    assert_eq!(Real::clamp(inside, min, max), inside);
    assert_eq!(Real::clamp(Float106::from(1.0), min, max), min);
    assert_eq!(Real::clamp(Float106::from(10.0), min, max), max);
    assert_eq!(Real::clamp(min, min, max), min);
    assert_eq!(Real::clamp(max, min, max), max);
}

// =============================================================================
// Rounding and magnitude, decided by the low half
// =============================================================================

#[test]
fn test_realfield_abs() {
    assert_eq!(Real::abs(dd(-42.0, -TINY)), dd(42.0, TINY));
    assert_eq!(Real::abs(dd(42.0, -TINY)), dd(42.0, -TINY));
}

#[test]
fn test_realfield_floor() {
    assert_eq!(Real::floor(Float106::from(-3.25)), Float106::from(-4.0));
    // Just below 3, although the high half is 3 exactly.
    assert_eq!(Real::floor(dd(3.0, -TINY)), Float106::from(2.0));
    assert_eq!(Real::floor(dd(3.0, TINY)), Float106::from(3.0));
}

#[test]
fn test_realfield_ceil() {
    assert_eq!(Real::ceil(Float106::from(-3.75)), Float106::from(-3.0));
    assert_eq!(Real::ceil(dd(3.0, TINY)), Float106::from(4.0));
    assert_eq!(Real::ceil(dd(3.0, -TINY)), Float106::from(3.0));
}

#[test]
fn test_realfield_round() {
    assert_eq!(Real::round(Float106::from(3.25)), Float106::from(3.0));
    // Half-way cases go away from zero; a hair below the half goes down.
    assert_eq!(Real::round(Float106::from(2.5)), Float106::from(3.0));
    assert_eq!(Real::round(Float106::from(-2.5)), Float106::from(-3.0));
    assert_eq!(Real::round(dd(2.5, -TINY)), Float106::from(2.0));
}

// =============================================================================
// Elementary functions
// =============================================================================

#[test]
fn test_realfield_exp_log_and_powers() {
    let f = |x: f64| Float106::from(x);
    let log2_10 = dd(core::f64::consts::LOG2_10, 1.661617516973592e-16);
    let sqrt_2 = dd(core::f64::consts::SQRT_2, -9.667293313452913e-17);
    for (name, got, want) in [
        (
            "exp(2)",
            Real::exp(f(2.0)),
            dd(7.38905609893065, -1.7971139497839148e-16),
        ),
        (
            "ln(3)",
            Real::ln(f(3.0)),
            dd(1.0986122886681098, -9.07129723500153e-17),
        ),
        // log_3(10), not log_10(3).
        (
            "log(10, 3)",
            Real::log(f(10.0), f(3.0)),
            dd(2.0959032742893844, 2.161561338649219e-16),
        ),
        ("log2(10)", Real::log2(f(10.0)), log2_10),
        (
            "log10(3)",
            Real::log10(f(3.0)),
            dd(0.47712125471966244, 1.8999057013019158e-18),
        ),
        (
            "powf(3, 1.25)",
            Real::powf(f(3.0), f(1.25)),
            dd(3.9482220388574776, -1.957754449617468e-16),
        ),
        ("sqrt(2)", Real::sqrt(f(2.0)), sqrt_2),
        (
            "cbrt(2)",
            Real::cbrt(f(2.0)),
            dd(1.2599210498948732, -2.589933375300507e-17),
        ),
    ] {
        assert_close(name, got, want);
    }
}

#[test]
fn test_realfield_trigonometric() {
    let f = |x: f64| Float106::from(x);
    for (name, got, want) in [
        (
            "sin(1)",
            Real::sin(f(1.0)),
            dd(0.8414709848078965, 1.776845092935536e-18),
        ),
        (
            "cos(1)",
            Real::cos(f(1.0)),
            dd(0.5403023058681398, -4.760954612604417e-17),
        ),
        (
            "tan(1)",
            Real::tan(f(1.0)),
            dd(1.5574077246549023, -6.186464176037592e-17),
        ),
        (
            "asin(1/4)",
            Real::asin(f(0.25)),
            dd(0.25268025514207865, 6.584019697419058e-18),
        ),
        (
            "acos(1/4)",
            Real::acos(f(0.25)),
            dd(1.318116071652818, -8.628309713092261e-19),
        ),
        (
            "atan(2)",
            Real::atan(f(2.0)),
            dd(1.1071487177940904, 9.40447137356638e-17),
        ),
        // Exchanged operands or a lost quadrant change the answer.
        (
            "atan2(1, 2)",
            Real::atan2(f(1.0), f(2.0)),
            dd(0.4636476090008061, 2.2698777452961687e-17),
        ),
        (
            "atan2(1, -2)",
            Real::atan2(f(1.0), f(-2.0)),
            dd(2.677945044588987, 1.5527705369303147e-16),
        ),
    ] {
        assert_close(name, got, want);
    }
}

#[test]
fn test_realfield_hyperbolic() {
    let one = Float106::from(1.0);
    for (name, got, want) in [
        (
            "sinh(1)",
            Real::sinh(one),
            dd(1.1752011936438014, 7.849672142285669e-17),
        ),
        (
            "cosh(1)",
            Real::cosh(one),
            dd(1.5430806348152437, 6.606796775006833e-17),
        ),
        (
            "tanh(1)",
            Real::tanh(one),
            dd(0.7615941559557649, 3.7090214482164924e-17),
        ),
    ] {
        assert_close(name, got, want);
    }
}

// =============================================================================
// Constants
// =============================================================================

#[test]
fn test_realfield_constants() {
    assert_eq!(
        <Float106 as Real>::pi(),
        dd(core::f64::consts::PI, 1.2246467991473532e-16)
    );
    assert_eq!(
        <Float106 as Real>::e(),
        dd(core::f64::consts::E, 1.4456468917292502e-16)
    );
    // ln(e) = 1 and sin(pi) = 0 hold to the precision of the constants, not to that of `f64`.
    assert_close(
        "ln(e)",
        Real::ln(<Float106 as Real>::e()),
        Float106::from(1.0),
    );
    assert!(Float::abs(Real::sin(<Float106 as Real>::pi())) < Float106::from(1e-31));
}

#[test]
fn test_realfield_epsilon() {
    // 2^-104.
    let eps = <Float106 as Real>::epsilon();
    let one = Float106::from(1.0);
    assert_eq!(eps, Float106::from(f64::powi(2.0, -104)));
    assert!(one + eps > one);
}

// =============================================================================
// DivisionAlgebra
// =============================================================================

#[test]
fn test_divisionalgebra_conjugate() {
    // The identity on the reals, both halves included.
    let x = dd(-5.0, TINY);
    assert_eq!(DivisionAlgebra::conjugate(&x), x);
}

#[test]
fn test_divisionalgebra_norm_sqr() {
    // (3 + t)² = 9 + 6t + t², where t² = 2^-120 lies below the 106-bit significand.
    assert_eq!(
        DivisionAlgebra::norm_sqr(&dd(-3.0, -TINY)),
        dd(9.0, 6.0 * TINY)
    );
}

#[test]
fn test_divisionalgebra_inverse() {
    let three = Float106::from(3.0);
    let third = DivisionAlgebra::inverse(&three);
    assert_close("1/3", third, dd(0.3333333333333333, 1.850371707708594e-17));
    assert_close("3 * 1/3", three * third, Float106::from(1.0));
    assert_eq!(
        DivisionAlgebra::inverse(&Float106::from(-4.0)),
        Float106::from(-0.25)
    );
}
