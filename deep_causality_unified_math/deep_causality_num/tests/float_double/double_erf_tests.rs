/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `erf` / `erfc` tests for `Float106`.
//!
//! Reference values were computed with mpmath at 60 decimal digits and split into
//! double-double `(hi, lo)` components.

use deep_causality_num::{Float, Float106};

/// Relative tolerance, about 80 units of `2^-106`.
const TOL: f64 = 1e-30;

fn d(x: f64) -> Float106 {
    Float106::from(x)
}

/// Builds a reference `Float106` from its mpmath-derived `(hi, lo)` split.
fn r(hi: f64, lo: f64) -> Float106 {
    Float106::new(hi, lo)
}

/// Asserts `got` matches `want` to a relative tolerance `rel`.
fn assert_close(got: Float106, want: Float106, rel: f64) {
    let diff = <Float106 as Float>::abs(got - want).hi();
    let scale = <Float106 as Float>::abs(want).hi().max(f64::MIN_POSITIVE);
    assert!(
        diff <= rel * scale,
        "relative error {:e} exceeds {:e} (got hi={:e}, want hi={:e})",
        diff / scale,
        rel,
        got.hi(),
        want.hi()
    );
}

// =============================================================================
// erf — reference values (body, |x| < 1.5)
// =============================================================================

#[test]
fn test_erf_small_reference_values() {
    // Inputs are exactly representable in f64 so the reference (computed at the exact
    // decimal) matches `erf(x_f64)`; 0.1 would not be and is deliberately avoided.
    assert_close(
        d(0.25).erf(),
        r(0.27632639016823696, -2.4227076221184163e-17),
        TOL,
    );
    assert_close(
        d(0.5).erf(),
        r(0.5204998778130465, 1.900077467916287e-17),
        TOL,
    );
    assert_close(
        d(1.0).erf(),
        r(0.8427007929497149, -2.4801011789118602e-17),
        TOL,
    );
}

// =============================================================================
// erf — reference values (tail, |x| >= 1.5, computed as 1 - erfc)
// =============================================================================

#[test]
fn test_erf_tail_reference_values() {
    assert_close(
        d(1.5).erf(),
        r(0.9661051464753108, -3.3867031441680696e-17),
        TOL,
    );
    assert_close(
        d(2.0).erf(),
        r(0.9953222650189527, 2.20719858329765e-17),
        TOL,
    );
    assert_close(
        d(3.0).erf(),
        r(0.9999779095030014, 5.363397058636269e-17),
        TOL,
    );
}

// =============================================================================
// erfc — reference values across body and tail
// =============================================================================

#[test]
fn test_erfc_reference_values() {
    assert_close(
        d(0.5).erfc(),
        r(0.4795001221869535, -1.900077467916287e-17),
        TOL,
    );
    assert_close(
        d(1.5).erfc(),
        r(0.033894853524689274, -8.274380778554473e-19),
        TOL,
    );
    assert_close(
        d(2.0).erfc(),
        r(0.004677734981047266, -3.8794238326641256e-19),
        TOL,
    );
}

#[test]
fn test_erfc_tail_no_cancellation() {
    // erfc(6) ≈ 2.15e-17: `1 - erf(6)` would lose every significant digit in f64,
    // so a correct value here proves the tail is computed directly.
    assert_close(
        d(6.0).erfc(),
        r(2.1519736712498913e-17, 3.1898197253599377e-34),
        TOL,
    );
    // Deep tail.
    assert_close(
        d(10.0).erfc(),
        r(2.088487583762545e-45, -1.2006565763501381e-61),
        TOL,
    );
}

// =============================================================================
// Identities and edge cases
// =============================================================================

#[test]
fn test_erf_zero_and_erfc_zero() {
    assert_eq!(d(0.0).erf(), d(0.0));
    assert_eq!(d(0.0).erfc(), d(1.0));
}

#[test]
fn test_erf_is_odd_exactly() {
    for &x in &[0.3, 0.9, 1.7, 4.0] {
        assert_eq!(d(-x).erf(), -d(x).erf());
    }
}

#[test]
fn test_erf_plus_erfc_is_one() {
    for &x in &[-4.0, -1.2, -0.4, 0.0, 0.4, 1.2, 2.5, 6.0] {
        let sum = d(x).erf() + d(x).erfc();
        assert_close(sum, d(1.0), TOL);
    }
}

#[test]
fn test_erf_bounds_and_monotonicity() {
    let xs = [0.0, 0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 5.0];
    let mut prev = d(-1.0).erf();
    for &x in &xs {
        let e = d(x).erf();
        assert!(
            e > prev && e < d(1.0),
            "erf not increasing below 1 at x={}",
            x
        );
        prev = e;
    }
}

#[test]
fn test_erfc_negative_argument_near_two() {
    // erfc(-x) = 2 - erfc(x); for large x this is 2 minus a tiny number.
    let got = d(-6.0).erfc();
    let want = d(2.0) - r(2.1519736712498913e-17, 3.1898197253599377e-34);
    assert_close(got, want, TOL);
}

#[test]
fn test_erf_erfc_nan_propagates() {
    assert!(Float106::nan().erf().is_nan());
    assert!(Float106::nan().erfc().is_nan());
}

/// Both sides of the series/fraction switch at 1.5, arguments held by the low word, and the far
/// tail. mpmath at 2600 bits, `((x_hi, x_lo), (hi, lo))`.
#[test]
fn test_erf_and_erfc_across_the_domain() {
    for ((x_hi, x_lo), (hi, lo)) in [
        (
            (1e-20, 0.0),
            (1.1283791670955125e-20, -8.470037849303888e-38),
        ),
        (
            (1e-25, -3.849486974919184e-42),
            (1.1283791670955125e-25, 5.2830120849697646e-42),
        ),
        ((1.499, 0.0), (0.9659860376518566, 4.349551565662417e-17)),
        ((1.501, 0.0), (0.9662238985078079, 2.1534371844083346e-17)),
        ((-0.75, 0.0), (-0.7111556336535151, -4.69744077164289e-17)),
        ((4.0, 0.0), (0.9999999845827421, 1.44826531920025e-17)),
    ] {
        assert_close(Float106::from_raw(x_hi, x_lo).erf(), r(hi, lo), TOL);
    }
    for ((x_hi, x_lo), (hi, lo)) in [
        ((1e-20, 0.0), (1.0, -1.1283791670955125e-20)),
        (
            (1.499, 0.0),
            (0.034013962348143315, -1.8621522331807974e-18),
        ),
        ((1.501, 0.0), (0.0337761014921921, -7.176901323616598e-19)),
        ((-0.75, 0.0), (1.7111556336535152, -6.404789474608675e-17)),
        ((1.75, 0.0), (0.013328328780817557, -6.145085778436527e-19)),
        ((4.0, 0.0), (1.541725790028002e-08, -1.1417872168371026e-24)),
        (
            (12.5, 0.0),
            (6.231942781979911e-70, -2.9096296702665274e-86),
        ),
        (
            (24.0, 0.0),
            (1.6489825831519335e-252, 2.6521712261247503e-269),
        ),
        (
            (25.0, 0.0),
            (8.300172571196523e-274, -4.0508928147804266e-291),
        ),
    ] {
        // Below the switch erfc is 1 − erf, which costs up to a digit and a half.
        assert_close(Float106::from_raw(x_hi, x_lo).erfc(), r(hi, lo), 4e-30);
    }
}

#[test]
fn test_erf_and_erfc_at_the_ends_of_the_range() {
    let inf = d(f64::INFINITY);
    assert_eq!(inf.erf(), d(1.0));
    assert_eq!((-inf).erf(), d(-1.0));
    assert_eq!(inf.erfc(), d(0.0));
    assert_eq!((-inf).erfc(), d(2.0));
    assert_eq!(d(f64::MAX).erfc(), d(0.0));
    // The last arguments with a value above zero are subnormal (mpmath); one unit is allowed.
    for (x, want) in [(26.8, 2.484962157e-314), (27.2, 1e-323)] {
        let got = d(x).erfc().hi();
        assert!(
            (got - want).abs() <= 5e-324 && got > 0.0,
            "erfc({x}) = {got:e}"
        );
    }
}

#[test]
fn test_erf_keeps_the_sign_of_zero() {
    assert!(d(-0.0).erf().hi().is_sign_negative());
    assert!(d(0.0).erf().hi().is_sign_positive());
}

#[test]
fn test_erfc_where_the_square_rounds_worst() {
    // Arguments whose squares miss the type's grid by almost half a unit. Uncorrected, that error is
    // 1.6e-30 of e^(-x²). mpmath, 2000 bits.
    for ((x_hi, x_lo), (hi, lo)) in [
        (
            (18.221541763046872, -2.826638071104128e-16),
            (1.9667247966015028e-146, 4.3322413164033304e-163),
        ),
        (
            (18.736104720711438, 2.174267913341362e-16),
            (1.0536365701671203e-154, -1.4481066612533825e-171),
        ),
        (
            (19.413941445187973, -5.708493566833522e-18),
            (5.979424829871434e-166, 4.730525500337853e-182),
        ),
        (
            (19.33388830063914, -5.252719214909347e-16),
            (1.3353065449973718e-164, 3.1790533110287097e-181),
        ),
    ] {
        assert_close(r(x_hi, x_lo).erfc(), r(hi, lo), 1e-30);
    }
}

#[test]
fn test_erf_reads_the_low_word_beside_a_zero_high_word() {
    for x in [1e-30, -1e-30] {
        assert_eq!(Float106::from_raw(0.0, x).erf(), d(x).erf(), "x = {x:e}");
    }
}
