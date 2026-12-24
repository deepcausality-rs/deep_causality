/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every real-valued sampler against its closed form, at every scalar.
//!
//! Three instruments, none of which repeats the sampler's own arithmetic:
//!
//! - **Single draws.** A scripted generator supplies the uniform value, and the draw is compared
//!   with the quantile computed by mpmath at 60 digits. The parameters are all different from one
//!   and from each other, so a rate read as a scale, a variance read as a standard deviation or an
//!   exponent read as its reciprocal changes the value.
//! - **The whole shape.** The empirical CDF of a seeded sample is compared with the closed-form CDF
//!   by the Kolmogorov distance, against a bound a correct sampler exceeds with probability below
//!   `1e-9`.
//! - **Extreme words.** The smallest and largest uniform draws, which no seeded sample reaches.

use deep_causality_algebra::Real;
use deep_causality_num::{BFloat16, Float106, ToPrimitive, lift};
use deep_causality_rand::Distribution;
use deep_causality_stats::utils_tests::sampling::{
    SUITE_SEED, ScriptedRng, ZeroRng, expect_accepted, ks_bound, ks_distance, moments,
    sorted_draws, unit_word,
};
use deep_causality_stats::{
    Cauchy, Exponential, LogNormal, Normal, Open01, OpenClosed01, RandScalar, StandardNormal,
    StandardUniform, Weibull,
};

/// Draws per check at a hardware float, and at a software one, whose elementary functions are slower.
const N: u64 = 20_000;
const N_SOFT: u64 = 10_000;

fn low<T: ToPrimitive>(v: T) -> f64 {
    v.to_f64().expect("every supported scalar lowers to f64")
}

/// The words that make a uniform draw at `T` equal `u` exactly: one that carries `u`, then zeros
/// for the further words a wide scalar takes.
fn words_for<T: RandScalar>(us: &[f64]) -> Vec<u64> {
    let per_draw = if lift::<T>(f64::EPSILON / 2.0) > T::epsilon() {
        2
    } else {
        1
    };
    us.iter()
        .flat_map(|&u| [unit_word(u), 0].into_iter().take(per_draw))
        .collect()
}

/// One draw at `T` from the uniform values `us`, with every scripted word consumed.
fn draw_at<T: RandScalar, D: Distribution<T>>(d: &D, us: &[f64]) -> T {
    let words = words_for::<T>(us);
    let mut rng = ScriptedRng::new(&words);
    let x = d.sample(&mut rng);
    assert_eq!(rng.drawn(), words.len(), "the draw left scripted words");
    x
}

// ---------------------------------------------------------------------------------------------
// Single draws against mpmath
// ---------------------------------------------------------------------------------------------

/// `ulps` is the relative tolerance in units of the scalar's epsilon. A draw is a handful of
/// elementary functions, each good to about an ulp, whose rounded arguments amplify the error by
/// at most the size of the argument.
fn check_single_draws<T: RandScalar + ToPrimitive>(scalar: &str, ulps: f64) {
    let close = |got: T, (hi, lo): (f64, f64), what: &str| {
        let want = lift::<T>(hi) + lift::<T>(lo);
        let error = low((got - want).abs() / want.abs());
        let tol = ulps * low(T::epsilon());
        assert!(
            error <= tol,
            "{scalar} {what}: got {}, want {hi}, relative error {error:e} > {tol:e}",
            low(got)
        );
    };
    let (m, s) = (lift::<T>(-1.5), lift::<T>(0.75));

    let d = expect_accepted(Exponential::new(lift::<T>(3.0)), "rate 3");
    close(draw_at(&d, &[0.1875]), EXPONENTIAL, "Exponential(3)");

    let d = expect_accepted(Weibull::new(lift::<T>(3.0), lift::<T>(2.0)), "k 3, l 2");
    close(draw_at(&d, &[0.1875]), WEIBULL, "Weibull(3, 2)");

    let d = expect_accepted(Cauchy::new(m, s), "Cauchy(-1.5, 0.75)");
    close(draw_at(&d, &[0.1875]), CAUCHY_LOWER, "Cauchy lower");
    close(draw_at(&d, &[0.8125]), CAUCHY_UPPER, "Cauchy upper");

    // Box–Muller takes the radius from the first uniform value and the angle from the second.
    for (u2, z, normal, log_normal) in NORMALS {
        let us = [0.1875, u2];
        close(draw_at(&StandardNormal, &us), z, "StandardNormal");
        let d = Normal::new(m, s).expect("Normal(-1.5, 0.75)");
        close(draw_at(&d, &us), normal, "Normal(-1.5, 0.75)");
        let d = expect_accepted(LogNormal::new(lift::<T>(0.5), s), "LogNormal(0.5, 0.75)");
        close(draw_at(&d, &us), log_normal, "LogNormal(0.5, 0.75)");
    }
}

/// Each reference is a double-double `(high, low)` pair from mpmath at 60 digits.
///
/// `−ln(3/16)/3`.
const EXPONENTIAL: (f64, f64) = (0.5579921445238906, -4.9864020827893227e-17);
/// `2·(−ln(3/16))^{1/3}`.
const WEIBULL: (f64, f64) = (2.3747238219842703, 7.488779486247933e-17);
/// `−1.5 + 0.75·tan(π(3/16 − 1/2))` and the same at `13/16`.
const CAUCHY_LOWER: (f64, f64) = (-2.6224543219991165, -2.1883921036096078e-16);
const CAUCHY_UPPER: (f64, f64) = (-0.37754567800088323, -3.2053945640705377e-18);
/// `(u₂, z, −1.5 + 0.75·z, e^{0.5 + 0.75·z})` for `z = √(−2 ln(3/16))·cos(2π·u₂)`.
type NormalRow = (f64, (f64, f64), (f64, f64), (f64, f64));
const NORMALS: [NormalRow; 2] = [
    (
        0.3125,
        (-0.7002116436097521, 4.9753902995489686e-17),
        (-2.025158732707314, 1.4833772970913293e-16),
        (0.9751551107318657, 1.558833604650528e-17),
    ),
    (
        0.4375,
        (-1.6904604465342195, -2.4710383652142477e-17),
        (-2.7678453349006644, -1.8506624143288035e-16),
        (0.46401178197040316, 2.2928835106619593e-17),
    ),
];

#[test]
fn single_draws_match_the_exact_quantile_at_every_scalar() {
    check_single_draws::<BFloat16>("BFloat16", 8.0);
    check_single_draws::<f32>("f32", 8.0);
    check_single_draws::<f64>("f64", 8.0);
    // 40 epsilon is 2e-30: fourteen digits beyond f64.
    check_single_draws::<Float106>("Float106", 40.0);
}

// ---------------------------------------------------------------------------------------------
// The whole shape
// ---------------------------------------------------------------------------------------------

/// The standard-normal CDF, from the double-double error function of the numeric tower.
fn phi(x: f64) -> f64 {
    (Float106::from(0.5) * (-Float106::from(x) / Float106::from(2.0).sqrt()).erfc()).to_f64()
}

/// `cell` is the probability a rounding cell of the scalar can hold, which displaces an empirical
/// CDF from the continuous one by up to that much. It is negligible except at `BFloat16`.
fn check_shapes<T: RandScalar + ToPrimitive>(scalar: &str, n: u64, cell: f64) {
    fn distance<T: ToPrimitive, D: Distribution<T>>(
        d: &D,
        n: u64,
        cdf: impl Fn(f64) -> f64,
    ) -> f64 {
        ks_distance(&sorted_draws::<T, _>(d, n, SUITE_SEED), &cdf, &cdf)
    }
    let bound = ks_bound(n as usize) + cell;
    let check = |distance: f64, what: &str| {
        assert!(
            distance <= bound,
            "{scalar} {what}: Kolmogorov distance {distance} exceeds {bound}"
        );
    };

    check(
        distance::<T, _>(&StandardUniform, n, |x| x),
        "StandardUniform",
    );
    check(distance::<T, _>(&Open01, n, |x| x), "Open01");
    check(distance::<T, _>(&OpenClosed01, n, |x| x), "OpenClosed01");
    check(distance::<T, _>(&StandardNormal, n, phi), "StandardNormal");

    let (m, s) = (lift::<T>(-1.5), lift::<T>(0.75));
    let d = Normal::new(m, s).expect("Normal(-1.5, 0.75)");
    check(
        distance::<T, _>(&d, n, |x| phi((x + 1.5) / 0.75)),
        "Normal(-1.5, 0.75)",
    );
    let d = expect_accepted(LogNormal::new(lift::<T>(0.5), s), "LogNormal(0.5, 0.75)");
    check(
        distance::<T, _>(&d, n, |x| phi((x.ln() - 0.5) / 0.75)),
        "LogNormal(0.5, 0.75)",
    );
    let d = expect_accepted(Exponential::new(lift::<T>(3.0)), "rate 3");
    check(
        distance::<T, _>(&d, n, |x| -(-3.0 * x).exp_m1()),
        "Exponential(3)",
    );
    let d = expect_accepted(Weibull::new(lift::<T>(3.0), lift::<T>(2.0)), "k 3, l 2");
    check(
        distance::<T, _>(&d, n, |x| -(-(x / 2.0).powi(3)).exp_m1()),
        "Weibull(3, 2)",
    );
    let d = expect_accepted(Cauchy::new(m, s), "Cauchy(-1.5, 0.75)");
    check(
        distance::<T, _>(&d, n, |x| {
            0.5 + ((x + 1.5) / 0.75).atan() / std::f64::consts::PI
        }),
        "Cauchy(-1.5, 0.75)",
    );
}

#[test]
fn every_sample_follows_its_closed_form_cdf_at_every_scalar() {
    // A BFloat16 value is rounded by up to 2^-8 of itself, and x times the density is below one
    // half for each of these except Weibull(3, 2), where it reaches 1.1. The uniform draw behind it
    // is rounded by as much again, and u - 1/2 likewise.
    check_shapes::<BFloat16>("BFloat16", N, 0.01);
    check_shapes::<f32>("f32", N, 0.0);
    check_shapes::<f64>("f64", N, 0.0);
    check_shapes::<Float106>("Float106", N_SOFT, 0.0);
}

/// Mean and variance within five standard errors, a two-sided false-alarm rate of `6e-7` each.
///
/// The standard error of the mean is `σ/√n` and that of the variance `σ²·√((κ − 1)/n)`, with `κ`
/// the kurtosis: 3 for the normal, 9 for the exponential.
fn check_moments<T: RandScalar + ToPrimitive>(scalar: &str, n: u64) {
    let root_n = (n as f64).sqrt();
    let check = |(mean, var): (f64, f64), want: (f64, f64), kurtosis: f64, what: &str| {
        let mean_errors = (mean - want.0).abs() / (want.1.sqrt() / root_n);
        let var_errors = (var - want.1).abs() / (want.1 * (kurtosis - 1.0).sqrt() / root_n);
        assert!(
            mean_errors < 5.0,
            "{scalar} {what}: mean {mean}, {mean_errors} errors off"
        );
        assert!(
            var_errors < 5.0,
            "{scalar} {what}: variance {var}, {var_errors} errors off"
        );
    };
    let d = Normal::new(lift::<T>(-1.5), lift::<T>(0.75)).expect("Normal(-1.5, 0.75)");
    check(
        moments::<T, _>(&d, n, SUITE_SEED),
        (-1.5, 0.5625),
        3.0,
        "Normal(-1.5, 0.75)",
    );
    let d = expect_accepted(Exponential::new(lift::<T>(3.0)), "rate 3");
    check(
        moments::<T, _>(&d, n, SUITE_SEED),
        (1.0 / 3.0, 1.0 / 9.0),
        9.0,
        "Exponential(3)",
    );
}

#[test]
fn means_and_variances_lie_within_five_standard_errors() {
    check_moments::<f32>("f32", N);
    check_moments::<f64>("f64", N);
    check_moments::<Float106>("Float106", N_SOFT);
}

// ---------------------------------------------------------------------------------------------
// Extreme words
// ---------------------------------------------------------------------------------------------

/// Draws from the two ends of the uniform range stay strictly inside every support.
///
/// The words are the smallest uniform value above zero, `2^-53`, and the largest below one the
/// scalar holds. All-one words stand in front of the latter: a narrow scalar rounds them to one
/// and must redraw.
fn check_extremes<T: RandScalar + ToPrimitive>(scalar: &str) {
    let tiny = 2f64.powi(-53);
    let top = low(T::one() - T::epsilon() / lift(2.0)).min(1.0 - tiny);
    let check = |x: T, inside: &dyn Fn(f64) -> bool, what: &str| {
        let x = low(x);
        assert!(
            x.is_finite() && inside(x),
            "{scalar} {what}: drew {x}, outside the support"
        );
    };
    let positive = |x: f64| x > 0.0;
    let anywhere = |_: f64| true;

    let exponential = expect_accepted(Exponential::new(lift::<T>(3.0)), "rate 3");
    let weibull = expect_accepted(Weibull::new(lift::<T>(3.0), lift::<T>(2.0)), "k 3, l 2");
    let cauchy = expect_accepted(Cauchy::new(lift::<T>(-1.5), lift::<T>(0.75)), "Cauchy");
    let log_normal = expect_accepted(LogNormal::new(lift::<T>(0.5), lift::<T>(0.75)), "LogNormal");
    for u in [tiny, top] {
        check(draw_at(&Open01, &[u]), &|x| x > 0.0 && x < 1.0, "Open01");
        check(
            draw_at(&OpenClosed01, &[u]),
            &|x| x > 0.0 && x <= 1.0,
            "OpenClosed01",
        );
        check(draw_at(&exponential, &[u]), &positive, "Exponential");
        check(draw_at(&weibull, &[u]), &positive, "Weibull");
        check(draw_at(&cauchy, &[u]), &anywhere, "Cauchy");
        for angle in [0.0, tiny, 0.25, 0.5, top] {
            check(
                draw_at(&StandardNormal, &[u, angle]),
                &|z| z.abs() < 8.6,
                "StandardNormal",
            );
            check(draw_at(&log_normal, &[u, angle]), &positive, "LogNormal");
        }
    }

    // The largest radius is sqrt(2 ln 2^53) = 8.5717, reached with both signs.
    let up = low(draw_at::<T, _>(&StandardNormal, &[tiny, 0.0]));
    let down = low(draw_at::<T, _>(&StandardNormal, &[tiny, 0.5]));
    let tol = 4.0 * low(T::epsilon()) * 8.6;
    assert!(
        (up - 8.571674348652905).abs() <= tol + 1e-14,
        "{scalar}: {up}"
    );
    assert!(
        (down + 8.571674348652905).abs() <= tol + 1e-14,
        "{scalar}: {down}"
    );
}

#[test]
fn draws_from_extreme_words_stay_inside_the_support() {
    check_extremes::<BFloat16>("BFloat16");
    check_extremes::<f32>("f32");
    check_extremes::<f64>("f64");
    check_extremes::<Float106>("Float106");
}

/// A zero uniform value is redrawn before it reaches a logarithm: the draw is the one the next
/// value gives, and both were consumed.
fn check_zero_is_redrawn<T: RandScalar + ToPrimitive>(scalar: &str) {
    let same = |after_zero: T, direct: T, what: &str| {
        assert!(
            after_zero == direct,
            "{scalar} {what}: {} after a zero draw, {} without it",
            low(after_zero),
            low(direct)
        );
    };
    same(draw_at(&Open01, &[0.0, 0.25]), lift(0.25), "Open01");
    let d = expect_accepted(Exponential::new(lift::<T>(3.0)), "rate 3");
    same(
        draw_at(&d, &[0.0, 0.25]),
        draw_at(&d, &[0.25]),
        "Exponential",
    );
    let d = expect_accepted(Weibull::new(lift::<T>(3.0), lift::<T>(2.0)), "k 3, l 2");
    same(draw_at(&d, &[0.0, 0.25]), draw_at(&d, &[0.25]), "Weibull");
    same(
        draw_at(&StandardNormal, &[0.0, 0.25, 0.125]),
        draw_at(&StandardNormal, &[0.25, 0.125]),
        "StandardNormal",
    );
}

#[test]
fn a_zero_draw_never_reaches_a_logarithm() {
    check_zero_is_redrawn::<BFloat16>("BFloat16");
    check_zero_is_redrawn::<f32>("f32");
    check_zero_is_redrawn::<f64>("f64");
    check_zero_is_redrawn::<Float106>("Float106");
}

/// A uniform value of one is outside `[0, 1)`, and a narrow scalar rounds an all-one word to it.
#[test]
fn a_draw_that_rounds_to_one_is_redrawn_at_a_narrow_scalar() {
    fn check<T: RandScalar + ToPrimitive>(scalar: &str) {
        let mut rng = ScriptedRng::new(&[u64::MAX, unit_word(0.375)]);
        let u: T = StandardUniform.sample(&mut rng);
        assert_eq!(low(u), 0.375, "{scalar}");
        assert_eq!(rng.drawn(), 2, "{scalar}: the all-one word was kept");
    }
    check::<BFloat16>("BFloat16");
    check::<f32>("f32");

    let u: f64 = StandardUniform.sample(&mut ScriptedRng::new(&[u64::MAX]));
    assert_eq!(u, 1.0 - 2f64.powi(-53), "f64 holds the value below one");
}

/// The Cauchy quantile is increasing, so the lowest uniform value gives the lowest draw.
///
/// At `f32` the rounded `π` lies above `π`, and `−π/2` lies past the pole of the tangent.
#[test]
fn the_lowest_cauchy_draw_is_in_the_lower_tail_at_every_scalar() {
    fn check<T: RandScalar + ToPrimitive>(scalar: &str) {
        let d = expect_accepted(Cauchy::new(lift::<T>(-1.5), lift::<T>(0.75)), "Cauchy");
        let lowest = low(d.sample(&mut ZeroRng));
        // Nothing below the 2^-8 quantile -62.6 is closer to the location than that.
        assert!(
            lowest.is_finite() && lowest < -62.6,
            "{scalar}: u = 0 gave {lowest}"
        );
        let next = low(draw_at::<T, _>(&d, &[2f64.powi(-8)]));
        assert!(lowest < next, "{scalar}: {lowest} is not below {next}");
    }
    check::<BFloat16>("BFloat16");
    check::<f32>("f32");
    check::<f64>("f64");
    check::<Float106>("Float106");
}
