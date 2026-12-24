/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use core::num::FpCategory;
use deep_causality_num::Float;

// Here we have to explicit cast into the trait type by using <f64 as Float> and Float::
// to prevent the Rust compiler to optimize away the trait dispatch for most methods.

/// Asserts agreement to four units of relative rounding, `4 * EPSILON * |expected|`.
///
/// The bound is the last-bit error of a math library, `std` or `libm`; every expected value passed
/// here is non-zero.
fn assert_close(actual: f64, expected: f64) {
    let bound = 4.0 * f64::EPSILON * expected.abs();
    assert!(
        (actual - expected).abs() <= bound,
        "{actual:e} differs from {expected:e} by more than {bound:e}"
    );
}

// The transcendental values at 1/2, 2 and 2^-10 below are 40-digit evaluations by an
// arbitrary-precision calculator, rounded to `f64`. At 1/2 no two of the functions agree.

// Constants
#[test]
fn test_nan() {
    assert!(<f64 as Float>::nan().is_nan());
}
#[test]
fn test_infinity() {
    assert_eq!(<f64 as Float>::infinity(), f64::INFINITY);
}
#[test]
fn test_neg_infinity() {
    assert_eq!(<f64 as Float>::neg_infinity(), f64::NEG_INFINITY);
}
#[test]
fn test_neg_zero() {
    // `-0.0 == 0.0`, so the bit pattern is what tells the two zeros apart.
    assert_eq!(<f64 as Float>::neg_zero().to_bits(), (-0.0f64).to_bits());
}
#[test]
fn test_min_value() {
    assert_eq!(<f64 as Float>::min_value(), f64::MIN);
}
#[test]
fn test_min_positive_value() {
    assert_eq!(<f64 as Float>::min_positive_value(), f64::MIN_POSITIVE);
}
#[test]
fn test_epsilon() {
    assert_eq!(<f64 as Float>::epsilon(), f64::EPSILON);
}
#[test]
fn test_pi_and_e() {
    assert_eq!(<f64 as Float>::pi(), std::f64::consts::PI);
    assert_eq!(<f64 as Float>::e(), std::f64::consts::E);
}
#[test]
fn test_max_value() {
    assert_eq!(<f64 as Float>::max_value(), f64::MAX);
}

// Methods
#[test]
fn is_nan_true() {
    assert!(Float::is_nan(f64::NAN));
}
#[test]
fn is_nan_false() {
    assert!(!Float::is_nan(1.0f64));
    assert!(!Float::is_nan(f64::INFINITY));
}
#[test]
fn is_infinite_true() {
    assert!(Float::is_infinite(f64::INFINITY));
    assert!(Float::is_infinite(f64::NEG_INFINITY));
}
#[test]
fn is_infinite_false() {
    assert!(!Float::is_infinite(1.0f64));
    assert!(!Float::is_infinite(f64::MAX));
    assert!(!Float::is_infinite(f64::NAN));
}
#[test]
fn is_finite_true() {
    assert!(Float::is_finite(1.0f64));
    assert!(Float::is_finite(f64::MIN));
    assert!(Float::is_finite(0.0f64));
}
#[test]
fn is_finite_false() {
    assert!(!Float::is_finite(f64::INFINITY));
    assert!(!Float::is_finite(f64::NEG_INFINITY));
    assert!(!Float::is_finite(f64::NAN));
}
#[test]
fn is_normal_true() {
    assert!(Float::is_normal(1.0f64));
    assert!(Float::is_normal(f64::MIN_POSITIVE));
}
#[test]
fn is_normal_false() {
    assert!(!Float::is_normal(0.0f64));
    assert!(!Float::is_normal(f64::MIN_POSITIVE / 2.0));
    assert!(!Float::is_normal(f64::INFINITY));
    assert!(!Float::is_normal(f64::NAN));
}
#[test]
fn is_subnormal_true() {
    assert!(Float::is_subnormal(f64::MIN_POSITIVE / 2.0));
}
#[test]
fn is_subnormal_false() {
    assert!(!Float::is_subnormal(1.0f64));
    assert!(!Float::is_subnormal(0.0f64));
    assert!(!Float::is_subnormal(f64::MIN_POSITIVE));
    assert!(!Float::is_subnormal(f64::NAN));
}
#[test]
fn classify_normal() {
    assert_eq!(Float::classify(1.0f64), FpCategory::Normal);
}
#[test]
fn classify_infinite() {
    assert_eq!(Float::classify(f64::INFINITY), FpCategory::Infinite);
}
#[test]
fn classify_zero_subnormal_nan() {
    assert_eq!(Float::classify(-0.0f64), FpCategory::Zero);
    assert_eq!(
        Float::classify(f64::MIN_POSITIVE / 2.0),
        FpCategory::Subnormal
    );
    assert_eq!(Float::classify(f64::NAN), FpCategory::Nan);
}
#[test]
fn floor_val() {
    assert_eq!(Float::floor(3.9f64), 3.0);
    assert_eq!(Float::floor(-3.1f64), -4.0);
}
#[test]
fn ceil_val() {
    assert_eq!(Float::ceil(3.1f64), 4.0);
    assert_eq!(Float::ceil(-3.9f64), -3.0);
}
#[test]
fn round_val() {
    // 2.5 separates half-away-from-zero (3) from half-to-even (2) and from floor (2).
    assert_eq!(Float::round(2.5f64), 3.0);
    assert_eq!(Float::round(-2.5f64), -3.0);
    assert_eq!(Float::round(2.4f64), 2.0);
    assert_eq!(Float::round(-2.4f64), -2.0);
}
#[test]
fn trunc_val() {
    assert_eq!(Float::trunc(3.9f64), 3.0);
    assert_eq!(Float::trunc(-3.9f64), -3.0);
}
#[test]
fn fract_val() {
    // The fraction keeps the sign of the operand: -3.75 is -3 - 0.75, not -4 + 0.25.
    assert_eq!(Float::fract(3.75f64), 0.75);
    assert_eq!(Float::fract(-3.75f64), -0.75);
}
#[test]
fn abs_val() {
    assert_eq!(Float::abs(-3.0f64), 3.0);
    assert_eq!(Float::abs(3.0f64), 3.0);
    assert_eq!(Float::abs(-0.0f64).to_bits(), 0);
}
#[test]
fn abs_nan() {
    assert!(Float::abs(f64::NAN).is_nan());
}
#[test]
fn signum_pos() {
    assert_eq!(Float::signum(3.0f64), 1.0);
}
#[test]
fn signum_neg() {
    assert_eq!(Float::signum(-3.0f64), -1.0);
}
#[test]
fn signum_zero() {
    assert_eq!(Float::signum(0.0f64), 1.0);
    assert_eq!(Float::signum(-0.0f64), -1.0);
}
#[test]
fn signum_nan() {
    assert!(Float::signum(f64::NAN).is_nan());
}
#[test]
fn is_sign_positive_true() {
    assert!(Float::is_sign_positive(1.0f64));
    assert!(Float::is_sign_positive(0.0f64));
}
#[test]
fn is_sign_positive_false() {
    assert!(!Float::is_sign_positive(-1.0f64));
    assert!(!Float::is_sign_positive(-0.0f64));
}
#[test]
fn is_sign_negative_true() {
    assert!(Float::is_sign_negative(-1.0f64));
    assert!(Float::is_sign_negative(-0.0f64));
}
#[test]
fn is_sign_negative_false() {
    assert!(!Float::is_sign_negative(1.0f64));
    assert!(!Float::is_sign_negative(0.0f64));
}
#[test]
fn mul_add_val() {
    assert_eq!(Float::mul_add(2.0f64, 3.0, 4.0), 10.0);
}
#[test]
fn recip_val() {
    assert_eq!(Float::recip(2.0f64), 0.5);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn powi_val() {
    assert_eq!(Float::powi(2.0f64, 3), 8.0);
    assert_eq!(Float::powi(3.0f64, 2), 9.0);
    assert_eq!(Float::powi(-2.0f64, 3), -8.0);
    assert_eq!(Float::powi(2.0f64, -2), 0.25);
    assert_eq!(Float::powi(5.0f64, 0), 1.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn powf_val() {
    assert_eq!(Float::powf(2.0f64, 3.0), 8.0);
    // 4^1.5 = 8 while 1.5^4 = 5.0625, so swapped operands fail.
    assert_eq!(Float::powf(4.0f64, 1.5), 8.0);
    assert!(Float::powf(-4.0f64, 0.5).is_nan());
}
#[test]
fn sqrt_val() {
    // sqrt(4) = 4 / 2, so 9 is the operand that tells a root from a halving.
    assert_eq!(Float::sqrt(9.0f64), 3.0);
    assert_eq!(Float::sqrt(0.25f64), 0.5);
}
#[test]
fn sqrt_neg() {
    assert!(Float::sqrt(-1.0f64).is_nan());
}
#[test]
fn exp_val() {
    assert_close(Float::exp(1.0f64), std::f64::consts::E);
    assert_close(Float::exp(0.5f64), 1.6487212707001282);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn exp2_val() {
    assert_eq!(Float::exp2(3.0f64), 8.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn ln_val() {
    assert_eq!(Float::ln(std::f64::consts::E), 1.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn log_val() {
    // log_2(8) = 3 while log_8(2) = 1/3, so swapped operands fail.
    assert_close(Float::log(8.0f64, 2.0), 3.0);
    assert_close(Float::log(2.0f64, 8.0), 1.0 / 3.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn log2_val() {
    assert_eq!(Float::log2(8.0f64), 3.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn log10_val() {
    assert_eq!(Float::log10(100.0f64), 2.0);
}
#[test]
fn to_degrees_val() {
    assert_eq!(Float::to_degrees(std::f64::consts::PI), 180.0);
}
#[test]
fn to_radians_val() {
    assert_eq!(Float::to_radians(180.0f64), std::f64::consts::PI);
}
#[test]
fn max_val() {
    assert_eq!(Float::max(1.0f64, 2.0), 2.0);
    assert_eq!(Float::max(2.0f64, 1.0), 2.0);
}
#[test]
fn min_val() {
    assert_eq!(Float::min(1.0f64, 2.0), 1.0);
    assert_eq!(Float::min(2.0f64, 1.0), 1.0);
}
#[test]
fn max_and_min_return_the_number_when_one_operand_is_nan() {
    assert_eq!(Float::max(f64::NAN, 1.0), 1.0);
    assert_eq!(Float::max(1.0, f64::NAN), 1.0);
    assert_eq!(Float::min(f64::NAN, 1.0), 1.0);
    assert_eq!(Float::min(1.0, f64::NAN), 1.0);
    assert!(Float::max(f64::NAN, f64::NAN).is_nan());
    assert!(Float::min(f64::NAN, f64::NAN).is_nan());
}
#[test]
fn clamp_val() {
    assert_eq!(Float::clamp(1.5f64, 1.0, 2.0), 1.5);
}
#[test]
fn clamp_low() {
    assert_eq!(Float::clamp(0.5f64, 1.0, 2.0), 1.0);
}
#[test]
fn clamp_high() {
    assert_eq!(Float::clamp(2.5f64, 1.0, 2.0), 2.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn cbrt_val() {
    assert_eq!(Float::cbrt(27.0f64), 3.0);
    assert_eq!(Float::cbrt(-8.0f64), -2.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn hypot_val() {
    assert_eq!(Float::hypot(3.0f64, 4.0), 5.0);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn sin_val() {
    assert_close(Float::sin(0.5f64), 0.479425538604203);
    assert_close(Float::sin(-0.5f64), -0.479425538604203);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn cos_val() {
    assert_close(Float::cos(0.5f64), 0.8775825618903728);
    assert_close(Float::cos(std::f64::consts::PI), -1.0);
}
#[test]
fn tan_val() {
    assert_close(Float::tan(0.5f64), 0.5463024898437905);
    assert_close(Float::tan(-0.5f64), -0.5463024898437905);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn asin_val() {
    // asin(1/2) = pi/6.
    assert_close(Float::asin(0.5f64), std::f64::consts::FRAC_PI_6);
    assert_close(Float::asin(-1.0f64), -std::f64::consts::FRAC_PI_2);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn acos_val() {
    // acos(1/2) = pi/3 and acos(-1) = pi.
    assert_close(Float::acos(0.5f64), std::f64::consts::FRAC_PI_3);
    assert_close(Float::acos(-1.0f64), std::f64::consts::PI);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn atan_val() {
    assert_close(Float::atan(0.5f64), 0.4636476090008061);
    assert_close(Float::atan(-0.5f64), -0.4636476090008061);
}
#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation produces last-bit differences vs hardware; test is correct under normal CI.
fn atan2_val() {
    // `self` is the ordinate. The point (x, y) = (-2, 1) lies in the second quadrant and
    // (-2, -1) in the third, so swapped operands or a plain `atan(y / x)` fail.
    assert_close(Float::atan2(1.0f64, -2.0), 2.677945044588987);
    assert_close(Float::atan2(-1.0f64, -2.0), -2.677945044588987);
}
#[test]
fn sin_cos_val() {
    let (s, c) = Float::sin_cos(0.5f64);
    assert_close(s, 0.479425538604203);
    assert_close(c, 0.8775825618903728);
}
#[test]
fn exp_m1_val() {
    assert_close(Float::exp_m1(0.5f64), 0.6487212707001282);
    // At x = 2^-10 the direct form loses ten bits to cancellation; this one keeps them.
    let x = 2.0f64.powi(-10);
    assert_close(Float::exp_m1(x), 0.0009770394924165351);
}
#[test]
fn ln_1p_val() {
    assert_close(Float::ln_1p(0.5f64), 0.4054651081081644);
    // At x = 2^-10 the direct form loses ten bits to cancellation; this one keeps them.
    let x = 2.0f64.powi(-10);
    assert_close(Float::ln_1p(x), 0.0009760859730554589);
}
#[test]
fn sinh_val() {
    assert_close(Float::sinh(0.5f64), 0.5210953054937474);
    assert_close(Float::sinh(-0.5f64), -0.5210953054937474);
}
#[test]
fn cosh_val() {
    assert_close(Float::cosh(0.5f64), 1.1276259652063807);
    assert_close(Float::cosh(-0.5f64), 1.1276259652063807);
}
#[test]
fn tanh_val() {
    assert_close(Float::tanh(0.5f64), 0.46211715726000974);
    assert_close(Float::tanh(-0.5f64), -0.46211715726000974);
}
#[test]
fn asinh_val() {
    assert_close(Float::asinh(0.5f64), 0.48121182505960347);
    assert_close(Float::asinh(-0.5f64), -0.48121182505960347);
}
#[test]
fn acosh_val() {
    assert_eq!(Float::acosh(1.0f64), 0.0);
    assert_close(Float::acosh(2.0f64), 1.3169578969248168);
    assert!(Float::acosh(0.5f64).is_nan());
}
#[test]
fn atanh_val() {
    assert_close(Float::atanh(0.5f64), 0.5493061443340549);
    assert_close(Float::atanh(-0.5f64), -0.5493061443340549);
}
#[test]
fn copysign_pos() {
    assert_eq!(Float::copysign(-3.5f64, 2.0), 3.5);
    assert_eq!(Float::copysign(3.5f64, 0.0), 3.5);
}
#[test]
fn copysign_neg() {
    assert_eq!(Float::copysign(3.5f64, -2.0), -3.5);
    assert_eq!(Float::copysign(3.5f64, -0.0), -3.5);
}
#[test]
fn copysign_nan() {
    assert!(Float::copysign(f64::NAN, 1.0).is_nan());
    assert!(!Float::copysign(f64::NAN, -1.0).is_sign_positive());
}
#[test]
fn integer_decode_normal() {
    let (mantissa, exponent, sign) = f64::integer_decode(2.0f64);
    assert_eq!(mantissa, 4503599627370496);
    assert_eq!(exponent, -51);
    assert_eq!(sign, 1);
}
#[test]
fn integer_decode_zero() {
    let (mantissa, exponent, sign) = f64::integer_decode(0.0f64);
    assert_eq!(mantissa, 0);
    assert_eq!(exponent, -1075);
    assert_eq!(sign, 1);
}
#[test]
fn integer_decode_subnormal() {
    let subnormal = f64::MIN_POSITIVE / 2.0;
    let (mantissa, exponent, sign) = f64::integer_decode(subnormal);
    assert_eq!(mantissa, 4503599627370496);
    assert_eq!(exponent, -1075);
    assert_eq!(sign, 1);
}
#[test]
fn integer_decode_reconstructs_the_value() {
    // `sign * mantissa * 2^exponent` is the documented inverse. The operands cover both signs, odd
    // significands, both ends of the finite range and the smallest subnormal. The power of two is
    // applied in two halves because `2^exponent` alone underflows for the smallest values.
    for x in [
        1.5f64,
        -0.1,
        3.75,
        -1000.25,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        -f64::from_bits(12345),
    ] {
        let (mantissa, exponent, sign) = Float::integer_decode(x);
        let half = exponent as i32 / 2;
        let rest = exponent as i32 - half;
        let rebuilt = sign as f64 * mantissa as f64 * 2.0f64.powi(half) * 2.0f64.powi(rest);
        assert_eq!(rebuilt, x);
    }
    // The sign of a negative zero is carried by the sign component alone.
    assert_eq!(Float::integer_decode(-0.0f64), (0, -1075, -1));
}
#[test]
fn powi_sees_every_bit_of_the_exponent() {
    assert_eq!(Float::powi(-1.0f64, i32::MAX), -1.0);
    assert_eq!(Float::powi(-1.0f64, i32::MIN), 1.0);
}
