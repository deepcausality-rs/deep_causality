/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for Float trait implementation on DoubleFloat.

use core::num::FpCategory;
use deep_causality_num::{Float, Float106};

/// Both words of an exactly representable result.
///
/// Every expectation that uses this is a value the type holds exactly — a small integer, a dyadic
/// fraction, or an exact root or logarithm — so the low word must be exactly zero. A tolerance on
/// the high word alone accepts any low word at all.
fn assert_exact(got: Float106, want: f64) {
    assert_eq!(got.hi(), want, "high word");
    assert_eq!(
        got.lo(),
        0.0,
        "low word must be exactly zero for an exactly representable result"
    );
}

/// Relative error, for the results that are not exactly representable.
fn rel_err(got: Float106, want: Float106) -> f64 {
    if want == Float106::from(0.0) {
        return f64::from(<Float106 as Float>::abs(got));
    }
    f64::from(<Float106 as Float>::abs(got - want) / <Float106 as Float>::abs(want))
}

/// About 80 units of `2^-106`.
const TOL: f64 = 1e-30;

// =============================================================================
// Special Values Tests
// =============================================================================

#[test]
fn test_nan() {
    let nan = <Float106 as Float>::nan();
    assert!(nan.is_nan());
}

#[test]
fn test_infinity() {
    let inf = <Float106 as Float>::infinity();
    assert!(inf.is_infinite());
    assert!(Float::is_sign_positive(inf));
}

#[test]
fn test_neg_infinity() {
    let neg_inf = <Float106 as Float>::neg_infinity();
    assert!(neg_inf.is_infinite());
    assert!(Float::is_sign_negative(neg_inf));
}

#[test]
fn test_neg_zero() {
    let neg_zero = <Float106 as Float>::neg_zero();
    assert!(Float::is_sign_negative(neg_zero));
    assert_eq!(neg_zero, Float106::from(0.0));
}

#[test]
fn test_min_value() {
    let min = <Float106 as Float>::min_value();
    assert_exact(min, f64::MIN);
}

#[test]
fn test_min_positive_value() {
    let min_pos = <Float106 as Float>::min_positive_value();
    assert_exact(min_pos, f64::MIN_POSITIVE);
}

#[test]
fn test_max_value() {
    let max = <Float106 as Float>::max_value();
    assert_exact(max, f64::MAX);
}

#[test]
fn test_epsilon() {
    let eps = <Float106 as Float>::epsilon();
    assert_exact(eps, 2f64.powi(-104));
}

#[test]
fn test_constants_of_the_trait_are_the_double_double_ones() {
    assert_eq!(<Float106 as Float>::pi(), Float106::PI);
    assert_eq!(<Float106 as Float>::e(), Float106::E);
}

// =============================================================================
// Classification Tests
// =============================================================================

#[test]
fn test_is_nan_trait() {
    let nan = <Float106 as Float>::nan();
    assert!(Float::is_nan(nan));
}

#[test]
fn test_is_infinite_trait() {
    let inf = <Float106 as Float>::infinity();
    assert!(Float::is_infinite(inf));
}

#[test]
fn test_is_finite_trait() {
    let x = Float106::from(42.0);
    assert!(Float::is_finite(x));
}

#[test]
fn test_is_normal_trait() {
    let x = Float106::from(42.0);
    assert!(Float::is_normal(x));
}

#[test]
fn test_is_subnormal() {
    let x = Float106::from(f64::MIN_POSITIVE / 2.0);
    assert!(Float::is_subnormal(x));
}

#[test]
fn test_classify_normal() {
    let x = Float106::from(42.0);
    assert_eq!(Float::classify(x), FpCategory::Normal);
}

#[test]
fn test_classify_zero() {
    let x = Float106::from(0.0);
    assert_eq!(Float::classify(x), FpCategory::Zero);
}

#[test]
fn test_classify_infinite() {
    let x = <Float106 as Float>::infinity();
    assert_eq!(Float::classify(x), FpCategory::Infinite);
}

#[test]
fn test_classify_nan() {
    let x = <Float106 as Float>::nan();
    assert_eq!(Float::classify(x), FpCategory::Nan);
}

/// Every predicate over one value of each category, against `f64`.
#[test]
fn test_predicates_follow_f64_in_every_category() {
    for v in [
        0.0,
        -0.0,
        5e-324,
        -1e-310,
        f64::MIN_POSITIVE,
        -42.0,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        let x = Float106::from(v);
        assert_eq!(Float::is_nan(x), v.is_nan(), "is_nan({v})");
        assert_eq!(Float::is_infinite(x), v.is_infinite(), "is_infinite({v})");
        assert_eq!(Float::is_finite(x), v.is_finite(), "is_finite({v})");
        assert_eq!(Float::is_normal(x), v.is_normal(), "is_normal({v})");
        assert_eq!(
            Float::is_subnormal(x),
            v.is_subnormal(),
            "is_subnormal({v})"
        );
        assert_eq!(Float::classify(x), v.classify(), "classify({v})");
        assert_eq!(
            Float::is_sign_positive(x),
            v.is_sign_positive(),
            "is_sign_positive({v})"
        );
        assert_eq!(
            Float::is_sign_negative(x),
            v.is_sign_negative(),
            "is_sign_negative({v})"
        );
    }
}

// =============================================================================
// Rounding Tests
// =============================================================================

#[test]
fn test_floor() {
    let x = Float106::from(3.7);
    assert_exact(Float::floor(x), 3.0);
}

#[test]
fn test_floor_negative() {
    let x = Float106::from(-3.3);
    assert_exact(Float::floor(x), -4.0);
}

#[test]
fn test_ceil() {
    let x = Float106::from(3.3);
    assert_exact(Float::ceil(x), 4.0);
}

#[test]
fn test_ceil_negative() {
    let x = Float106::from(-3.7);
    assert_exact(Float::ceil(x), -3.0);
}

#[test]
fn test_round() {
    let x = Float106::from(3.5);
    assert_exact(Float::round(x), 4.0);
}

#[test]
fn test_round_down() {
    let x = Float106::from(3.4);
    assert_exact(Float::round(x), 3.0);
}

#[test]
fn test_trunc() {
    let x = Float106::from(3.9);
    assert_exact(Float::trunc(x), 3.0);
}

#[test]
fn test_trunc_negative() {
    let x = Float106::from(-3.9);
    assert_exact(Float::trunc(x), -3.0);
}

#[test]
fn test_fract() {
    // 3.7 is not representable, so the fractional part is not the f64 0.7 either: it is
    // whatever remains after the integer part is removed from the stored value. The defining
    // property is the split itself, which is exact.
    let x = Float106::from(3.7);
    assert_eq!(Float::fract(x), x - Float106::from(3.0));
    assert_eq!(Float::trunc(x) + Float::fract(x), x);
    for v in [3.7_f64, -3.7, 0.5, -0.5, 42.0, 0.0] {
        let d = Float106::from(v);
        assert_eq!(Float::trunc(d) + Float::fract(d), d, "trunc+fract at {v}");
    }
}

// =============================================================================
// Sign Tests
// =============================================================================

#[test]
fn test_abs() {
    let x = Float106::from(-42.0);
    assert_exact(Float::abs(x), 42.0);
}

#[test]
fn test_abs_positive() {
    let x = Float106::from(42.0);
    assert_exact(Float::abs(x), 42.0);
}

#[test]
fn test_signum_positive() {
    let x = Float106::from(42.0);
    assert_exact(Float::signum(x), 1.0);
}

#[test]
fn test_signum_negative() {
    let x = Float106::from(-42.0);
    assert_exact(Float::signum(x), -1.0);
}

#[test]
fn test_is_sign_positive_trait() {
    let x = Float106::from(42.0);
    assert!(Float::is_sign_positive(x));
}

#[test]
fn test_is_sign_negative_trait() {
    let x = Float106::from(-42.0);
    assert!(Float::is_sign_negative(x));
}

// =============================================================================
// Arithmetic Operations
// =============================================================================

#[test]
fn test_mul_add() {
    let x = Float106::from(2.0);
    let a = Float106::from(3.0);
    let b = Float106::from(4.0);
    // x * a + b = 2 * 3 + 4 = 10
    let result = Float::mul_add(x, a, b);
    assert_exact(result, 10.0);
}

#[test]
fn test_recip() {
    let x = Float106::from(4.0);
    let result = Float::recip(x);
    assert_exact(result, 0.25);
}

#[test]
fn test_powi_positive() {
    let x = Float106::from(2.0);
    let result = Float::powi(x, 3);
    assert_exact(result, 8.0);
}

#[test]
fn test_powi_negative() {
    let x = Float106::from(2.0);
    let result = Float::powi(x, -2);
    assert_exact(result, 0.25);
}

#[test]
fn test_powi_zero() {
    let x = Float106::from(42.0);
    let result = Float::powi(x, 0);
    assert_exact(result, 1.0);
}

#[test]
fn test_powf() {
    let x = Float106::from(2.0);
    let n = Float106::from(3.0);
    let result = Float::powf(x, n);
    assert_exact(result, 8.0);
}

#[test]
fn test_sqrt() {
    let x = Float106::from(9.0);
    let result = Float::sqrt(x);
    assert_exact(result, 3.0);
}

#[test]
fn test_cbrt() {
    let x = Float106::from(27.0);
    let result = Float::cbrt(x);
    assert_exact(result, 3.0);
}

#[test]
fn test_cbrt_negative() {
    let x = Float106::from(-8.0);
    let result = Float::cbrt(x);
    assert_exact(result, -2.0);
}

#[test]
fn test_hypot() {
    let x = Float106::from(3.0);
    let y = Float106::from(4.0);
    let result = Float::hypot(x, y);
    assert_exact(result, 5.0);
}

// =============================================================================
// Exponential and Logarithmic
// =============================================================================

#[test]
fn test_exp() {
    let x = Float106::from(0.0);
    let result = Float::exp(x);
    assert_exact(result, 1.0);
}

#[test]
fn test_exp2() {
    let x = Float106::from(3.0);
    let result = Float::exp2(x);
    assert_exact(result, 8.0);
}

#[test]
fn test_ln() {
    // ln(1) is exactly zero, not merely small.
    let x = Float106::from(1.0);
    assert_exact(Float::ln(x), 0.0);
}

#[test]
fn test_log() {
    let x = Float106::from(8.0);
    let base = Float106::from(2.0);
    let result = Float::log(x, base);
    assert_exact(result, 3.0);
}

#[test]
fn test_log2() {
    // log2(8) is 3, reached through a logarithm ratio rather than exactly, so the low word
    // carries a rounding at the type's resolution.
    let x = Float106::from(8.0);
    let result = Float::log2(x);
    assert_eq!(result.hi(), 3.0);
    assert!(rel_err(result, Float106::from(3.0)) <= TOL);
    // Exact powers of two across a range.
    for k in 1..20 {
        let p = Float106::from((1u64 << k) as f64);
        assert!(
            rel_err(Float::log2(p), Float106::from(k as f64)) <= TOL,
            "log2(2^{k})"
        );
    }
}

#[test]
fn test_log10() {
    let x = Float106::from(1000.0);
    let result = Float::log10(x);
    assert_exact(result, 3.0);
    // Every power of ten the type holds exactly, 5^45 being the last below 2^106.
    let mut power = Float106::from(1.0);
    for k in 0..=45 {
        assert_exact(Float::log10(power), k as f64);
        power *= Float106::from(10.0);
    }
    // A value next to a power of ten is not one.
    assert!(Float::log10(Float106::new(1000.0, 1e-20)) > Float106::from(3.0));
}

// =============================================================================
// Min/Max/Clamp
// =============================================================================

#[test]
fn test_max() {
    let x = Float106::from(3.0);
    let y = Float106::from(5.0);
    let result = Float::max(x, y);
    assert_exact(result, 5.0);
}

#[test]
fn test_min() {
    let x = Float106::from(3.0);
    let y = Float106::from(5.0);
    let result = Float::min(x, y);
    assert_exact(result, 3.0);
}

#[test]
fn test_clamp_via_float() {
    let x = Float106::from(15.0);
    let min = Float106::from(0.0);
    let max = Float106::from(10.0);
    let result = Float::clamp(x, min, max);
    assert_exact(result, 10.0);
}

// =============================================================================
// Edge Case / Branch Coverage
// =============================================================================

#[test]
fn test_clamp_below_min() {
    let x = Float106::from(-5.0);
    let min = Float106::from(0.0);
    let max = Float106::from(10.0);
    let result = Float::clamp(x, min, max);
    assert_exact(result, 0.0);
}

#[test]
fn test_clamp_in_range() {
    let x = Float106::from(3.0);
    let min = Float106::from(0.0);
    let max = Float106::from(10.0);
    let result = Float::clamp(x, min, max);
    assert_exact(result, 3.0);
}

#[test]
fn test_signum_nan() {
    let x = <Float106 as Float>::nan();
    assert!(Float::signum(x).is_nan());
}

#[test]
fn test_signum_neg_zero_lo() {
    // `new` moves the low word up, so this is an ordinary negative value.
    let x = Float106::new(0.0, -1.0e-30);
    assert_exact(Float::signum(x), -1.0);
}

#[test]
fn test_abs_neg_zero_lo() {
    let x = Float106::new(0.0, -1.0e-30);
    assert_exact(Float::abs(x), 1.0e-30);
}

#[test]
fn test_powf_negative_base_nan() {
    let x = Float106::from(-2.0);
    let n = Float106::from(0.5);
    assert!(Float::powf(x, n).is_nan());
}

#[test]
fn test_sqrt_negative_nan() {
    let x = Float106::from(-1.0);
    assert!(Float::sqrt(x).is_nan());
}

#[test]
fn test_sqrt_zero() {
    let x = Float106::from(0.0);
    assert_eq!(Float::sqrt(x).hi(), 0.0);
}

#[test]
fn test_exp_nan() {
    let x = <Float106 as Float>::nan();
    assert!(Float::exp(x).is_nan());
}

#[test]
fn test_exp_overflow_to_infinity() {
    let x = Float106::from(1000.0);
    assert!(Float::exp(x).is_infinite());
}

#[test]
fn test_exp_underflow_to_zero() {
    let x = Float106::from(-1000.0);
    assert_eq!(Float::exp(x).hi(), 0.0);
}

#[test]
fn test_ln_zero_returns_neg_infinity() {
    let x = Float106::from(0.0);
    let r = Float::ln(x);
    assert!(r.is_infinite() && Float::is_sign_negative(r));
}

#[test]
fn test_ln_negative_nan() {
    let x = Float106::from(-1.0);
    assert!(Float::ln(x).is_nan());
}

#[test]
fn test_max_nan_first() {
    let nan = <Float106 as Float>::nan();
    let y = Float106::from(2.0);
    assert_exact(Float::max(nan, y), 2.0);
}

#[test]
fn test_max_nan_second() {
    let x = Float106::from(2.0);
    let nan = <Float106 as Float>::nan();
    assert_exact(Float::max(x, nan), 2.0);
}

#[test]
fn test_min_nan_first() {
    let nan = <Float106 as Float>::nan();
    let y = Float106::from(2.0);
    assert_exact(Float::min(nan, y), 2.0);
}

#[test]
fn test_min_nan_second() {
    let x = Float106::from(2.0);
    let nan = <Float106 as Float>::nan();
    assert_exact(Float::min(x, nan), 2.0);
}

/// `atan2(+0, +0)` is `+0`, which is what `f64` returns for the same pair.
#[test]
fn test_atan2_zero_zero_is_zero() {
    let z = Float106::from(0.0);
    let r = Float::atan2(z, z);

    assert!(!r.is_nan(), "atan2(0, 0) must be finite");
    assert_eq!(r.hi(), f64::atan2(0.0, 0.0));
}

#[test]
fn test_atan2_positive_y_zero_x() {
    let y = Float106::from(1.0);
    let x = Float106::from(0.0);
    let r = Float::atan2(y, x);
    assert_eq!(r, Float106::FRAC_PI_2);
}

#[test]
fn test_atan2_negative_y_zero_x() {
    let y = Float106::from(-1.0);
    let x = Float106::from(0.0);
    let r = Float::atan2(y, x);
    assert_eq!(r, -Float106::FRAC_PI_2);
}

#[test]
fn test_asin_one() {
    let x = Float106::from(1.0);
    let r = Float::asin(x);
    assert_eq!(r, Float106::FRAC_PI_2);
}

#[test]
fn test_asin_neg_one() {
    let x = Float106::from(-1.0);
    let r = Float::asin(x);
    assert_eq!(r, -Float106::FRAC_PI_2);
}

#[test]
fn test_asin_out_of_range_nan() {
    let x = Float106::from(2.0);
    assert!(Float::asin(x).is_nan());
}

#[test]
fn test_acos_out_of_range_nan() {
    let x = Float106::from(2.0);
    assert!(Float::acos(x).is_nan());
}

#[test]
fn test_acosh_below_one_nan() {
    let x = Float106::from(0.5);
    assert!(Float::acosh(x).is_nan());
}

#[test]
fn test_atanh_one_infinity() {
    let x = Float106::from(1.0);
    assert!(Float::atanh(x).is_infinite());
}

#[test]
fn test_atanh_neg_one_neg_infinity() {
    let x = Float106::from(-1.0);
    let r = Float::atanh(x);
    assert!(r.is_infinite() && Float::is_sign_negative(r));
}

#[test]
fn test_atanh_out_of_range_nan() {
    let x = Float106::from(2.0);
    assert!(Float::atanh(x).is_nan());
}

#[test]
fn test_to_degrees() {
    // π at the type's own precision converts to exactly 180 degrees.
    assert_exact(Float::to_degrees(Float106::PI), 180.0);
    assert_exact(Float::to_degrees(Float106::TWO_PI), 360.0);
    assert_exact(Float::to_degrees(Float106::FRAC_PI_2), 90.0);
    assert_exact(Float::to_degrees(Float106::from(0.0)), 0.0);

    // The f64 π is not π: it is short by about 1.22e-16, and the conversion reports that
    // rather than rounding it away. A tolerance of 1e-14 here would hide the difference
    // between the two constants, which is the whole reason the wide type exists.
    let f64_pi = Float106::from(core::f64::consts::PI);
    let degrees = Float::to_degrees(f64_pi);
    assert_eq!(degrees.hi(), 180.0);
    assert!(
        degrees.lo() < 0.0,
        "the f64 pi is below pi, so its degree measure is below 180"
    );
    assert!(degrees != Float106::from(180.0));
}

#[test]
fn test_to_radians() {
    // 180 degrees is π at the full precision of the type, not merely to f64.
    let r = Float::to_radians(Float106::from(180.0));
    assert_eq!(r.hi(), Float106::PI.hi());
    assert!(rel_err(r, Float106::PI) <= TOL);
    // Round trip, over a spread of angles including the negative and zero cases.
    for deg in [0.0_f64, 30.0, 45.0, 90.0, 180.0, 360.0, -90.0, -270.0] {
        let d = Float106::from(deg);
        assert!(
            rel_err(Float::to_degrees(Float::to_radians(d)), d) <= TOL,
            "round trip at {deg}"
        );
    }
}

#[test]
fn test_copysign_positive_sign() {
    let x = Float106::from(-3.0);
    let s = Float106::from(2.0);
    assert_exact(Float::copysign(x, s), 3.0);
}

#[test]
fn test_copysign_negative_sign() {
    let x = Float106::from(3.0);
    let s = Float106::from(-2.0);
    assert_exact(Float::copysign(x, s), -3.0);
}

#[test]
fn test_integer_decode() {
    let x = Float106::from(42.0);
    let (m, e, s) = Float::integer_decode(x);
    let (m_ref, e_ref, s_ref) = 42.0_f64.integer_decode();
    assert_eq!(m, m_ref);
    assert_eq!(e, e_ref);
    assert_eq!(s, s_ref);
}

#[test]
fn test_floor_integer_input() {
    // Triggers the hi_floor == hi branch
    let x = Float106::new(3.0, 0.7);
    let r = Float::floor(x);
    assert_exact(r, 3.0);
}

#[test]
fn test_ceil_integer_input() {
    let x = Float106::new(3.0, 0.3);
    let r = Float::ceil(x);
    assert_exact(r, 4.0);
}

#[test]
fn test_round_integer_input() {
    let x = Float106::new(3.0, 0.6);
    let r = Float::round(x);
    assert_exact(r, 4.0);
}

#[test]
fn test_trunc_integer_input() {
    let x = Float106::new(3.0, 0.8);
    let r = Float::trunc(x);
    assert_exact(r, 3.0);
}

/// Rounding where the low word decides. The value is `hi + lo`, and the expected integers are
/// `(floor, ceil, round, trunc)` as pairs.
#[test]
fn test_rounding_reads_the_whole_value() {
    type Pair = (f64, f64);
    const BIG: f64 = 18014398509481984.0; // 2^54, where `f64` holds every fourth integer
    let table: [(Pair, [Pair; 4]); 12] = [
        (
            (3.0, -1e-20),
            [(2.0, 0.0), (3.0, 0.0), (3.0, 0.0), (2.0, 0.0)],
        ),
        (
            (3.0, 1e-20),
            [(3.0, 0.0), (4.0, 0.0), (3.0, 0.0), (3.0, 0.0)],
        ),
        (
            (2.5, 1e-20),
            [(2.0, 0.0), (3.0, 0.0), (3.0, 0.0), (2.0, 0.0)],
        ),
        (
            (2.5, -1e-20),
            [(2.0, 0.0), (3.0, 0.0), (2.0, 0.0), (2.0, 0.0)],
        ),
        (
            (3.5, -1e-20),
            [(3.0, 0.0), (4.0, 0.0), (3.0, 0.0), (3.0, 0.0)],
        ),
        ((2.5, 0.0), [(2.0, 0.0), (3.0, 0.0), (3.0, 0.0), (2.0, 0.0)]),
        (
            (2.25, 1e-20),
            [(2.0, 0.0), (3.0, 0.0), (2.0, 0.0), (2.0, 0.0)],
        ),
        (
            (2.75, -1e-20),
            [(2.0, 0.0), (3.0, 0.0), (3.0, 0.0), (2.0, 0.0)],
        ),
        // A tie held by the low word alone goes away from zero.
        ((BIG, 0.5), [(BIG, 0.0), (BIG, 1.0), (BIG, 1.0), (BIG, 0.0)]),
        (
            (BIG, -0.5),
            [(BIG, -1.0), (BIG, 0.0), (BIG, 0.0), (BIG, -1.0)],
        ),
        (
            (BIG, 0.75),
            [(BIG, 0.0), (BIG, 1.0), (BIG, 1.0), (BIG, 0.0)],
        ),
        (
            (BIG, -0.75),
            [(BIG, -1.0), (BIG, 0.0), (BIG, -1.0), (BIG, -1.0)],
        ),
    ];
    for ((hi, lo), [floor, ceil, round, trunc]) in table {
        let x = Float106::from_raw(hi, lo);
        let p = |(hi, lo)| Float106::from_raw(hi, lo);
        assert_eq!(Float::floor(x), p(floor), "floor({hi}, {lo})");
        assert_eq!(Float::ceil(x), p(ceil), "ceil({hi}, {lo})");
        assert_eq!(Float::round(x), p(round), "round({hi}, {lo})");
        assert_eq!(Float::trunc(x), p(trunc), "trunc({hi}, {lo})");
        // Rounding commutes with negation, floor and ceil trading places.
        assert_eq!(Float::floor(-x), -p(ceil), "floor(-({hi}, {lo}))");
        assert_eq!(Float::ceil(-x), -p(floor), "ceil(-({hi}, {lo}))");
        assert_eq!(Float::round(-x), -p(round), "round(-({hi}, {lo}))");
        assert_eq!(Float::trunc(-x), -p(trunc), "trunc(-({hi}, {lo}))");
        // The fraction is what truncation removes, and the two halves add up exactly.
        let fract = Float::fract(x);
        assert!(Float::abs(fract) < Float106::from(1.0));
        assert_eq!(Float::trunc(x) + fract, x, "trunc + fract at ({hi}, {lo})");
    }
}

#[test]
fn test_round_to_zero_keeps_the_sign() {
    // -0.5 + 1e-20 lies above the tie and rounds to a negative zero, as f64 rounds -0.25.
    let r = Float::round(Float106::new(-0.5, 1e-20));
    assert_eq!(r.hi().to_bits(), (-0.0f64).to_bits());
    let r = Float::round(Float106::new(0.5, -1e-20));
    assert_eq!(r.hi().to_bits(), 0.0f64.to_bits());
}

#[test]
fn test_fract_is_exact_when_the_low_word_holds_the_fraction() {
    let big = 2f64.powi(80);
    assert_eq!(
        Float::fract(Float106::from_raw(big, 0.25)),
        Float106::from(0.25)
    );
    assert_eq!(
        Float::fract(Float106::from_raw(big, -1e-20)),
        Float106::new(1.0, -1e-20)
    );
    assert_eq!(
        Float::fract(Float106::from_raw(-big, 1e-20)),
        Float106::new(-1.0, 1e-20)
    );
}

#[test]
fn test_max_min_and_clamp_compare_the_low_word() {
    let small = Float106::new(1.0, 1e-20);
    let large = Float106::new(1.0, 2e-20);
    assert_eq!(Float::max(small, large), large);
    assert_eq!(Float::max(large, small), large);
    assert_eq!(Float::min(small, large), small);
    assert_eq!(Float::min(large, small), small);
    assert_eq!(Float::clamp(Float106::from(1.0), small, large), small);
    assert_eq!(Float::clamp(Float106::new(1.0, 3e-20), small, large), large);
}

/// A negative base has a real power for an integer exponent, signed by its parity, and an infinite
/// exponent counts as even. Parity is read off the whole exponent.
#[test]
fn test_powf_of_a_negative_base() {
    let f = |x: f64, n: Float106| Float::powf(Float106::from(x), n);
    let d = Float106::from;
    assert_exact(f(-2.0, d(3.0)), -8.0);
    assert_exact(f(-2.0, d(4.0)), 16.0);
    assert_exact(f(-2.0, d(-1.0)), -0.5);
    assert!(f(-2.0, Float106::new(3.0, 1e-20)).is_nan());
    // 2^60 + 1 is odd, and only the low word says so.
    let odd = Float106::from_raw(2f64.powi(60), 1.0);
    assert_exact(f(-1.0, odd), -1.0);
    assert_exact(f(-1.0, d(2f64.powi(60))), 1.0);
}

// =============================================================================
// Fused multiply-add: the single rounding `Float::mul_add` promises
// =============================================================================
//
// `self * a + b` rounds twice. `Mul` returns a canonical double-double, which means the exact
// product is reduced to 106 bits before `b` is ever seen, and the terms below the last bit are
// gone. Those terms are what a fused multiply-add is called for: they are negligible only while
// the leading terms survive, and `b` is the thing that cancels the leading terms.
//
// Each test below states an exact answer that the unfused form cannot reach.

/// `(s+1)(s−1) − s²` is `−1` for every `s`, and `lo · lo` is the only term carrying it.
///
/// At `s = 2⁵⁴` the double-double holds `s+1` as `(2⁵⁴, 1)` and `s−1` as `(2⁵⁴, −1)`. The high
/// words give `2¹⁰⁸`, the two cross terms cancel, `b` removes `2¹⁰⁸`, and what remains is
/// `1 · (−1)`. A product rounded before the subtraction has already dropped it.
#[test]
fn test_mul_add_keeps_the_term_a_rounded_product_drops() {
    let one = Float106::from(1.0);

    for exponent in [54, 55, 60, 80] {
        let s = Float106::from(2f64.powi(exponent));
        let det = Float::mul_add(s + one, s - one, -(s * s));

        assert_exact(det, -1.0);
    }
}

/// The same identity, stated against the unfused form it is meant to improve on.
#[test]
fn test_mul_add_beats_the_unfused_form_under_cancellation() {
    let one = Float106::from(1.0);
    let s = Float106::from(2f64.powi(54));

    let unfused = (s + one) * (s - one) + -(s * s);
    let fused = Float::mul_add(s + one, s - one, -(s * s));

    assert_eq!(unfused.hi(), 0.0, "the rounded product loses the -1");
    assert_exact(fused, -1.0);
}

/// A residue far below the terms it travels with still arrives.
///
/// `a = 1 + 2⁻⁶⁰` squares to `1 + 2⁻⁵⁹ + 2⁻¹²⁰`. Subtracting `1 + 2⁻⁵⁹` leaves `2⁻¹²⁰`, which is
/// `2⁻⁶¹` times the cross terms it sits beside. Accumulating the expansion into a single `f64`
/// rounds it away; accumulating into a double-double keeps it.
#[test]
fn test_mul_add_keeps_a_residue_far_below_the_cross_terms() {
    let a = Float106::from_raw(1.0, 2f64.powi(-60));
    let b = -Float106::from_raw(1.0, 2f64.powi(-59));

    let fused = Float::mul_add(a, a, b);

    assert_eq!(fused.hi(), 2f64.powi(-120), "the lo * lo term survives");
    assert_eq!(fused.lo(), 0.0);
}

/// Nothing changes for the ordinary case the trait's own example states.
#[test]
fn test_mul_add_ordinary_values() {
    assert_exact(
        Float::mul_add(
            Float106::from(10.0),
            Float106::from(4.0),
            Float106::from(60.0),
        ),
        100.0,
    );
    assert_exact(
        Float::mul_add(
            Float106::from(-1.5),
            Float106::from(4.0),
            Float106::from(6.0),
        ),
        0.0,
    );
    assert_exact(
        Float::mul_add(
            Float106::from(2.0),
            Float106::from(3.0),
            Float106::from(4.0),
        ),
        10.0,
    );
}

/// At least as close as the hardware `f64` fused multiply-add, on inputs both types hold.
#[test]
fn test_mul_add_matches_the_f64_hardware_fma() {
    let cases = [
        (3.0f64, 7.0, 2.0),
        (0.1, 0.2, -0.02),
        (1e8 + 1.0, 1e8 - 1.0, -1e16),
        (-2.5, 4.25, 0.125),
    ];

    for (x, y, z) in cases {
        let wide = Float::mul_add(Float106::from(x), Float106::from(y), Float106::from(z));
        let narrow = x.mul_add(y, z);

        // The wide result is the reference; the hardware answer is it, rounded to f64.
        assert_eq!(
            wide.to_f64(),
            narrow,
            "f64 FMA disagrees for {x} * {y} + {z}"
        );
    }
}

/// Zeros keep their signs, and the identity cases stay identities.
#[test]
fn test_mul_add_zeros() {
    let zero = Float106::from(0.0);
    let one = Float106::from(1.0);
    let three = Float106::from(3.0);

    assert_exact(Float::mul_add(zero, three, one), 1.0);
    assert_exact(Float::mul_add(three, zero, one), 1.0);
    assert_exact(Float::mul_add(three, one, zero), 3.0);
    assert_exact(Float::mul_add(zero, zero, zero), 0.0);
}

/// The non-finite cases IEEE 754 fixes.
#[test]
fn test_mul_add_non_finite() {
    let inf = <Float106 as Float>::infinity();
    let neg_inf = <Float106 as Float>::neg_infinity();
    let nan = <Float106 as Float>::nan();
    let two = Float106::from(2.0);
    let one = Float106::from(1.0);
    let zero = Float106::from(0.0);

    // A non-finite product carries through the addition.
    assert!(Float::mul_add(inf, two, one).is_infinite());
    assert!(Float::mul_add(inf, two, one).is_sign_positive());
    assert!(Float::mul_add(neg_inf, two, one).is_infinite());
    assert!(Float::mul_add(neg_inf, two, one).is_sign_negative());

    // Opposite infinities meeting is the NaN case.
    assert!(Float::mul_add(inf, two, neg_inf).is_nan());

    // `inf * 0` is NaN before `b` is consulted.
    assert!(Float::mul_add(inf, zero, one).is_nan());

    // A NaN in any position propagates.
    assert!(Float::mul_add(nan, two, one).is_nan());
    assert!(Float::mul_add(two, nan, one).is_nan());
    assert!(Float::mul_add(two, two, nan).is_nan());

    // A non-finite addend against a finite product.
    assert!(Float::mul_add(two, two, inf).is_infinite());
    assert!(Float::mul_add(two, two, inf).is_sign_positive());
}

/// A sum that overflows where the product did not answers with the infinity, as `Add` does.
#[test]
fn test_mul_add_sum_overflows() {
    let huge = Float106::from(f64::MAX);
    let one = Float106::from(1.0);

    let result = Float::mul_add(huge, one, huge);

    assert!(result.is_infinite());
    assert!(result.is_sign_positive());
}

#[test]
fn test_round_reads_the_tie_off_the_whole_value() {
    // 2^60 + 2.5 and its neighbours: the low word is a half with an integer part of its own, and
    // the tie goes away from the zero of the whole value, whatever the sign of the low word.
    let big = 2f64.powi(60);
    for (hi, lo, want) in [
        (big, 2.5, 3.0),
        (big, -2.5, -2.0),
        (-big, 2.5, 2.0),
        (-big, -2.5, -3.0),
    ] {
        let got = Float::round(Float106::from_raw(hi, lo));
        assert_eq!((got.hi(), got.lo()), (hi, want), "round({hi:e} + {lo})");
    }
}

#[test]
fn test_log10_follows_a_power_that_lost_its_low_word() {
    // Near 10^-300 the low word is subnormal, so the rounded power is not 10^-300 and its logarithm
    // is not the integer. ln shares no shortcut with log10.
    for k in 272..=300 {
        let x = Float::powi(Float106::from(10.0), -k);
        let want = Float::ln(x) / <Float106 as Float>::ln(Float106::from(10.0));
        assert!(rel_err(Float::log10(x), want) <= 1e-31, "log10(10^-{k})");
    }
}
