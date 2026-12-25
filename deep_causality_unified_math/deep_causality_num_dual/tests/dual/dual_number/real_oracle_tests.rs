/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `Real for Dual` against sources that share no code with it: 700-digit mpmath values, central
//! differences in `Float106`, the scalar's own functions, inverse pairs and scaling laws.

use core::f64::consts::{FRAC_PI_2, SQRT_2};
use deep_causality_algebra::{Real, Scalar};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_num_dual::Dual;

type D1 = Dual<f64>;
type D2 = Dual<Dual<f64>>;

/// Relative agreement; `tol` is a multiple of the rounding error of the f64 operations involved.
fn assert_rel(got: f64, want: f64, tol: f64, what: &str) {
    assert!(
        (got - want).abs() <= tol * want.abs(),
        "{what}: got {got:e}, want {want:e}"
    );
}

fn lift<T: FromPrimitive>(x: f64) -> T {
    T::from_f64(x).expect("every scalar here represents a finite f64")
}

/// Name, function, x, f(x), f'(x), f''(x).
type UnaryCase = (&'static str, fn(D2) -> D2, f64, f64, f64, f64);

/// Every analytic function, its first and its second derivative, at ordinary points, at both ends
/// of the exponent range and next to the domain ends.
///
/// The expected values are the closed forms evaluated by mpmath at 700 digits on the exact f64
/// argument and rounded once to f64. The two seeds are distinct and neither is 0 or 1:
/// `f((x + sε) + tε') = f + s·f'·ε + t·f'·ε' + s·t·f''·εε'`.
#[test]
#[rustfmt::skip]
fn test_elementary_functions_match_mpmath_to_second_order() {
    const S: f64 = 2.5;
    const T: f64 = -0.75;
    // 45 ulp: up to ten roundings per component, amplified by the products of the chain rule.
    const TOL: f64 = 1e-14;
    let cases: [UnaryCase; 60] = [
        ("sqrt", Real::sqrt, 0.3, 0.5477225575051661, 0.9128709291752769, -1.5214515486254616),
        ("sqrt", Real::sqrt, 2.0, SQRT_2, 0.3535533905932738, -0.08838834764831845),
        ("sqrt", Real::sqrt, 1e-100, 1e-50, 5e49, -2.5e149),
        ("sqrt", Real::sqrt, 1e100, 1e50, 5e-51, -2.5e-151),
        ("cbrt", Real::cbrt, 0.3, 0.6694329500821695, 0.7438143889801884, -1.6529208644004187),
        ("cbrt", Real::cbrt, -2.0, -1.2599210498948732, 0.20998684164914552, 0.06999561388304851),
        ("cbrt", Real::cbrt, 1e-60, 1e-20, 3.3333333333333336e39, -2.2222222222222225e99),
        ("cbrt", Real::cbrt, -1e100, -2.1544346900318838e33, 7.1814489667729456e-68, 4.787632644515297e-168),
        ("exp", Real::exp, 0.7, 2.0137527074704766, 2.0137527074704766, 2.0137527074704766),
        ("exp", Real::exp, -3.25, 0.03877420783172201, 0.03877420783172201, 0.03877420783172201),
        ("exp", Real::exp, 300.0, 1.9424263952412558e130, 1.9424263952412558e130, 1.9424263952412558e130),
        ("exp", Real::exp, -300.0, 5.148200222412013e-131, 5.148200222412013e-131, 5.148200222412013e-131),
        ("ln", Real::ln, 0.3, -1.2039728043259361, 3.3333333333333335, -11.111111111111112),
        ("ln", Real::ln, 5.5, 1.7047480922384253, 0.18181818181818182, -0.03305785123966942),
        ("ln", Real::ln, 1e-100, -230.25850929940458, 1e100, -1e200),
        ("ln", Real::ln, 1e100, 230.25850929940458, 1e-100, -1e-200),
        ("log2", Real::log2, 0.3, -1.7369655941662063, 4.8089834696298785, -16.02994489876626),
        ("log2", Real::log2, 5.5, 2.4594316186372973, 0.2623081892525388, -0.04769239804591614),
        ("log2", Real::log2, 1e-100, -332.19280948873626, 1.4426950408889634e100, -1.4426950408889633e200),
        ("log2", Real::log2, 1e100, 332.19280948873626, 1.4426950408889633e-100, -1.4426950408889635e-200),
        ("log10", Real::log10, 0.3, -0.5228787452803376, 1.4476482730108395, -4.825494243369465),
        ("log10", Real::log10, 5.5, 0.7403626894942439, 0.07896263307331851, -0.014356842376967003),
        ("log10", Real::log10, 1e-100, -100.0, 4.3429448190325183e99, -4.342944819032518e199),
        ("log10", Real::log10, 1e100, 100.0, 4.342944819032518e-101, -4.342944819032518e-201),
        ("sin", Real::sin, 0.7, 0.644217687237691, 0.7648421872844885, -0.644217687237691),
        ("sin", Real::sin, -2.5, -0.5984721441039565, -0.8011436155469337, 0.5984721441039565),
        ("sin", Real::sin, 1e-05, 9.999999999833334e-06, 0.99999999995, -9.999999999833334e-06),
        ("sin", Real::sin, 1000000.0, -0.34999350217129294, 0.9367521275331447, 0.34999350217129294),
        ("cos", Real::cos, 0.7, 0.7648421872844885, -0.644217687237691, -0.7648421872844885),
        ("cos", Real::cos, -2.5, -0.8011436155469337, 0.5984721441039565, 0.8011436155469337),
        ("cos", Real::cos, 4.0, -0.6536436208636119, 0.7568024953079282, 0.6536436208636119),
        ("cos", Real::cos, 1000000.0, 0.9367521275331447, 0.34999350217129294, -0.9367521275331447),
        ("tan", Real::tan, 0.7, 0.8422883804630794, 1.7094497158631172, 2.8796992653148323),
        ("tan", Real::tan, -2.5, 0.7470222972386603, 1.5580423125717253, 2.32778469506473),
        ("tan", Real::tan, 1.57, 1255.7655915007897, 1576948.220797328, 3960554630.511349),
        ("tan", Real::tan, 1000000.0, -0.373624453987599, 1.1395952326175316, -0.8515612931071922),
        ("asin", Real::asin, 0.3, 0.3046926540153975, 1.0482848367219182, 0.3455884077105225),
        ("asin", Real::asin, -0.8, -0.9272952180016123, 1.6666666666666667, -3.703703703703705),
        ("asin", Real::asin, 0.9999999999990905, 1.5707949780957442, 741455.2001896339, 4.0761930704155674e17),
        ("asin", Real::asin, -0.9999999999999991, -1.570796284648048, 23726566.406062894, -1.3356869453140766e22),
        ("acos", Real::acos, 0.3, 1.2661036727794992, -1.0482848367219182, -0.3455884077105225),
        ("acos", Real::acos, -0.8, 2.498091544796509, -1.6666666666666667, 3.703703703703705),
        ("acos", Real::acos, 0.9999999999990905, 1.3486991523487112e-06, -741455.2001896339, -4.0761930704155674e17),
        ("acos", Real::acos, -0.9999999999999991, 3.141592611442945, -23726566.406062894, 1.3356869453140766e22),
        ("atan", Real::atan, 0.3, 0.2914567944778671, 0.9174311926605505, -0.5050079959599361),
        ("atan", Real::atan, -2.5, -1.1902899496825317, 0.13793103448275862, 0.09512485136741974),
        ("atan", Real::atan, 1e-05, 9.999999999666668e-06, 0.9999999999, -1.9999999996e-05),
        ("atan", Real::atan, 1e100, FRAC_PI_2, 1e-200, -2e-300),
        ("sinh", Real::sinh, 0.7, 0.7585837018395335, 1.255169005630943, 0.7585837018395335),
        ("sinh", Real::sinh, -2.5, -6.0502044810397875, 6.132289479663686, -6.0502044810397875),
        ("sinh", Real::sinh, 1e-05, 1.0000000000166668e-05, 1.00000000005, 1.0000000000166668e-05),
        ("sinh", Real::sinh, 300.0, 9.712131976206279e129, 9.712131976206279e129, 9.712131976206279e129),
        ("cosh", Real::cosh, 0.7, 1.255169005630943, 0.7585837018395335, 1.255169005630943),
        ("cosh", Real::cosh, -2.5, 6.132289479663686, -6.0502044810397875, 6.132289479663686),
        ("cosh", Real::cosh, 1e-05, 1.00000000005, 1.0000000000166668e-05, 1.00000000005),
        ("cosh", Real::cosh, 300.0, 9.712131976206279e129, 9.712131976206279e129, 9.712131976206279e129),
        ("tanh", Real::tanh, 0.7, 0.6043677771171635, 0.6347395899824586, -0.7672323100919165),
        ("tanh", Real::tanh, -2.5, -0.9866142981514303, 0.02659222668316062, 0.0524725421305805),
        ("tanh", Real::tanh, 20.0, 1.0, 1.6993417021166355e-17, -3.398683404233271e-17),
        ("tanh", Real::tanh, -300.0, -1.0, 1.0601586212017243e-260, 2.1203172424034486e-260),
    ];
    for (name, f, x, value, first, second) in cases {
        let y = f(Dual::new(Dual::new(x, S), Dual::new(T, 0.0)));
        let at = |part: &str| format!("{name}({x:e}) {part}");
        assert_rel(y.value().value(), value, TOL, &at("value"));
        assert_rel(y.value().derivative(), S * first, TOL, &at("inner first"));
        assert_rel(y.derivative().value(), T * first, TOL, &at("outer first"));
        assert_rel(y.derivative().derivative(), S * T * second, TOL, &at("second"));
    }
}

// --- The value channel -------------------------------------------------------------------------

/// The real part of `f(a + bε)` is `f(a)`: lifting a scalar to a dual changes no value.
fn assert_value_channel_is_the_scalar_function<T: Scalar + core::fmt::Debug>(scalar: &str) {
    let same = |got: Dual<T>, want: T, what: &str, at: (f64, f64)| {
        assert!(
            got.value() == want || (got.value().is_nan() && want.is_nan()),
            "{scalar} {what} at {at:?}: got {:?}, want {want:?}",
            got.value()
        );
    };
    for x in [-1e6, -27.0, -2.0, -0.75, 0.0, 0.3, 1.0, 1.7, 8.0, 1000.0] {
        let r: T = lift(x);
        let d = Dual::new(r, lift(1.5));
        for (what, got, want) in [
            ("sqrt", d.sqrt(), r.sqrt()),
            ("cbrt", d.cbrt(), r.cbrt()),
            ("abs", d.abs(), r.abs()),
            ("exp", d.exp(), r.exp()),
            ("ln", d.ln(), r.ln()),
            ("log2", d.log2(), r.log2()),
            ("log10", d.log10(), r.log10()),
            ("sin", d.sin(), r.sin()),
            ("cos", d.cos(), r.cos()),
            ("tan", d.tan(), r.tan()),
            ("asin", d.asin(), r.asin()),
            ("acos", d.acos(), r.acos()),
            ("atan", d.atan(), r.atan()),
            ("sinh", d.sinh(), r.sinh()),
            ("cosh", d.cosh(), r.cosh()),
            ("tanh", d.tanh(), r.tanh()),
        ] {
            same(got, want, what, (x, 0.0));
        }
        for y in [-3.0, -2.0, -0.5, 0.0, 0.5, 1.0, 2.0, 3.0, 10.0] {
            let s: T = lift(y);
            let e = Dual::new(s, lift(-0.5));
            same(d.powf(e), r.powf(s), "powf", (x, y));
            same(d.log(e), r.log(s), "log", (x, y));
            same(d.atan2(e), r.atan2(s), "atan2", (x, y));
            same(d / e, r / s, "div", (x, y));
        }
    }
}

#[test]
fn test_the_value_channel_is_the_scalar_function() {
    assert_value_channel_is_the_scalar_function::<f32>("f32");
    assert_value_channel_is_the_scalar_function::<f64>("f64");
    assert_value_channel_is_the_scalar_function::<BFloat16>("BFloat16");
    assert_value_channel_is_the_scalar_function::<Float106>("Float106");
}

// --- Functions of two arguments ----------------------------------------------------------------

fn mul<T: Scalar>(a: T, b: T) -> T {
    a * b
}
fn div<T: Scalar>(a: T, b: T) -> T {
    a / b
}

/// Name, the function on duals, the same function on `Float106`, and the points to test.
type BinaryCase<'a> = (
    &'static str,
    fn(D1, D1) -> D1,
    fn(Float106, Float106) -> Float106,
    &'a [(f64, f64)],
);

/// The ε channel of `f(a + ȧε, b + ḃε)` is `d/dt f(a + tȧ, b + tḃ)` at `t = 0`. The oracle is the
/// central difference of `f` in `Float106` with `h = 1e-9`: its truncation error is of order
/// `h² = 1e-18` and its rounding error of order `1e-30/h`, both below f64 resolution.
#[test]
fn test_two_argument_functions_match_a_float106_central_difference() {
    let cases: [BinaryCase; 5] = [
        ("mul", mul, mul, &[(2.0, 5.0), (-0.3, 7.5)]),
        (
            "div",
            div,
            div,
            &[(2.0, 5.0), (-0.3, 7.5), (4.0, -0.7), (-1.1, -3.0)],
        ),
        (
            "powf",
            Real::powf,
            Real::powf,
            &[(2.0, 3.0), (2.0, -1.5), (0.3, 2.7), (1.0, 4.0), (5.5, 0.0)],
        ),
        (
            "log",
            Real::log,
            Real::log,
            &[(8.0, 2.0), (0.3, 10.0), (5.5, 0.4), (1.0, 3.0)],
        ),
        (
            "atan2",
            Real::atan2,
            Real::atan2,
            // The four quadrants off the diagonal, the diagonal, and three half-axes. The fourth
            // is the branch cut.
            &[
                (3.0, 4.0),
                (3.0, -4.0),
                (-3.0, 4.0),
                (-3.0, -4.0),
                (5.0, 2.0),
                (-5.0, -2.0),
                (1.5, -1.5),
                (0.0, 2.0),
                (2.0, 0.0),
                (-2.0, 0.0),
            ],
        ),
    ];
    let h = Float106::from(1e-9);
    for (name, on_dual, on_f106, points) in cases {
        for &(a, b) in points {
            for (da, db) in [(2.0, -0.5), (-0.75, 3.0), (1.25, 0.0), (0.0, 1.25)] {
                let got = on_dual(Dual::new(a, da), Dual::new(b, db)).derivative();
                let at = |t: Float106| {
                    on_f106(
                        Float106::from(a) + t * Float106::from(da),
                        Float106::from(b) + t * Float106::from(db),
                    )
                };
                let want: f64 = ((at(h) - at(-h)) / (h + h)).hi();
                assert!(
                    (got - want).abs() <= 1e-14 * (1.0 + want.abs()),
                    "{name}({a}, {b}) along ({da}, {db}): got {got}, want {want}"
                );
            }
        }
    }
}

/// Dividing by a dual whose real part is far from 1 is as accurate as dividing by one near it:
/// `(s·a)/(s·b) = a/b`, exactly, for a power of two `s`.
#[test]
fn test_division_is_invariant_under_a_common_scale() {
    let (a, b) = (Dual::new(7.0_f64, 5.0), Dual::new(2.0, 3.0));
    assert_eq!(a / b, Dual::new(3.5, -2.75)); // (5·2 − 7·3)/2²
    for exponent in [-1000, -600, 600, 1000] {
        let s = 2.0_f64.powi(exponent);
        assert_eq!((a * s) / (b * s), a / b, "s = 2^{exponent}");
    }
    let (a, b) = (Dual::new(7.0_f32, 5.0), Dual::new(2.0, 3.0));
    for exponent in [-100, -70, 70, 100] {
        let s = 2.0_f32.powi(exponent);
        assert_eq!((a * s) / (b * s), a / b, "f32, s = 2^{exponent}");
    }
}

/// `2^k`, also in the subnormal range, where `powi(k)` is the reciprocal of an infinity.
fn p(k: i32) -> f64 {
    2.0_f64.powi(k / 2) * 2.0_f64.powi(k - k / 2)
}

/// `a/(c + dε)` has the slope `−a·d/c²`, which can be representable where `a/c` is not.
#[test]
fn test_division_where_the_quotient_leaves_the_range() {
    let y = Dual::constant(p(-1000)) / Dual::new(p(300), p(1000));
    assert_eq!(y, Dual::new(0.0, -p(-600)), "a/c is zero");
    // 1 + 2^-40 loses its last digit in the subnormal quotient.
    let a = p(-1000) * (1.0 + p(-40));
    let y = Dual::constant(a) / Dual::new(p(60), p(600));
    assert_eq!(y, Dual::new(p(-1060), -a * p(480)), "a/c is subnormal");
    let y = Dual::constant(p(1000)) / Dual::new(p(-100), p(-300));
    assert_eq!(y, Dual::new(f64::INFINITY, -p(900)), "a/c overflows");
    let y = Dual::new(p(1000), 3.0) / Dual::constant(p(-100));
    assert_eq!(
        y,
        Dual::new(f64::INFINITY, 3.0 * p(100)),
        "constant divisor"
    );
    // A zero operand is not a range error, also where d/c overflows.
    let y = Dual::new(0.0, 1.0) / Dual::new(p(-600), p(600));
    assert_eq!(y, Dual::new(0.0, p(600)), "zero dividend");
    let y = Dual::new(1.0, 1.0) / Dual::new(0.0, 1.0);
    assert_eq!(y, Dual::new(f64::INFINITY, f64::NEG_INFINITY));
}

/// Both terms of the slope overflow in the first two quotients, and `d/c` does in the last one.
#[test]
fn test_division_where_the_terms_of_the_slope_overflow() {
    // (a + aε)/(c + cε) = a/c, a constant.
    let y = Dual::new(p(1000), p(1000)) / Dual::new(p(-1000), p(-1000));
    assert_eq!(y, Dual::new(f64::INFINITY, 0.0), "equal logarithmic slopes");
    // (b − a·d/c)/c with b = 2^500 + 2^450 and a·d/c = 2^500.
    let y = Dual::new(p(1000), p(500) + p(450)) / Dual::new(p(-570), p(-1070));
    assert_eq!(y, Dual::new(f64::INFINITY, p(1020)), "partial cancellation");
    // −a·d/c² = −2^-1074 · 2^1000 · 2^80.
    let y = Dual::constant(p(-1074)) / Dual::new(p(-40), p(1000));
    assert_eq!(y, Dual::new(p(-1034), -p(6)), "subnormal quotient");
}

/// The slopes of `(a + aε)/(c + cε) = a/c`, of `x³` and of `x⁴`, at the ends of the range of the scalar.
fn check_slopes_at_the_ends_of_the_range<T>(exponent: i32)
where
    T: Real + FromPrimitive + core::ops::Div<Output = T> + core::fmt::Debug,
{
    let (big, small): (T, T) = (lift(2f64.powi(exponent)), lift(2f64.powi(-exponent)));
    let y = Dual::new(big, big) / Dual::new(small, small);
    assert!(y.value().is_infinite());
    assert_eq!(y.derivative(), T::zero(), "2^{exponent}");
    // The slope 3·x²·dx with dx = 1/x is 3x, where x² underflows.
    let y = Dual::new(small, big).powf(Dual::constant(lift(3.0)));
    let want: T = lift(3.0 * 2f64.powi(-exponent));
    let error = (y.derivative() - want).abs();
    let tol = want * T::epsilon() * lift(1024.0);
    assert!(error <= tol, "{:?}, want {want:?}", y.derivative());
    // The slope 4·x³·dx at a negative x is −4·|x|³·dx, where x³ underflows.
    let base: T = lift(-(2f64.powi(-3 * exponent / 5)));
    let y = Dual::new(base, big).powf(Dual::constant(lift(4.0)));
    let want: T = lift(4.0 * 2f64.powi(-4 * exponent / 5));
    let error = (y.derivative() + want).abs();
    let tol = want * T::epsilon() * lift(1024.0);
    assert!(error <= tol, "{:?}, want -{want:?}", y.derivative());
}

#[test]
fn test_slopes_at_the_ends_of_the_range_of_every_scalar() {
    check_slopes_at_the_ends_of_the_range::<BFloat16>(100);
    check_slopes_at_the_ends_of_the_range::<f32>(100);
    check_slopes_at_the_ends_of_the_range::<f64>(1000);
    check_slopes_at_the_ends_of_the_range::<Float106>(900);
}

/// The value of a nested dual decides whether it is in range: with `u(t) = a + bt`,
/// `v(t) = c + dt` and `u/v` below the range, the mixed derivative is the one in range.
#[test]
fn test_nested_division_where_the_value_leaves_the_range() {
    // a/(c + d·ε₁ + e·ε₂): ε₁ slope −a·d/c², ε₂ slope −a·e/c², ε₁ε₂ slope 2a·d·e/c³.
    let (a, c, d, e) = (p(-1000), p(300), p(1000), p(700));
    let y = Dual::constant(Dual::constant(a)) / Dual::new(Dual::new(c, e), Dual::constant(d));
    assert_eq!(y.value(), Dual::new(0.0, -p(-900)));
    assert_eq!(y.derivative().value(), -p(-600));
    assert_eq!(y.derivative().derivative(), p(-199));
}

/// The value underflows and its inner slope does not: `n·xⁿ⁻¹·dx` is still formed in range.
#[test]
fn test_nested_powf_where_the_power_leaves_the_range() {
    // d/dx x³ at 2^-600 is 3·2^-1200, times an outer seed of 2^500. The inner seed is 2^400.
    let x = Dual::new(Dual::new(p(-600), p(400)), Dual::constant(p(500)));
    let y = x.powf(Dual::constant(Dual::constant(3.0)));
    assert_rel(y.derivative().value(), 3.0 * p(-700), 1e-12, "slope");
    assert_rel(
        y.derivative().derivative(),
        6.0 * p(300),
        1e-12,
        "curvature",
    );
}

/// `x/x = 1` is constant, exactly: the two terms of the slope cancel before the last division.
#[test]
fn test_a_dual_divided_by_itself_is_the_constant_one() {
    for i in 1..200 {
        let x = Dual::new(f64::from(i) / 7.0, 1.0 / f64::from(i));
        assert_eq!(x / x, Dual::new(1.0, 0.0), "{x:?}");
    }
}

/// An angle does not depend on the length of the vector: `atan2(s·y, s·x) = atan2(y, x)`.
#[test]
fn test_atan2_is_invariant_under_a_common_scale() {
    for (y, x) in [
        (Dual::new(3.0_f64, 2.0), Dual::new(4.0, 5.0)),
        (Dual::new(-4.0, 2.0), Dual::new(3.0, 5.0)),
    ] {
        for exponent in [-1000, -600, 600, 1000] {
            let s = 2.0_f64.powi(exponent);
            assert_eq!((y * s).atan2(x * s), y.atan2(x), "s = 2^{exponent}");
        }
    }
    // d/dt atan2(3 + 2t, 4 + 5t) = (4·2 − 3·5)/25
    let r = Dual::new(3.0_f64, 2.0).atan2(Dual::new(4.0, 5.0));
    assert_rel(r.derivative(), -0.28, 1e-15, "atan2 at (3, 4)");
}

// --- powf --------------------------------------------------------------------------------------

/// An integer power is a polynomial or its reciprocal, so it is differentiable at a negative base,
/// and at zero for a non-negative exponent. Expected: `n·xⁿ⁻¹` and `n(n−1)·xⁿ⁻²` by hand.
#[test]
fn test_powf_with_a_constant_exponent_at_negative_and_zero_base() {
    for (x, n, value, first, second) in [
        (-2.0_f64, 3.0_f64, -8.0, 12.0, -12.0),
        (-2.0, 2.0, 4.0, -4.0, 2.0),
        (-2.0, 1.0, -2.0, 1.0, 0.0),
        (-2.0, 0.0, 1.0, 0.0, 0.0),
        (-2.0, -1.0, -0.5, -0.25, -0.25),
        (-2.0, -2.0, 0.25, 0.25, 0.375),
        (0.0, 3.0, 0.0, 0.0, 0.0),
        (0.0, 2.0, 0.0, 0.0, 2.0),
        (0.0, 1.0, 0.0, 1.0, 0.0),
        (0.0, 0.0, 1.0, 0.0, 0.0),
    ] {
        let y = Dual::variable(Dual::variable(x)).powf(Dual::constant(Dual::constant(n)));
        assert_eq!(y.value().value(), value, "{x}^{n}");
        assert_eq!(y.value().derivative(), first, "d/dx x^{n} at {x}");
        assert_eq!(y.derivative().value(), first, "d/dx x^{n} at {x}");
        assert_eq!(y.derivative().derivative(), second, "d²/dx² x^{n} at {x}");
    }
}

/// Where the slope is unbounded the ε channel is the infinity with the sign of the slope from the
/// right.
#[test]
fn test_powf_at_a_zero_base_with_an_unbounded_slope() {
    let root = Dual::variable(0.0_f64).powf(Dual::constant(0.5));
    assert_eq!(root, Dual::new(0.0, f64::INFINITY));
    let reciprocal = Dual::variable(0.0_f64).powf(Dual::constant(-1.0));
    assert_eq!(reciprocal, Dual::new(f64::INFINITY, f64::NEG_INFINITY));
}

/// `d/dn xⁿ = xⁿ·ln x`. It is 0 at `x = 0` for `n > 0`, where `0ⁿ` is constant in `n`, and
/// undefined at a negative base, where `xⁿ` is real only at isolated `n`.
#[test]
fn test_powf_with_a_varying_exponent_at_zero_and_negative_base() {
    let at_zero = Dual::constant(0.0_f64).powf(Dual::variable(2.0));
    assert_eq!(at_zero, Dual::new(0.0, 0.0));
    let at_infinity = Dual::constant(f64::INFINITY).powf(Dual::variable(-2.0));
    assert_eq!(at_infinity, Dual::new(0.0, 0.0));
    // The base is constant, so its unbounded partial at x = 0 does not enter.
    let root = Dual::constant(0.0_f64).powf(Dual::variable(0.5));
    assert_eq!(root, Dual::new(0.0, 0.0));

    let at_negative = Dual::constant(-2.0_f64).powf(Dual::variable(2.0));
    assert_eq!(at_negative.value(), 4.0);
    assert!(at_negative.derivative().is_nan());
}

/// `n·xⁿ⁻¹·dx` where `xⁿ⁻¹` overflows or underflows and the product does not.
#[test]
fn test_powf_where_the_power_of_the_slope_leaves_the_range() {
    // xˣ → 1 and n/x = 1.
    let x = p(-1063);
    let y = Dual::variable(x).powf(Dual::constant(x));
    assert_rel(y.value(), 1.0, 1e-15, "xˣ");
    assert_rel(y.derivative(), 1.0, 1e-15, "slope at a tiny base");
    let y = Dual::new(x, x).powf(Dual::constant(0.03125));
    let want = 0.03125 * 2.0_f64.powf(-1063.0 / 32.0);
    assert_rel(y.derivative(), want, 1e-13, "tiny base and seed");
    // (2^1000)^(-1/8) = 2^-125, and the slope is -1/8 · 2^-1125 · 2^300.
    let y = Dual::new(2.0_f64.powi(1000), 2.0_f64.powi(300)).powf(Dual::constant(-0.125));
    assert_rel(
        y.derivative(),
        -(2.0_f64.powi(-828)),
        1e-14,
        "slope at a huge base",
    );
    let y = Dual::new(2.0_f64.powi(1000), 2.0_f64.powi(-20)).powf(Dual::constant(-0.125));
    assert_eq!(y.derivative(), 0.0, "2^-1148 is below the range");
    // At an infinite base √x is flat.
    let y = Dual::variable(f64::INFINITY).powf(Dual::constant(0.5));
    assert_eq!(y, Dual::new(f64::INFINITY, 0.0));
}

/// An integer power of a negative base has the slope of the positive one up to the sign of
/// `xⁿ⁻¹`, also where `xⁿ⁻¹` underflows: `n·xⁿ⁻¹·dx` with `x = −2^-600` and `dx = 2^1000`.
#[test]
fn test_powf_at_a_negative_base_where_the_power_of_the_slope_underflows() {
    for (n, want) in [(3.0, 3.0 * p(-200)), (4.0, -4.0 * p(-800))] {
        let y = Dual::new(-p(-600), p(1000)).powf(Dual::constant(n));
        assert_rel(y.derivative(), want, 1e-14, &format!("n = {n}"));
    }
    // d/dx x³ = 3x² and d²/dx² x³ = 6x at x = −2^-600, with seeds of 2^400 and 2^500.
    let x = Dual::new(Dual::new(-p(-600), p(400)), Dual::constant(p(500)));
    let y = x.powf(Dual::constant(Dual::constant(3.0)));
    assert_rel(y.derivative().value(), 3.0 * p(-700), 1e-12, "slope");
    assert_rel(y.derivative().derivative(), -6.0 * p(300), 1e-12, "second");
    // The power overflows instead: x⁻³ at x = −2^-300, with the slope −3·x⁻⁴·dx.
    let y = Dual::new(-p(-300), p(-1000)).powf(Dual::constant(-3.0));
    assert_rel(y.derivative(), -3.0 * p(200), 1e-12, "overflow");
}

/// Slopes in range whose partial products are not. Expected: mpmath at 400 bits, on the f64 inputs.
#[test]
fn test_powf_slope_does_not_depend_on_the_order_of_its_factors() {
    // x, dx, n, dn, slope
    for (x, dx, n, dn, want) in [
        (1e-310_f64, 1e-14, 0.01, 0.0, 7.943282347242837e290),
        (1e-200, 1e300, 2.7, 0.0, 2.6999999999997794e-40),
        (1.0000001, 1e-20, 7000000000.0, 0.0, 7.099378092283943e293),
        (0.3, 1e100, 610.0, 0.0, 2.2499556587293778e-216),
        (5e-324, 1e-10, 1e-06, 0.0, 2.0225163303014248e307),
        (1e300, 0.0, 1.02, 1e-10, 6.907755278982222e298),
        (1e-200, 0.0, 1.6, 1e200, -4.605170185987903e-118),
    ] {
        let y = Dual::new(x, dx).powf(Dual::new(n, dn));
        assert_rel(y.derivative(), want, 1e-12, &format!("{x:e}^{n:e}"));
    }
}

/// `xⁿ·ln x·dn` where `xⁿ` underflows: `2^-1088 · (−1024 ln 2) · 2^20`, a subnormal number.
#[test]
fn test_powf_with_a_varying_exponent_where_the_value_underflows() {
    let x = p(-1024);
    let y = Dual::constant(x).powf(Dual::new(1.0625, 2.0_f64.powi(20)));
    assert_eq!(y.value(), 0.0);
    let quanta = y.derivative() / 5e-324;
    let want = -1024.0 * core::f64::consts::LN_2 * 64.0;
    assert!((quanta - want).abs() <= 2.0, "{quanta}, want {want}");
}

// --- Laws --------------------------------------------------------------------------------------

/// `g(f(x)) = x` differentiates to `g'(f(x))·f'(x) = 1`, so the seed comes back unchanged.
#[test]
fn test_inverse_pairs_return_the_value_and_the_seed() {
    const SEED: f64 = -1.75;
    type Unary = fn(D1) -> D1;
    let cube: Unary = |x| x.powf(Dual::constant(3.0));
    let cases: [(&str, Unary, Unary, &[f64]); 8] = [
        ("ln∘exp", Real::exp, Real::ln, &[-300.0, -1.5, 0.7, 300.0]),
        ("exp∘ln", Real::ln, Real::exp, &[0.01, 0.9, 3.0, 50.0]),
        ("asin∘sin", Real::sin, Real::asin, &[-1.2, -0.3, 0.8, 1.3]),
        ("acos∘cos", Real::cos, Real::acos, &[0.3, 1.1, 2.0, 2.9]),
        ("atan∘tan", Real::tan, Real::atan, &[-1.4, -0.3, 0.8, 1.5]),
        ("cbrt∘cube", cube, Real::cbrt, &[-40.0, -0.2, 0.6, 1e30]),
        (
            "sqrt∘square",
            |x| x * x,
            Real::sqrt,
            &[1e-100, 0.4, 7.0, 1e100],
        ),
        ("abs∘neg", |x| -x, Real::abs, &[0.5, 3.0]),
    ];
    for (name, f, g, points) in cases {
        for &x in points {
            let y = g(f(Dual::new(x, SEED)));
            assert_rel(y.value(), x, 1e-13, name);
            assert_rel(y.derivative(), SEED, 1e-13, name);
        }
    }
}

/// `log_b x` through a varying base: `log_b(b^k) = k` for every `b`, so its derivative in `b` is 0.
#[test]
fn test_log_of_a_power_of_a_varying_base_is_constant() {
    for base in [0.5_f64, 2.0, 10.0] {
        let b = Dual::new(base, 3.0);
        let y = (b * b * b).log(b);
        assert_rel(y.value(), 3.0, 1e-15, "log_b(b³)");
        // The two cancelling terms are 3·ḃ/(b·ln b), at most 26 here.
        assert!(y.derivative().abs() < 1e-13, "{}", y.derivative());
    }
}

// --- Domain ends -------------------------------------------------------------------------------

/// At a domain end the slope is unbounded and the ε channel is the infinity with its sign.
#[test]
fn test_slopes_at_the_domain_ends_are_signed_infinities() {
    const INF: f64 = f64::INFINITY;

    let two = Dual::constant(2.0);
    for (name, got, want) in [
        ("ln 0", Dual::variable(0.0).ln(), Dual::new(-INF, INF)),
        ("log2 0", Dual::variable(0.0).log2(), Dual::new(-INF, INF)),
        ("log10 0", Dual::variable(0.0).log10(), Dual::new(-INF, INF)),
        (
            "log_2 0",
            Dual::variable(0.0).log(two),
            Dual::new(-INF, INF),
        ),
        (
            "asin 1",
            Dual::variable(1.0).asin(),
            Dual::new(FRAC_PI_2, INF),
        ),
        (
            "asin -1",
            Dual::variable(-1.0).asin(),
            Dual::new(-FRAC_PI_2, INF),
        ),
        ("acos 1", Dual::variable(1.0).acos(), Dual::new(0.0, -INF)),
    ] {
        assert_eq!(got, want, "{name}");
    }
}

/// Outside the domain both channels are NaN: no slope is reported for a value that does not exist.
#[test]
fn test_both_channels_are_nan_outside_the_domain() {
    let beyond = 1.0 + f64::EPSILON;
    for (name, y) in [
        ("sqrt", Dual::variable(-1.0_f64).sqrt()),
        ("asin", Dual::variable(beyond).asin()),
        ("acos", Dual::variable(-beyond).acos()),
        ("powf", Dual::variable(-2.0).powf(Dual::constant(0.5))),
        ("log", Dual::variable(-2.0).log(Dual::constant(2.0))),
        ("ln", Dual::variable(-2.0).ln()),
        ("log2", Dual::variable(-2.0).log2()),
        ("log10", Dual::variable(-2.0).log10()),
    ] {
        assert!(y.value().is_nan(), "{name} value");
        assert!(y.derivative().is_nan(), "{name} derivative");
    }
}

/// A bounded function saturates: far out, where `eˣ` or `x²` overflows, both derivatives are 0
/// rather than the NaN of a quotient of infinities.
#[test]
fn test_saturated_functions_have_zero_derivatives() {
    for sign in [1.0, -1.0] {
        let seed = |x: f64| Dual::variable(Dual::variable(sign * x));
        for (name, y, limit) in [
            ("tanh", seed(1000.0).tanh(), 1.0),
            ("atan", seed(1e200).atan(), FRAC_PI_2),
        ] {
            assert_eq!(y.value().value(), sign * limit, "{name}");
            assert_eq!(y.value().derivative(), 0.0, "{name} first");
            assert_eq!(y.derivative().derivative(), 0.0, "{name} second");
        }
    }
}

/// The Taylor series tanh x = x − x³/3 + 2x⁵/15 − … gives the derivatives 0, 1, 0, −2 at zero.
#[test]
fn test_tanh_has_its_taylor_derivatives_at_zero() {
    let variable = |x: f64| {
        let first = Dual::variable(x);
        let second = Dual::new(first, Dual::constant(1.0));
        Dual::new(second, Dual::constant(Dual::constant(1.0)))
    };
    for zero in [0.0, -0.0] {
        let y = variable(zero).tanh();
        assert_eq!(y.value().value().value(), 0.0);
        assert_eq!(y.value().value().derivative(), 1.0);
        assert_eq!(y.value().derivative().derivative(), 0.0);
        assert_eq!(y.derivative().derivative().derivative(), -2.0);
    }
}
