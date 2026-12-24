/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Transcendental function tests for `Float106`.
//!
//! Expected values are external: computed with mpmath at 60 decimal places and split into the
//! exact `(hi, lo)` `f64` pair the type stores, so the whole 106-bit result is checked rather
//! than its leading word. Each argument is fed to mpmath as the `f64` the test constructs, not
//! as a decimal literal — `Float106::from(0.05)` holds the nearest `f64` to 0.05, and comparing
//! it against the decimal 0.05 measures that conversion rather than the function.
//!
//! Arguments given as a pair of words reach the function as that pair.

use deep_causality_num::{Float, Float106};

/// Relative error between a computed value and its reference, at full `Float106` precision.
fn rel_err(got: Float106, want: Float106) -> f64 {
    if want == Float106::from(0.0) {
        return f64::from(<Float106 as Float>::abs(got));
    }
    f64::from(<Float106 as Float>::abs(got - want) / <Float106 as Float>::abs(want))
}

/// Reference value from its exact two-word decomposition.
fn r(hi: f64, lo: f64) -> Float106 {
    Float106::from_raw(hi, lo)
}

fn d(x: f64) -> Float106 {
    Float106::from(x)
}

/// Relative tolerance of the comparisons below, about 80 units of `2^-106`. The composed identities
/// come within a factor of four of it; an answer correct to `f64` alone misses it by fifteen orders
/// of magnitude.
const TOL: f64 = 1e-30;

/// Relative tolerance of the tables over the whole domain, about 57 units of `2^-106`. The measured
/// worst case is 5e-31, at the exponentials of the largest arguments.
const WIDE_TOL: f64 = 7e-31;

type Word2 = (f64, f64);

/// Checks a function of one argument against `((x_hi, x_lo), (hi, lo))` rows.
fn check_wide(name: &str, f: impl Fn(Float106) -> Float106, table: &[(Word2, Word2)]) {
    for &((x_hi, x_lo), (hi, lo)) in table {
        let e = rel_err(f(r(x_hi, x_lo)), r(hi, lo));
        assert!(
            e <= WIDE_TOL,
            "{name}({x_hi:e} + {x_lo:e}): relative error {e:e} exceeds {WIDE_TOL:e}"
        );
    }
}

/// Checks a function of two arguments against `((x_hi, x_lo), (y_hi, y_lo), (hi, lo))` rows.
fn check_wide_pair(
    name: &str,
    f: impl Fn(Float106, Float106) -> Float106,
    table: &[(Word2, Word2, Word2)],
) {
    for &((x_hi, x_lo), (y_hi, y_lo), (hi, lo)) in table {
        let e = rel_err(f(r(x_hi, x_lo), r(y_hi, y_lo)), r(hi, lo));
        assert!(
            e <= WIDE_TOL,
            "{name}({x_hi:e}, {y_hi:e}): relative error {e:e} exceeds {WIDE_TOL:e}"
        );
    }
}

fn check(name: &str, f: impl Fn(Float106) -> Float106, table: &[(f64, f64, f64)]) {
    for &(x, hi, lo) in table {
        let got = f(d(x));
        let want = r(hi, lo);
        let e = rel_err(got, want);
        assert!(
            e <= TOL,
            "{name}({x}): relative error {e:e} exceeds {TOL:e}"
        );
    }
}

// =============================================================================
// Constants — both words, against the published decimal expansion
// =============================================================================

#[test]
fn constants_carry_both_words_of_the_published_value() {
    // π = 3.14159265358979323846264338327950288..., split at f64.
    assert_eq!(Float106::PI.hi(), core::f64::consts::PI);
    assert_eq!(Float106::PI.lo(), 1.2246467991473532e-16);
    // e = 2.71828182845904523536028747135266249...
    assert_eq!(Float106::E.hi(), core::f64::consts::E);
    assert_eq!(Float106::E.lo(), 1.4456468917292502e-16);
    // ln 2 = 0.69314718055994530941723212145817656...
    assert_eq!(Float106::LN_2.hi(), core::f64::consts::LN_2);
    assert_eq!(Float106::LN_2.lo(), 2.3190468138462996e-17);
    // ln 10 = 2.30258509299404568401799145468436420...
    assert_eq!(Float106::LN_10.hi(), core::f64::consts::LN_10);
    assert_eq!(Float106::LN_10.lo(), -2.1707562233822494e-16);
}

#[test]
fn the_pi_family_are_exact_binary_scalings_of_each_other() {
    // Halving and doubling are exact in binary floating point, so these must agree bit for bit.
    assert_eq!(Float106::TWO_PI.hi(), Float106::PI.hi() * 2.0);
    assert_eq!(Float106::TWO_PI.lo(), Float106::PI.lo() * 2.0);
    assert_eq!(Float106::FRAC_PI_2.hi(), Float106::PI.hi() / 2.0);
    assert_eq!(Float106::FRAC_PI_2.lo(), Float106::PI.lo() / 2.0);
    assert_eq!(Float106::FRAC_PI_4.hi(), Float106::PI.hi() / 4.0);
    assert_eq!(Float106::FRAC_PI_4.lo(), Float106::PI.lo() / 4.0);
}

#[test]
fn epsilon_is_the_double_double_resolution_not_the_f64_one() {
    // 2^-104, the relative error bound of one double-double operation.
    assert_eq!(Float106::EPSILON, d(2f64.powi(-104)));
    assert!(d(1.0) + Float106::EPSILON > d(1.0));
}

// =============================================================================
// Reference tables (mpmath, 60 dps)
// =============================================================================

#[test]
fn exp_matches_the_reference() {
    check(
        "exp",
        <Float106 as Float>::exp,
        &[
            (0.0, 1.0, 0.0),
            (0.5, 1.6487212707001282, -4.731568479435833e-17),
            (1.0, core::f64::consts::E, 1.4456468917292502e-16), // exp(1) = e
            (-1.0, 0.36787944117144233, -1.2428753672788363e-17),
            (2.5, 12.182493960703473, 2.0334002173348147e-16),
            (-3.75, 0.023517745856009107, 1.2666758876675962e-18),
            (10.0, 22026.465794806718, -1.3780134700517372e-12),
            (0.125, 1.1331484530668263, -5.370737708558031e-18),
            (-0.0625, 0.9394130628134758, -2.152447043447057e-17),
            (5.0, 148.4131591025766, 3.4863514900464198e-15),
        ],
    );
}

#[test]
fn ln_matches_the_reference() {
    check(
        "ln",
        <Float106 as Float>::ln,
        &[
            (1.0, 0.0, 0.0),
            (2.0, core::f64::consts::LN_2, 2.3190468138462996e-17),
            (0.5, -core::f64::consts::LN_2, -2.3190468138462996e-17),
            (10.0, core::f64::consts::LN_10, -2.1707562233822494e-16),
            (123.456, 4.815884817283264, 1.2224723590869397e-16),
            (1e-05, -11.512925464970229, 2.790027459050308e-16),
            (0.125, -2.0794415416798357, -1.8059370687790465e-16),
            (7.0, 1.9459101490553132, 7.323586207904907e-17),
            (1000.0, 6.907755278982137, 2.369515526854504e-16),
        ],
    );
}

#[test]
fn sin_matches_the_reference() {
    check(
        "sin",
        <Float106 as Float>::sin,
        &[
            (0.0, 0.0, 0.0),
            (0.5, 0.479425538604203, -5.103969860556013e-18),
            (1.0, 0.8414709848078965, 1.776845092935536e-18),
            (-1.0, -0.8414709848078965, -1.776845092935536e-18),
            (2.0, 0.9092974268256817, -1.4020906557816256e-17),
            (3.0, 0.1411200080598672, 8.577269787017502e-18),
            (0.125, 0.12467473338522769, -2.925947496057858e-18),
            (-2.5, -0.5984721441039565, 5.521403334082375e-17),
            (10.0, -0.5440211108893698, -3.8949898668223557e-17),
        ],
    );
}

#[test]
fn cos_matches_the_reference() {
    check(
        "cos",
        <Float106 as Float>::cos,
        &[
            (0.0, 1.0, 0.0),
            (0.5, 0.8775825618903728, -4.2623149864279997e-17),
            (1.0, 0.5403023058681398, -4.760954612604417e-17),
            (-1.0, 0.5403023058681398, -4.760954612604417e-17),
            (2.0, -0.4161468365471424, 1.990596398957495e-17),
            (3.0, -0.9899924966004454, -4.2060261566099734e-17),
            (0.125, 0.992197667229329, 4.754870575189364e-17),
            (-2.5, -0.8011436155469337, -1.8674742705085553e-17),
            (10.0, -0.8390715290764524, -1.4147119988953418e-17),
        ],
    );
}

#[test]
fn tan_matches_the_reference() {
    check(
        "tan",
        <Float106 as Float>::tan,
        &[
            (0.0, 0.0, 0.0),
            (0.5, 0.5463024898437905, 2.9096576216837176e-17),
            (1.0, 1.5574077246549023, -6.186464176037592e-17),
            (-1.0, -1.5574077246549023, 6.186464176037592e-17),
            (0.25, 0.25534192122103627, -5.589358343564783e-18),
            (1.2, 2.5721516221263188, -1.6240475489929127e-16),
            (-0.75, -0.9315964599440725, 1.3547381396593036e-17),
        ],
    );
}

#[test]
fn atan_matches_the_reference_including_large_arguments() {
    // The large arguments are the point: a single argument reduction leaves the series
    // argument near 1, where it converges too slowly to reach this tolerance in a bounded
    // number of terms.
    check(
        "atan",
        <Float106 as Float>::atan,
        &[
            (0.05, 0.049958395721942765, -9.988278773268116e-19),
            (0.3, 0.2914567944778671, -1.6448555435075034e-17),
            (0.7, 0.6107259643892086, 2.2418914462967458e-17),
            (1.5, 0.982793723247329, 1.3903311031230998e-17),
            (2.0, 1.1071487177940904, 9.40447137356638e-17),
            (3.0, 1.2490457723982544, -2.196203799612311e-18),
            (10.0, 1.4711276743037347, -1.0849222762061424e-16),
            (100.0, 1.5607966601082315, -1.0067563200998669e-16),
            (0.125, 0.12435499454676144, -3.1253241424539383e-18),
            (0.25, 0.24497866312686414, 1.0698755618734451e-17),
        ],
    );
}

#[test]
fn asin_matches_the_reference_including_near_one() {
    // 0.99875 forces the internal ratio x/sqrt(1-x²) up to about 20, which is where a
    // large-argument weakness in `atan` would surface.
    check(
        "asin",
        <Float106 as Float>::asin,
        &[
            (0.05, 0.050020856805770016, 1.8011559081271158e-18),
            (0.3, 0.3046926540153975, -2.7469740051157017e-17),
            (0.5, core::f64::consts::FRAC_PI_6, -5.360408832255455e-17), // asin(1/2) = pi/6
            (0.7, 0.775397496610753, 3.395027444633425e-17),
            (0.9, 1.1197695149986342, 4.092642558112641e-17),
            (0.99875, 1.520791116996175, -9.390169921393806e-17),
            (0.125, 0.1253278311680654, 1.2906010488810617e-18),
        ],
    );
}

#[test]
fn acos_matches_the_reference_including_near_one() {
    check(
        "acos",
        <Float106 as Float>::acos,
        &[
            (0.05, 1.5207754699891265, 1.0800344137659114e-16),
            (0.3, 1.2661036727794992, -7.78313736852488e-17),
            (0.5, core::f64::consts::FRAC_PI_3, -1.072081766451091e-16), // acos(1/2) = pi/3
            (0.7, 0.7953988301841436, 2.7282065511033407e-17),
            (0.9, 0.45102681179626236, 2.0305914376241248e-17),
            (0.99875, 0.050005209798721736, 2.478373285346697e-18),
            (0.125, 1.4454684956268313, -1.0659171478528689e-16),
        ],
    );
}

#[test]
fn sinh_matches_the_reference() {
    check(
        "sinh",
        <Float106 as Float>::sinh,
        &[
            (0.0, 0.0, 0.0),
            (0.5, 0.5210953054937474, -2.3328183476404597e-17),
            (1.0, 1.1752011936438014, 7.849672142285669e-17),
            (-1.0, -1.1752011936438014, -7.849672142285669e-17),
            (2.0, 3.6268604078470186, 1.9291196578353674e-16),
            (-3.0, -10.017874927409903, 6.97789774734877e-16),
            (5.0, 74.20321057778875, 6.687957117824193e-15),
        ],
    );
}

#[test]
fn cosh_matches_the_reference() {
    check(
        "cosh",
        <Float106 as Float>::cosh,
        &[
            (0.0, 1.0, 0.0),
            (0.5, 1.1276259652063807, 8.703480114456192e-17),
            (1.0, 1.5430806348152437, 6.606796775006833e-17),
            (-1.0, 1.5430806348152437, 6.606796775006833e-17),
            (2.0, 3.7621956910836314, 7.146584908813439e-17),
            (-3.0, 10.067661995777765, 5.150335194797485e-16),
            (5.0, 74.20994852478785, -3.2016056277777725e-15),
        ],
    );
}

#[test]
fn tanh_matches_the_reference() {
    check(
        "tanh",
        <Float106 as Float>::tanh,
        &[
            (0.0, 0.0, 0.0),
            (0.5, 0.46211715726000974, 2.1916603238260928e-17),
            (1.0, 0.7615941559557649, 3.7090214482164924e-17),
            (-1.0, -0.7615941559557649, -3.7090214482164924e-17),
            (2.0, 0.9640275800758169, -1.9413550547557176e-17),
            (-3.0, -0.9950547536867305, 1.2991892863562624e-17),
            (5.0, 0.9999092042625951, 2.298523750966507e-17),
        ],
    );
}

#[test]
fn sqrt_matches_the_reference() {
    check(
        "sqrt",
        <Float106 as Float>::sqrt,
        &[
            (0.0, 0.0, 0.0),
            (1.0, 1.0, 0.0),
            (2.0, core::f64::consts::SQRT_2, -9.667293313452913e-17),
            (4.0, 2.0, 0.0),
            (0.25, 0.5, 0.0),
            (123.456, 11.111075555498667, -4.773446557130318e-16),
            (1e-08, 0.0001, -3.746045560879506e-21),
            (100000000.0, 10000.0, 0.0),
        ],
    );
}

#[test]
fn cbrt_matches_the_reference() {
    check(
        "cbrt",
        <Float106 as Float>::cbrt,
        &[
            (1.0, 1.0, 0.0),
            (2.0, 1.2599210498948732, -2.589933375300507e-17),
            (8.0, 2.0, 0.0),
            (27.0, 3.0, 0.0),
            (0.125, 0.5, 0.0),
            (123.456, 4.979327984674048, 4.351928218889529e-16),
            (1000.0, 10.0, 0.0),
        ],
    );
}

// =============================================================================
// Exact results — a perfect cube or square must come back with a zero low word
// =============================================================================

#[test]
fn exactly_representable_roots_are_exact() {
    for (x, want) in [(4.0, 2.0), (0.25, 0.5), (1.0, 1.0), (1e8, 1e4)] {
        let got = <Float106 as Float>::sqrt(d(x));
        assert_eq!(got.hi(), want, "sqrt({x}) high word");
        assert_eq!(got.lo(), 0.0, "sqrt({x}) low word must be exactly zero");
    }
    for (x, want) in [
        (8.0, 2.0),
        (27.0, 3.0),
        (0.125, 0.5),
        (1000.0, 10.0),
        (-27.0, -3.0),
    ] {
        let got = <Float106 as Float>::cbrt(d(x));
        assert_eq!(got.hi(), want, "cbrt({x}) high word");
        assert_eq!(got.lo(), 0.0, "cbrt({x}) low word must be exactly zero");
    }
}

// =============================================================================
// Identities — independent of any reference table
// =============================================================================

#[test]
fn exponential_and_logarithm_invert_each_other() {
    for x in [0.125_f64, 0.5, 1.0, 2.0, 7.0, 123.456, 1e-5] {
        let round_trip = <Float106 as Float>::exp(<Float106 as Float>::ln(d(x)));
        assert!(rel_err(round_trip, d(x)) <= TOL, "exp(ln({x}))");
    }
    for x in [-3.0_f64, -0.5, 0.0, 0.5, 3.0, 10.0] {
        let round_trip = <Float106 as Float>::ln(<Float106 as Float>::exp(d(x)));
        assert!(rel_err(round_trip, d(x)) <= TOL, "ln(exp({x}))");
    }
}

#[test]
fn the_pythagorean_identity_holds() {
    for x in [0.0_f64, 0.125, 0.5, 1.0, 2.0, 3.0, -2.5, 10.0] {
        let s = <Float106 as Float>::sin(d(x));
        let c = <Float106 as Float>::cos(d(x));
        assert!(rel_err(s * s + c * c, d(1.0)) <= TOL, "sin²+cos² at {x}");
    }
}

#[test]
fn the_hyperbolic_identity_holds() {
    for x in [0.1_f64, 0.25, 0.5, 1.0] {
        let s = <Float106 as Float>::sinh(d(x));
        let c = <Float106 as Float>::cosh(d(x));
        assert!(rel_err(c * c - s * s, d(1.0)) <= TOL, "cosh²−sinh² at {x}");
    }
    // Away from zero the difference of squares cancels catastrophically, so use the
    // exponential form there instead.
    for x in [2.0_f64, 3.0, 5.0] {
        let sum = <Float106 as Float>::cosh(d(x)) + <Float106 as Float>::sinh(d(x));
        assert!(
            rel_err(sum, <Float106 as Float>::exp(d(x))) <= TOL,
            "cosh+sinh at {x}"
        );
    }
}

#[test]
fn the_inverse_trigonometric_functions_invert_their_partners() {
    // Valid only on the principal branch, |y| < π/2 for asin and atan, 0 < y < π for acos.
    for y in [0.05_f64, 0.3, 0.7, 1.0, 1.4] {
        let a = <Float106 as Float>::asin(<Float106 as Float>::sin(d(y)));
        assert!(rel_err(a, d(y)) <= TOL, "asin(sin({y}))");
        let t = <Float106 as Float>::atan(<Float106 as Float>::tan(d(y)));
        assert!(rel_err(t, d(y)) <= TOL, "atan(tan({y}))");
        let c = <Float106 as Float>::acos(<Float106 as Float>::cos(d(y)));
        assert!(rel_err(c, d(y)) <= TOL, "acos(cos({y}))");
    }
}

#[test]
fn asin_and_acos_are_complementary() {
    for x in [-0.9_f64, -0.5, 0.0, 0.125, 0.5, 0.9, 0.99875] {
        let sum = <Float106 as Float>::asin(d(x)) + <Float106 as Float>::acos(d(x));
        assert!(rel_err(sum, Float106::FRAC_PI_2) <= TOL, "asin+acos at {x}");
    }
}

#[test]
fn logarithms_of_other_bases_agree_with_the_natural_one() {
    for x in [0.5_f64, 1.0, 2.0, 8.0, 1000.0, 123.456] {
        let l2 = <Float106 as Float>::log2(d(x));
        assert!(
            rel_err(l2, <Float106 as Float>::ln(d(x)) / Float106::LN_2) <= TOL,
            "log2({x})"
        );
        let l10 = <Float106 as Float>::log10(d(x));
        assert!(
            rel_err(l10, <Float106 as Float>::ln(d(x)) / Float106::LN_10) <= TOL,
            "log10({x})"
        );
    }
    // Exact powers must land on the integer exactly.
    assert_eq!(<Float106 as Float>::log2(d(1024.0)).hi(), 10.0);
    assert_eq!(<Float106 as Float>::log10(d(1000.0)).hi(), 3.0);
}

#[test]
fn the_exponential_turns_addition_into_multiplication() {
    for (a, b) in [(0.5_f64, 0.75_f64), (1.0, 2.0), (-1.5, 0.25), (3.0, -3.0)] {
        let lhs = <Float106 as Float>::exp(d(a) + d(b));
        let rhs = <Float106 as Float>::exp(d(a)) * <Float106 as Float>::exp(d(b));
        assert!(rel_err(lhs, rhs) <= TOL, "exp({a}+{b})");
    }
}

#[test]
fn powf_agrees_with_repeated_multiplication_on_integer_exponents() {
    for x in [0.5_f64, 1.5, 2.0, 7.0] {
        let v = d(x);
        assert!(
            rel_err(<Float106 as Float>::powf(v, d(2.0)), v * v) <= TOL,
            "{x}²"
        );
        assert!(
            rel_err(<Float106 as Float>::powf(v, d(3.0)), v * v * v) <= TOL,
            "{x}³"
        );
    }
}

// =============================================================================
// Corner cases and domain boundaries
// =============================================================================

#[test]
fn trigonometric_values_at_the_axes_are_exact_or_negligible() {
    assert!(
        f64::from(<Float106 as Float>::abs(<Float106 as Float>::sin(
            Float106::PI
        ))) < 1e-31
    );
    assert!(
        f64::from(<Float106 as Float>::abs(<Float106 as Float>::cos(
            Float106::FRAC_PI_2
        ))) < 1e-31
    );
    assert!(rel_err(<Float106 as Float>::cos(Float106::PI), d(-1.0)) <= TOL);
    assert!(rel_err(<Float106 as Float>::sin(Float106::FRAC_PI_2), d(1.0)) <= TOL);
    assert!(rel_err(<Float106 as Float>::tan(Float106::FRAC_PI_4), d(1.0)) <= TOL);
    // π recovered from its own arctangent.
    assert!(rel_err(d(4.0) * <Float106 as Float>::atan(d(1.0)), Float106::PI) <= TOL);
}

#[test]
fn the_atan_boundary_at_one_is_not_a_flat_region() {
    // A shortcut returning π/4 for every argument within a tolerance of 1 would make these
    // three values identical. They are distinct.
    let below = d(1.0 - f64::EPSILON);
    let at = d(1.0);
    let above = d(1.0 + f64::EPSILON);
    let (a, b, c) = (
        <Float106 as Float>::atan(below),
        <Float106 as Float>::atan(at),
        <Float106 as Float>::atan(above),
    );
    assert!(a < b, "atan is strictly increasing below 1");
    assert!(b < c, "atan is strictly increasing above 1");
    assert_eq!(b.hi(), Float106::FRAC_PI_4.hi());
}

#[test]
fn asin_and_acos_reject_arguments_outside_their_domain() {
    for x in [1.5_f64, -1.5, 2.0, -100.0] {
        assert!(<Float106 as Float>::asin(d(x)).is_nan(), "asin({x})");
        assert!(<Float106 as Float>::acos(d(x)).is_nan(), "acos({x})");
    }
    // The endpoints are in the domain.
    assert!(rel_err(<Float106 as Float>::asin(d(1.0)), Float106::FRAC_PI_2) <= TOL);
    assert!(rel_err(<Float106 as Float>::asin(d(-1.0)), -Float106::FRAC_PI_2) <= TOL);
    assert_eq!(<Float106 as Float>::acos(d(1.0)).hi(), 0.0);
    assert!(rel_err(<Float106 as Float>::acos(d(-1.0)), Float106::PI) <= TOL);
}

#[test]
fn non_finite_arguments_propagate() {
    let inf = <Float106 as Float>::infinity();
    let nan = <Float106 as Float>::nan();
    assert!(<Float106 as Float>::sin(nan).is_nan());
    assert!(<Float106 as Float>::exp(nan).is_nan());
    assert!(<Float106 as Float>::ln(nan).is_nan());
    assert!(<Float106 as Float>::atan(nan).is_nan());
    assert_eq!(<Float106 as Float>::exp(inf), inf);
    assert_eq!(<Float106 as Float>::exp(-inf), d(0.0));
    assert_eq!(<Float106 as Float>::ln(inf), inf);
    // atan saturates at ±π/2 rather than diverging.
    assert!(rel_err(<Float106 as Float>::atan(inf), Float106::FRAC_PI_2) <= TOL);
    assert!(rel_err(<Float106 as Float>::atan(-inf), -Float106::FRAC_PI_2) <= TOL);
}

#[test]
fn the_logarithm_reports_its_domain_boundary() {
    assert!(<Float106 as Float>::ln(d(-1.0)).is_nan());
    assert!(<Float106 as Float>::ln(d(0.0)).is_infinite());
    assert!(<Float106 as Float>::ln(d(0.0)) < d(0.0));
}

#[test]
fn odd_and_even_symmetries_hold_exactly() {
    for x in [0.125_f64, 0.5, 1.0, 2.5, 10.0] {
        // Odd: f(-x) = -f(x), bit for bit.
        for f in [
            <Float106 as Float>::sin as fn(Float106) -> Float106,
            <Float106 as Float>::tan,
            <Float106 as Float>::asinh,
            <Float106 as Float>::to_degrees,
            <Float106 as Float>::to_radians,
            <Float106 as Float>::sinh,
            <Float106 as Float>::tanh,
            <Float106 as Float>::atan,
            <Float106 as Float>::cbrt,
        ] {
            let (p, n) = (f(d(x)), f(d(-x)));
            assert_eq!(n.hi(), -p.hi(), "odd symmetry high word at {x}");
            assert_eq!(n.lo(), -p.lo(), "odd symmetry low word at {x}");
        }
        // Even: f(-x) = f(x).
        for f in [
            <Float106 as Float>::cos as fn(Float106) -> Float106,
            <Float106 as Float>::cosh,
        ] {
            assert_eq!(f(d(-x)).hi(), f(d(x)).hi(), "even symmetry at {x}");
            assert_eq!(f(d(-x)).lo(), f(d(x)).lo(), "even symmetry at {x}");
        }
    }
}

// =============================================================================
// Reference tables over the whole domain (mpmath, 2600 bits)
// =============================================================================
//
// Each table holds the places where a formula that is right in the middle of the domain loses
// digits or leaves the range: arguments so small that a sum with one absorbs them, the largest and
// smallest magnitudes the result allows, both sides of every branch, and arguments whose distance
// from one or from a multiple of π is held by the low word alone.

#[test]
#[rustfmt::skip]
fn exp_keeps_both_words_across_its_domain() {
    check_wide(
        "exp",
        <Float106 as Float>::exp,
        &[
            ((709.5, 0.0), (1.3549863193146328e+308, -1.950359478583155e+290)),
            ((709.78, 0.0), (1.7928227943945155e+308, 8.276293660642251e+291)),
            ((700.0, 0.0), (1.0142320547350045e+304, 1.6666571920734673e+287)),
            ((-650.0, 0.0), (5.111951948651156e-283, 2.849121073604364e-299)),
            ((-600.5, 0.0), (1.6075467697937942e-261, 3.537726127764541e-279)),
            ((1e-10, 0.0), (1.0000000001, -8.269037096265652e-18)),
            ((1e-25, -3.849486974919184e-42), (1.0, 1e-25)),
            ((355.25, 0.0), (1.9191755233963286e+154, 4.357651931235643e+137)),
            ((0.35, 0.0), (1.4190675485932571, 9.472477310898604e-17)),
            ((-0.35, 0.0), (0.7046880897187134, 1.0400012608936173e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn exp2_keeps_both_words_across_its_domain() {
    check_wide(
        "exp2",
        <Float106 as Float>::exp2,
        &[
            ((0.1, 0.0), (1.0717734625362931, 3.7228133986653606e-17)),
            ((-3.7, 0.0), (0.07694652583405726, 2.762969123410548e-18)),
            ((0.5, 0.0), (core::f64::consts::SQRT_2, -9.667293313452913e-17)),
            ((1023.75, 0.0), (1.5116737128319338e+308, 7.369652013333346e+291)),
            ((-900.25, 0.0), (9.94824342405711e-272, 4.849928364626116e-288)),
            ((3.0, 1e-20), (8.0, 5.545177444479562e-20)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn exp_m1_keeps_both_words_across_its_domain() {
    check_wide(
        "exp_m1",
        <Float106 as Float>::exp_m1,
        &[
            ((1e-10, 0.0), (1.00000000005e-10, 3.3900133221217734e-27)),
            ((-1e-10, 0.0), (-9.999999999500001e-11, 3.38967998878844e-27)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486969919184e-42)),
            ((0.1, 0.0), (0.10517091807564763, 1.77148771361055e-18)),
            ((0.4999, 0.0), (0.6485564068163897, 1.788959756025646e-17)),
            ((-0.4999, 0.0), (-0.39340868418864094, 1.4489241249854082e-17)),
            ((0.5, 0.0), (0.6487212707001282, -4.731568479435833e-17)),
            ((-0.5, 0.0), (-0.3934693402873666, -6.593178415491414e-19)),
            ((2.0, 0.0), (6.38905609893065, -1.7971139497839148e-16)),
            ((-40.0, 0.0), (-1.0, 4.248354255291589e-18)),
            ((700.0, 0.0), (1.0142320547350045e+304, 1.6666571920734673e+287)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn ln_keeps_both_words_across_its_domain() {
    check_wide(
        "ln",
        <Float106 as Float>::ln,
        &[
            ((f64::MAX, 0.0), (709.782712893384, 2.3636017071323592e-14)),
            ((1e+308, 0.0), (709.1962086421661, -1.3557607434536328e-14)),
            ((f64::MIN_POSITIVE, 0.0), (-708.3964185322641, -2.7475416721234714e-14)),
            ((1e-310, 0.0), (-713.8013788281542, -8.592254740270771e-15)),
            ((5e-324, 0.0), (-744.4400719213812, -4.422444340918698e-14)),
            ((1.0000000000000002, 0.0), (2.2204460492503128e-16, 3.649214750845877e-48)),
            ((0.9999999999999999, 0.0), (-1.1102230246251565e-16, -6.162975822039155e-33)),
            ((1.0, 1e-20), (1e-20, -5e-41)),
            ((1.0, -1e-25), (-1e-25, -5.0000000000000006e-51)),
            ((core::f64::consts::SQRT_2, 0.0), (0.3465735902799727, 2.4442169414592898e-17)),
            ((core::f64::consts::SQRT_2.next_down(), 0.0), (0.3465735902799726, -2.1544773991268955e-17)),
            ((core::f64::consts::FRAC_1_SQRT_2, 0.0), (-0.3465735902799726, 1.2517012761299022e-18)),
            ((0.7071067811865475, 0.0), (-0.34657359027997275, 1.0775909101525876e-17)),
            ((1.5, 0.0), (0.4054651081081644, -2.8811380259626426e-18)),
            ((0.7, 0.0), (-0.35667494393873245, 4.82556379937662e-18)),
            ((3e+200, 0.0), (461.61563088747727, -1.9777331590804144e-14)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn log2_keeps_both_words_across_its_domain() {
    check_wide(
        "log2",
        <Float106 as Float>::log2,
        &[
            ((3.0, 0.0), (1.584962500721156, 1.0579781240112554e-16)),
            ((10.0, 0.0), (core::f64::consts::LOG2_10, 1.661617516973592e-16)),
            ((0.7, 0.0), (-0.5145731728297583, 8.76352077439819e-18)),
            ((1e+300, 0.0), (996.5784284662087, -1.5800929191358255e-14)),
            ((1e-310, 0.0), (-1029.7977094150824, 7.642091113839806e-14)),
            ((1.0, 1e-20), (1.4426950408889633e-20, -1.5227480963563783e-37)),
            ((1024.0, 1e-15), (10.0, 1.4088818758681284e-18)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn log10_keeps_both_words_across_its_domain() {
    check_wide(
        "log10",
        <Float106 as Float>::log10,
        &[
            ((2.0, 0.0), (core::f64::consts::LOG10_2, -2.8037281277851704e-18)),
            ((0.7, 0.0), (-0.1549019599857432, -9.586393079652633e-18)),
            ((1e+300, 0.0), (300.0, 2.2802527652488452e-17)),
            ((1e-310, 0.0), (-310.0, -1.3267988483924993e-15)),
            ((1.0, 1e-20), (4.342944819032518e-21, 8.685180975701874e-38)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn ln_1p_keeps_both_words_across_its_domain() {
    check_wide(
        "ln_1p",
        <Float106 as Float>::ln_1p,
        &[
            ((1e-10, 0.0), (9.999999999500001e-11, -3.389513322121794e-27)),
            ((-1e-10, 0.0), (-1.00000000005e-10, -3.3901799887884606e-27)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.8494869799191836e-42)),
            ((1e-40, 7.070712060011986e-57), (1e-40, 7.070712060011986e-57)),
            ((0.1, 0.0), (0.09531017980432487, -3.808451650416249e-19)),
            ((-0.2, 0.0), (-0.22314355131420976, -4.7865172104896585e-18)),
            ((-0.25, 0.0), (-0.2876820724517809, -2.607160616442564e-17)),
            ((-0.4999, 0.0), (-0.6929472005572791, 3.242383807807099e-17)),
            ((0.4999, 0.0), (0.40539843921917673, -1.5792044448305987e-18)),
            ((0.5, 0.0), (0.4054651081081644, -2.8811380259626426e-18)),
            ((2.0, 0.0), (1.0986122886681098, -9.07129723500153e-17)),
            ((-0.9999999, 0.0), (-16.118095651484676, 6.312124114281461e-16)),
            ((-1.0, 1e-20), (-46.051701859880914, 7.339520394182075e-16)),
            ((1e+200, 0.0), (460.51701859880916, -2.2129109272629473e-14)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn sin_keeps_both_words_across_its_domain() {
    check_wide(
        "sin",
        <Float106 as Float>::sin,
        &[
            ((1e-10, 0.0), (1e-10, -1.6666666666666669e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((355.0, 0.0), (-3.014435335948845e-05, 1.3012643991046347e-21)),
            ((1000.5, 0.0), (0.9952739571052135, 5.1293231726011145e-17)),
            ((10000000000.0, 0.0), (-0.4875060250875107, -1.665199285246269e-17)),
            ((1e+22, 0.0), (-0.8522008497671888, -6.7806825896773284e-18)),
            ((-1e+22, 0.0), (0.8522008497671888, 6.7806825896773284e-18)),
            ((5.319372648326541e+255, 0.0), (1.0, -1.098476220074687e-37)),
            ((f64::MAX, 0.0), (0.004961954789184062, -2.5049377676494104e-19)),
            ((1e+17, 3.7), (0.8631682740197711, -6.637647171665965e-18)),
            ((1e+17, -3.7), (-0.0752322807371336, -3.520731965740066e-19)),
            ((1e+22, 3333.3333333333335), (0.793567368701479, 3.702007791525939e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn cos_keeps_both_words_across_its_domain() {
    check_wide(
        "cos",
        <Float106 as Float>::cos,
        &[
            ((1e-10, 0.0), (1.0, -5.0000000000000005e-21)),
            ((355.0, 0.0), (-0.999999999545659, 1.0574612846643521e-17)),
            ((1000.5, 0.0), (0.09710690144438526, 3.9534046844460945e-18)),
            ((10000000000.0, 0.0), (0.873119622676856, -5.41448904944852e-17)),
            ((1e+22, 0.0), (0.523214785395139, -4.7143201076575164e-17)),
            ((-1e+22, 0.0), (0.523214785395139, -4.7143201076575164e-17)),
            ((5.319372648326541e+255, 0.0), (-4.687165924254628e-19, 4.3720557429382733e-36)),
            ((f64::MAX, 0.0), (-0.9999876894265599, -2.6032890267216748e-17)),
            ((1e+17, 3.7), (0.5049163601288131, -2.8672767808868997e-17)),
            ((1e+17, -3.7), (0.9971660362923965, 2.2075873947411193e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn tan_keeps_both_words_across_its_domain() {
    check_wide(
        "tan",
        <Float106 as Float>::tan,
        &[
            ((1e-10, 0.0), (1e-10, 3.3333333333333338e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((355.0, 0.0), (3.0144353373184265e-05, 3.1498842017919687e-22)),
            ((11.0, 0.0), (-225.95084645419513, -1.2217000310482306e-14)),
            ((1e+22, 0.0), (-1.6287782256068988, -1.0114934254126034e-16)),
            ((5.319372648326541e+255, 0.0), (-2.133485385753704e+18, 92.32514733665552)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn asin_keeps_both_words_across_its_domain() {
    check_wide(
        "asin",
        <Float106 as Float>::asin,
        &[
            ((1e-10, 0.0), (1e-10, 1.6666666666666669e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((1.0, -1e-20), (1.5707963266534752, 2.4094807521641324e-17)),
            ((-1.0, 1e-20), (-1.5707963266534752, -2.4094807521641324e-17)),
            ((0.9999999999999999, 0.0), (1.5707963118937354, 6.123233981950422e-17)),
            ((-0.7, 0.0), (-0.775397496610753, -3.395027444633425e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn acos_keeps_both_words_across_its_domain() {
    check_wide(
        "acos",
        <Float106 as Float>::acos,
        &[
            ((1e-10, 0.0), (1.5707963266948965, 6.95063770536333e-17)),
            ((1.0, -1e-20), (1.414213562373095e-10, -4.4871777300870026e-27)),
            ((-1.0, 1e-20), (3.141592653448372, -1.3671745744602234e-16)),
            ((0.9999999999999999, 0.0), (1.4901161193847656e-08, 1.378634354255046e-25)),
            ((-0.7, 0.0), (2.3461938234056494, 2.0620491686621757e-16)),
            ((-0.9, 0.0), (2.6905658417935308, 1.0215876553849407e-16)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn atan_keeps_both_words_across_its_domain() {
    check_wide(
        "atan",
        <Float106 as Float>::atan,
        &[
            ((1e-10, 0.0), (1e-10, -3.3333333333333338e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((1e+200, 0.0), (core::f64::consts::FRAC_PI_2, 6.123233995736766e-17)),
            ((1e-200, 0.0), (1e-200, -0.0)),
            ((-2.0, 0.0), (-1.1071487177940904, -9.40447137356638e-17)),
            ((1.0000000000000002, 0.0), (0.7853981633974484, 3.061616997868382e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn sinh_keeps_both_words_across_its_domain() {
    check_wide(
        "sinh",
        <Float106 as Float>::sinh,
        &[
            ((1e-10, 0.0), (1e-10, 1.6666666666666669e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((0.01, 0.0), (0.010000166667500003, -5.644562789430375e-19)),
            ((-0.01, 0.0), (-0.010000166667500003, 5.644562789430375e-19)),
            ((0.999, 0.0), (1.173658700352452, -1.848129076778294e-17)),
            ((39.5, 0.0), (7.138419059064599e+16, 0.9587916833266313)),
            ((40.5, 0.0), (1.9404234812181018e+17, -13.98841390621365)),
            ((-300.0, 0.0), (-9.712131976206279e+129, -5.5715726850878496e+113)),
            ((710.0, 0.0), (1.1169973830808555e+308, 5.772538034401481e+291)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn cosh_keeps_both_words_across_its_domain() {
    check_wide(
        "cosh",
        <Float106 as Float>::cosh,
        &[
            ((1e-10, 0.0), (1.0, 5.0000000000000005e-21)),
            ((0.01, 0.0), (1.0000500004166681, -8.336492964027646e-17)),
            ((39.5, 0.0), (7.138419059064599e+16, 0.9587916833266313)),
            ((40.5, 0.0), (1.9404234812181018e+17, -13.98841390621365)),
            ((-300.0, 0.0), (9.712131976206279e+129, 5.5715726850878496e+113)),
            ((710.0, 0.0), (1.1169973830808555e+308, 5.772538034401481e+291)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn tanh_keeps_both_words_across_its_domain() {
    check_wide(
        "tanh",
        <Float106 as Float>::tanh,
        &[
            ((1e-10, 0.0), (1e-10, -3.3333333333333338e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((0.01, 0.0), (0.00999966667999946, 2.249494707259477e-19)),
            ((-0.01, 0.0), (-0.00999966667999946, -2.249494707259477e-19)),
            ((20.0, 0.0), (1.0, -8.496708510583178e-18)),
            ((30.0, 0.0), (1.0, -1.751302152539304e-26)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn asinh_keeps_both_words_across_its_domain() {
    check_wide(
        "asinh",
        <Float106 as Float>::asinh,
        &[
            ((1e-10, 0.0), (1e-10, -1.6666666666666669e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((0.5, 0.0), (0.48121182505960347, -2.3257817013462736e-17)),
            ((-3.0, 0.0), (-1.8184464592320668, 1.7674960777856547e-18)),
            ((-10000000000.0, 0.0), (-23.7189981105004, -1.294128121094199e-15)),
            ((1e+18, 0.0), (42.13967885445277, -4.4247935761160075e-16)),
            ((1e+19, 0.0), (44.44226394744681, 2.00498027915055e-15)),
            ((-1e+200, 0.0), (-461.2101657793691, 2.3993297946353776e-14)),
            ((f64::MAX, 0.0), (710.475860073944, -3.5071590463208723e-14)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn acosh_keeps_both_words_across_its_domain() {
    check_wide(
        "acosh",
        <Float106 as Float>::acosh,
        &[
            ((1.0000000000000002, 0.0), (2.1073424255447014e-08, 1.478246810224244e-24)),
            ((1.0000000001, -8.274037099909038e-18), (1.41421356236131e-05, -6.987962467504494e-22)),
            ((1.0, 1e-25), (4.4721359549995796e-13, -1.5888368599266088e-29)),
            ((2.0, 0.0), (1.3169578969248168, -8.682250844852022e-17)),
            ((10.0, 0.0), (2.993222846126381, 1.1064435035101492e-16)),
            ((1e+18, 0.0), (42.13967885445277, -4.4247935761160075e-16)),
            ((1e+19, 0.0), (44.44226394744681, 2.00498027915055e-15)),
            ((1e+200, 0.0), (461.2101657793691, -2.3993297946353776e-14)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn atanh_keeps_both_words_across_its_domain() {
    check_wide(
        "atanh",
        <Float106 as Float>::atanh,
        &[
            ((1e-10, 0.0), (1e-10, 3.3333333333333338e-31)),
            ((1e-25, -3.849486974919184e-42), (1e-25, -3.849486974919184e-42)),
            ((0.2499, 0.0), (0.2553061480602928, -1.0851389630788713e-17)),
            ((0.25, 0.0), (0.25541281188299536, -1.9265407832078493e-17)),
            ((-0.5, 0.0), (-0.5493061443340549, 4.535648617500765e-17)),
            ((0.99, 0.0), (2.6466524123622457, 6.372391301124355e-17)),
            ((0.9999999999999999, 0.0), (18.714973875118524, -6.228582629648002e-16)),
            ((1.0, -1e-25), (29.128887252705542, 1.2201942573611296e-15)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn sqrt_keeps_both_words_across_its_domain() {
    check_wide(
        "sqrt",
        <Float106 as Float>::sqrt,
        &[
            ((f64::MAX, 0.0), (1.3407807929942596e+154, 7.442828536787015e+137)),
            ((3e-300, 0.0), (1.7320508075688775e-150, -9.890074458780183e-167)),
            ((1.5e-323, 0.0), (3.849931087076416e-162, 2.2305571255840943e-178)),
            ((2.0, 1e-20), (core::f64::consts::SQRT_2, -9.66693976006232e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn cbrt_keeps_both_words_across_its_domain() {
    check_wide(
        "cbrt",
        <Float106 as Float>::cbrt,
        &[
            ((f64::MAX, 0.0), (5.643803094122362e+102, -3.2487846458324734e+86)),
            ((-f64::MAX, 0.0), (-5.643803094122362e+102, 3.2487846458324734e+86)),
            ((3e-300, 0.0), (1.4422495703074084e-100, 4.3165190492648766e-117)),
            ((1.5e-323, 0.0), (2.4564162998551826e-108, 1.3718997875865864e-124)),
            ((2.0, 1e-20), (1.2599210498948732, -2.5897233884588577e-17)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn recip_keeps_both_words_across_its_domain() {
    check_wide(
        "recip",
        <Float106 as Float>::recip,
        &[
            ((3.0, 0.0), (0.3333333333333333, 1.850371707708594e-17)),
            ((3.0, 1e-20), (0.3333333333333333, 1.8502605965974832e-17)),
            ((-7.0, 0.0), (-0.14285714285714285, -7.93016446160826e-18)),
            ((1e+250, 0.0), (1e-250, 2.49036296629014e-267)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn to_degrees_keeps_both_words_across_its_domain() {
    check_wide(
        "to_degrees",
        <Float106 as Float>::to_degrees,
        &[
            ((1.0, 0.0), (57.29577951308232, -1.9878495670576283e-15)),
            ((0.5, 0.0), (28.64788975654116, -9.939247835288142e-16)),
            ((-2.0, 0.0), (-114.59155902616465, 3.975699134115257e-15)),
            ((3e+306, 0.0), (1.7188733853924698e+308, -4.24380178084559e+291)),
            ((1e-280, 0.0), (5.7295779513082315e-279, 3.392358905620062e-295)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn to_radians_keeps_both_words_across_its_domain() {
    check_wide(
        "to_radians",
        <Float106 as Float>::to_radians,
        &[
            ((1.0, 0.0), (0.017453292519943295, 2.9486522708701687e-19)),
            ((0.5, 0.0), (0.008726646259971648, 1.4743261354350843e-19)),
            ((-2.0, 0.0), (-0.03490658503988659, -5.897304541740337e-19)),
            ((1e+308, 0.0), (1.7453292519943295e+306, 1.136605818345705e+290)),
            ((1e-280, 0.0), (1.7453292519943294e-282, 1.3912715329499834e-298)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn powf_keeps_both_words_across_its_domain() {
    check_wide_pair(
        "powf",
        <Float106 as Float>::powf,
        &[
            ((1.7, 0.0), (2.3, 0.0), (3.388695291147646, 9.72953792654729e-18)),
            ((0.3, 0.0), (-4.1, 0.0), (139.25245345746902, 3.229760886157975e-15)),
            ((1.0000000000000002, 0.0), (1e+17, 0.0), (4398196873.9457445, 3.672803359134744e-07)),
            ((-3.0, 0.0), (5.0, 0.0), (-243.0, 0.0)),
            ((-3.0, 0.0), (-4.0, 0.0), (0.012345679012345678, 6.853228547068867e-19)),
            ((10.0, 0.0), (-20.0, 0.0), (1e-20, 5.484672854579043e-37)),
            ((2.0, 1e-20), (0.5, 0.0), (core::f64::consts::SQRT_2, -9.66693976006232e-17)),
            ((2.0, 0.0), (3.0, 1e-20), (8.0, 5.545177444479562e-20)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn hypot_keeps_both_words_across_its_domain() {
    check_wide_pair(
        "hypot",
        <Float106 as Float>::hypot,
        &[
            ((1.0, 0.0), (2.0, 0.0), (2.23606797749979, -1.0864230407365012e-16)),
            ((2.0, 0.0), (-1.0, 0.0), (2.23606797749979, -1.0864230407365012e-16)),
            ((3e+200, 0.0), (5e+200, 0.0), (5.8309518948453e+200, 2.630326417239659e+184)),
            ((1e+308, 0.0), (1e+308, 0.0), (1.4142135623730951e+308, -6.609551416953973e+291)),
            ((-3e-200, 0.0), (5e-200, 0.0), (5.830951894845301e-200, -3.564071759228353e-216)),
            ((2e-160, 0.0), (3e-165, 0.0), (2.000000000225e-160, -1.4018366345552362e-176)),
            ((1e+200, 0.0), (1.0, 0.0), (1e+200, 5e-201)),
        ],
    );
}

#[test]
#[rustfmt::skip]
fn atan2_keeps_both_words_across_its_domain() {
    check_wide_pair(
        "atan2",
        <Float106 as Float>::atan2,
        &[
            ((1.0, 0.0), (2.0, 0.0), (0.4636476090008061, 2.2698777452961687e-17)),
            ((1.0, 0.0), (-2.0, 0.0), (2.677945044588987, 1.5527705369303147e-16)),
            ((-1.0, 0.0), (2.0, 0.0), (-0.4636476090008061, -2.2698777452961687e-17)),
            ((-1.0, 0.0), (-2.0, 0.0), (-2.677945044588987, -1.5527705369303147e-16)),
            ((2.0, 0.0), (1.0, 0.0), (1.1071487177940904, 9.40447137356638e-17)),
            ((2.0, 0.0), (-1.0, 0.0), (2.0344439357957027, 2.841996617907152e-17)),
            ((-2.0, 0.0), (1.0, 0.0), (-1.1071487177940904, -9.40447137356638e-17)),
            ((-2.0, 0.0), (-1.0, 0.0), (-2.0344439357957027, -2.841996617907152e-17)),
            ((1e+300, 0.0), (-1e-300, 0.0), (core::f64::consts::FRAC_PI_2, 6.123233995736766e-17)),
            ((-1e-10, 0.0), (-1.0, 0.0), (-3.141592653489793, -1.3073871701100146e-16)),
            ((1e-10, 0.0), (-1.0, 0.0), (3.141592653489793, 1.3073871701100146e-16)),
            ((1e-10, 0.0), (3.0, 0.0), (3.3333333333333335e-11, -1.234567901234568e-32)),
        ],
    );
}

/// One argument in each of the 32 sectors of width π/16 the reduction distinguishes, and one more
/// turn on, `x = 0.2·n`.
#[test]
#[rustfmt::skip]
fn sin_and_cos_match_the_reference_in_every_sector() {
    let table: [(Word2, Word2); 33] = [
        ((0.0, 0.0), (1.0, 0.0)),
        ((0.19866933079506122, 9.941104213878483e-18), (0.9800665778412416, 2.6730185050091575e-18)),
        ((0.3894183423086505, -1.0347311139198343e-17), (0.9210609940028851, -2.866427810946048e-17)),
        ((0.5646424733950355, -5.1892001216760404e-17), (0.8253356149096782, 3.0257781972369406e-17)),
        ((0.7173560908995228, 1.1851419720716684e-18), (0.6967067093471654, 1.9275818349860986e-18)),
        ((0.8414709848078965, 1.776845092935536e-18), (0.5403023058681398, -4.760954612604417e-17)),
        ((0.9320390859672264, 1.458382439072826e-17), (0.3623577544766734, 1.275074594027324e-17)),
        ((0.9854497299884603, -5.127799238327729e-17), (0.16996714290024081, -6.734469421895423e-18)),
        ((0.9995736030415051, 5.1870146867022216e-17), (-0.029199522301288815, 4.155359463897964e-19)),
        ((0.9738476308781951, 2.90678192930995e-17), (-0.2272020946930871, 1.0247882779910789e-17)),
        ((0.9092974268256817, -1.4020906557816256e-17), (-0.4161468365471424, 1.990596398957495e-17)),
        ((0.8084964038195901, -1.2844576299244281e-17), (-0.5885011172553458, -3.406189530655746e-17)),
        ((0.6754631805511506, 4.307972809151964e-17), (-0.7373937155412458, 3.5987217960409585e-17)),
        ((0.5155013718214642, -1.3324001590922157e-18), (-0.8568887533689473, 4.057138105328368e-17)),
        ((0.33498815015590466, 5.888293878606387e-18), (-0.9422223406686583, 4.509847530787319e-17)),
        ((0.1411200080598672, 8.577269787017502e-18), (-0.9899924966004454, -4.2060261566099734e-17)),
        ((-0.058374143427580086, -6.843928806154204e-19), (-0.9982947757947531, 4.547631321586028e-17)),
        ((-0.25554110202683167, 5.244822459834866e-18), (-0.9667981925794609, -5.463951985801179e-17)),
        ((-0.44252044329485246, -2.5903790475509672e-18), (-0.896758416334147, 2.393406108071376e-17)),
        ((-0.6118578909427193, -3.511935875284429e-17), (-0.7909677119144165, -3.223889820207602e-17)),
        ((-0.7568024953079282, -4.892224089158451e-17), (-0.6536436208636119, 2.5846614087018284e-17)),
        ((-0.8715757724135882, 4.298425632639332e-17), (-0.4902608213406994, 3.5857105369120555e-18)),
        ((-0.951602073889516, -5.406890582499726e-17), (-0.30733286997841935, 9.02011303531761e-18)),
        ((-0.9936910036334645, 4.301098433384905e-18), (-0.11215252693505398, -6.812976649618797e-18)),
        ((-0.9961646088358406, -3.9209862887926165e-17), (0.08749898343944727, 4.501306116454907e-18)),
        ((-0.9589242746631385, -1.4926316946126356e-17), (0.28366218546322625, 1.8192990004462368e-17)),
        ((-0.8834546557201531, -4.4514812331024574e-17), (0.4685166713003771, 7.838229370734237e-18)),
        ((-0.7727644875559871, 8.258447272834907e-18), (0.6346928759426347, -4.527026470255067e-17)),
        ((-0.6312666378723208, -5.214472550568548e-17), (0.7755658785102502, -2.771916157240873e-17)),
        ((-0.4646021794137566, 6.347520219165503e-18), (0.8855195169413194, -2.803987470579536e-17)),
        ((-0.27941549819892586, -1.2659979684764697e-17), (0.960170286650366, 5.330529085568646e-17)),
        ((-0.0830894028174964, -4.309836684369961e-18), (0.9965420970232175, -9.186444568259482e-18)),
        ((0.11654920485049364, 5.010699213780089e-18), (0.9931849187581926, 2.5229354813170215e-17)),
    ];
    for (n, ((sin_hi, sin_lo), (cos_hi, cos_lo))) in table.into_iter().enumerate() {
        let x = 0.2 * n as f64;
        for sign in [1.0, -1.0] {
            let (s, c) = <Float106 as Float>::sin_cos(d(sign * x));
            let sin_error = rel_err(s, r(sin_hi, sin_lo) * sign);
            let cos_error = rel_err(c, r(cos_hi, cos_lo));
            assert!(sin_error <= WIDE_TOL, "sin({sign} * {x}): {sin_error:e}");
            assert!(cos_error <= WIDE_TOL, "cos({sign} * {x}): {cos_error:e}");
        }
    }
}

// =============================================================================
// Special values — IEEE 754-2019 §9.2.1, with `f64` as the reference implementation
// =============================================================================

const SPECIAL: [f64; 21] = [
    0.0,
    -0.0,
    0.5,
    -0.5,
    1.0,
    -1.0,
    2.0,
    -2.0,
    3.0,
    -3.0,
    2.5,
    1e16,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    f64::MAX,
    f64::MIN,
    5e-324,
    -5e-324,
    1e300,
    -1e-300,
];

/// The high word agrees with `f64`: the same NaN, the same signed zero or infinity, and the same
/// value to `f64` accuracy otherwise. The low word is finite, and zero beside a zero or an infinity.
fn assert_agrees_with_f64(got: Float106, want: f64, what: &str) {
    if want.is_nan() {
        assert!(got.is_nan(), "{what} = {got:?}, want NaN");
    } else if want == 0.0 || want.is_infinite() {
        assert_eq!(got.hi().to_bits(), want.to_bits(), "{what} = {got:?}");
        assert_eq!(got.lo(), 0.0, "{what} = {got:?}");
    } else {
        assert!(
            ((got.hi() - want) / want).abs() < 1e-14 && got.lo().is_finite(),
            "{what} = {got:?}, want {want:e}"
        );
    }
}

#[test]
fn unary_functions_follow_f64_on_special_values() {
    macro_rules! agree {
        ($($f:ident)*) => {$(
            for x in SPECIAL {
                assert_agrees_with_f64(
                    <Float106 as Float>::$f(d(x)),
                    <f64 as Float>::$f(x),
                    &format!("{}({x:e})", stringify!($f)),
                );
            }
        )*};
    }
    agree!(floor ceil round trunc fract abs signum recip sqrt cbrt exp exp2 exp_m1 ln log2 log10
        ln_1p sin cos tan asin acos atan sinh cosh tanh asinh acosh atanh to_degrees to_radians);
}

#[test]
fn binary_functions_follow_f64_on_special_values() {
    macro_rules! agree {
        ($($f:ident)*) => {$(
            for x in SPECIAL {
                for y in SPECIAL {
                    assert_agrees_with_f64(
                        <Float106 as Float>::$f(d(x), d(y)),
                        <f64 as Float>::$f(x, y),
                        &format!("{}({x:e}, {y:e})", stringify!($f)),
                    );
                }
            }
        )*};
    }
    agree!(powf hypot atan2 copysign);
}

#[test]
fn integer_powers_follow_f64_on_special_values() {
    for x in SPECIAL {
        for n in [-3, -2, -1, 0, 1, 2, 3, i32::MIN, i32::MAX] {
            assert_agrees_with_f64(
                <Float106 as Float>::powi(d(x), n),
                <f64 as Float>::powi(x, n),
                &format!("powi({x:e}, {n})"),
            );
        }
    }
}

// =============================================================================
// The ends of the range
// =============================================================================

#[test]
fn every_power_of_two_in_range_is_exact() {
    for k in -1074..1024 {
        // Halving or doubling is exact down to the smallest subnormal.
        let power = if k < -1022 {
            2f64.powi(-1022) * 2f64.powi(k + 1022)
        } else {
            2f64.powi(k)
        };
        assert_eq!(<Float106 as Float>::exp2(d(k as f64)), d(power), "2^{k}");
        assert_eq!(
            <Float106 as Float>::log2(d(power)),
            d(k as f64),
            "log2(2^{k})"
        );
        assert_eq!(
            <Float106 as Float>::powf(d(2.0), d(k as f64)),
            d(power),
            "powf(2, {k})"
        );
    }
    assert_eq!(<Float106 as Float>::exp2(d(1024.0)), d(f64::INFINITY));
    assert_eq!(<Float106 as Float>::exp2(d(-1076.0)), d(0.0));
}

#[test]
fn the_exponential_underflows_gradually() {
    // e^x rounded to the nearest subnormal (mpmath). The scaling rounds twice, so one unit in the
    // last place is allowed.
    const UNIT: f64 = 5e-324;
    for (x, want) in [
        (-720.0, 2.0322308024e-313),
        (-740.0, 4.2e-322),
        (-744.5, 5e-324),
        (-745.1, 5e-324),
    ] {
        let got = <Float106 as Float>::exp(d(x));
        assert!((got.hi() - want).abs() <= UNIT, "exp({x}) = {got:?}");
        assert!(got.hi() > 0.0, "exp({x}) = {got:?}");
    }
    // e^-746 is below half the smallest subnormal, and e^709.79 is above the largest finite value.
    assert_eq!(<Float106 as Float>::exp(d(-746.0)), d(0.0));
    assert_eq!(<Float106 as Float>::exp(d(709.79)), d(f64::INFINITY));
}

#[test]
fn powf_loses_only_the_digits_of_the_exponent() {
    // The result is 2^p with p = n·log2 x, and an error of one unit in p is ln 2 · |p| units in it.
    // 10^-280 split at f64 (mpmath).
    let want = r(1e-280, 4.263561183052483e-297);
    let got = <Float106 as Float>::powf(d(10.0), d(-280.0));
    let p = 280.0 * core::f64::consts::LOG2_10;
    assert!(rel_err(got, want) <= p * 2f64.powi(-104));
}

#[test]
fn values_outside_the_domain_by_the_low_word_alone_are_nan() {
    let above = r(1.0, 1e-20);
    let below = r(1.0, -1e-20);
    for x in [above, -above] {
        assert!(<Float106 as Float>::asin(x).is_nan(), "asin({x:?})");
        assert!(<Float106 as Float>::acos(x).is_nan(), "acos({x:?})");
        assert!(<Float106 as Float>::atanh(x).is_nan(), "atanh({x:?})");
    }
    assert!(<Float106 as Float>::acosh(below).is_nan());
    assert_eq!(<Float106 as Float>::acosh(d(1.0)), d(0.0));
}

#[test]
fn sine_and_cosine_stay_on_the_unit_circle_at_every_magnitude() {
    for e in (0..1023).step_by(31) {
        // A full mantissa in both words, so every bit of the reduction table is reached.
        let x = d(2f64.powi(e)) * (d(4.0) / d(3.0));
        let (s, c) = <Float106 as Float>::sin_cos(x);
        assert!(rel_err(s * s + c * c, d(1.0)) <= TOL, "x = {x:?}");
        // sin 2x = 2 sin x cos x relates two different reductions.
        let twice = <Float106 as Float>::sin(x * 2.0);
        let error = f64::from(<Float106 as Float>::abs(twice - s * c * 2.0));
        assert!(error <= TOL, "sin 2x at x = {x:?}: {error:e}");
    }
}

#[test]
fn ln_1p_of_a_tiny_argument_is_the_argument() {
    // The next term, x²/2, is far below the last bit. The low words are subnormal, with an odd last
    // bit that halving the argument would lose.
    for n in 1..50u64 {
        let hi = 1e-300 * n as f64;
        let x = Float106::new(hi, f64::from_bits(2 * n + 1));
        assert_eq!(<Float106 as Float>::ln_1p(x), x);
        assert_eq!(<Float106 as Float>::ln_1p(-x), -x);
    }
}

#[test]
fn a_subnormal_low_word_does_not_move_the_angle() {
    for x in [1.0, -2.5, 100.0] {
        let want = <Float106 as Float>::sin_cos(d(x));
        for lo in [f64::from_bits(1), -f64::from_bits(1), 1e-310, -1e-310] {
            assert_eq!(<Float106 as Float>::sin_cos(r(x, lo)), want, "{x} + {lo:e}");
        }
    }
}
