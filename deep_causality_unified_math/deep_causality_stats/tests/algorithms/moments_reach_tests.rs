/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Scale and shift laws of the moments over the whole range of each scalar.
//!
//! The per-scalar suites pin values at ordinary magnitudes. These cases take one hand-computed
//! sample and move it: by every power of two the type holds, and by an offset at which the spacing
//! of the type is the spacing of the data. The answers follow from `std(k·x) = |k|·std(x)` and
//! `var(x + c) = var(x)`, so no case needs an oracle.

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive, lift};
use deep_causality_stats::utils_tests::lift_array;
use deep_causality_stats::utils_tests::precision::{BF16, F32, F64, F106, Prec};
use deep_causality_stats::{
    MeanAccumulator, mean, population_std_dev, population_variance, std_dev, variance,
};

fn assert_relative<T: RealField + FromPrimitive + Debug>(got: T, want: T, tol: f64, what: &str) {
    assert!(
        (got - want).abs() <= lift::<T>(tol) * want.abs(),
        "{what}: got {got:?}, want {want:?} within {tol:e} relative"
    );
}

/// `[1, 3, 5]` has squared deviations `4 + 0 + 4`, so its standard deviation is `√(8/2) = 2`, and
/// `[1, 5]` has the population standard deviation `√(8/2) = 2`.
///
/// Every quantity on the way is a power of two times the scale, so the answers are exact. The
/// variance is the square of the answer and leaves the type over half of this range.
fn check_std_dev_at_every_scale<T: RealField + FromPrimitive + Debug>(lo: i32, hi: i32) {
    for e in lo..=hi {
        let s = lift::<T>(2f64.powi(e));
        let three: Vec<T> = lift_array::<T>(&[1.0, 3.0, 5.0])
            .iter()
            .map(|&x| x * s)
            .collect();
        let want = lift::<T>(2.0) * s;
        assert_eq!(
            std_dev(&three).expect("three observations are enough"),
            want,
            "std_dev([1, 3, 5]·2^{e}) is 2·2^{e}"
        );
        assert_eq!(
            population_std_dev(&[three[0], three[2]]).expect("a population of two"),
            want,
            "population_std_dev([1, 5]·2^{e}) is 2·2^{e}"
        );
    }
}

#[test]
fn test_std_dev_is_scale_equivariant_over_the_whole_exponent_range() {
    check_std_dev_at_every_scale::<BFloat16>(-126, 125);
    check_std_dev_at_every_scale::<f32>(-126, 125);
    check_std_dev_at_every_scale::<f64>(-1022, 1021);
    check_std_dev_at_every_scale::<Float106>(-1022, 1021);
}

/// The two divisors at a scale where the variance has left the type at either end.
///
/// `[2, 4, 4, 4, 5, 5, 7, 9]` has `Σd² = 32`, so the sample form is `√(32/7) = 2.138089935299395`
/// and the population form is `√(32/8) = 2`.
fn check_divisors_beyond_the_reach_of_the_variance<T: RealField + FromPrimitive + Debug>(
    exponents: [i32; 2],
    tol: f64,
) {
    for e in exponents {
        let s = lift::<T>(2f64.powi(e));
        let xs: Vec<T> = lift_array::<T>(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0])
            .iter()
            .map(|&x| x * s)
            .collect();
        assert_relative(
            std_dev(&xs).expect("eight observations") / s,
            lift::<T>(2.138_089_935_299_395),
            tol,
            "the sample form divides by n − 1",
        );
        assert_relative(
            population_std_dev(&xs).expect("eight observations") / s,
            lift::<T>(2.0),
            tol,
            "the population form divides by n",
        );
    }
}

#[test]
fn test_the_two_divisors_differ_beyond_the_reach_of_the_variance() {
    check_divisors_beyond_the_reach_of_the_variance::<BFloat16>([-100, 100], BF16.literal);
    check_divisors_beyond_the_reach_of_the_variance::<f32>([-100, 100], F32.literal);
    check_divisors_beyond_the_reach_of_the_variance::<f64>([-900, 900], F64.literal);
    check_divisors_beyond_the_reach_of_the_variance::<Float106>([-900, 900], F106.literal);
}

/// Translation by `c = 2/ε`, where neighbouring values of the type are 2 apart.
///
/// The shift is exact on even integers, so `var(x + c) = var(x)` is a statement about the
/// arithmetic alone. The mean is the odd or fractional number the type cannot hold there:
/// * `[0, 2]`: deviations `∓1`, variance `2/1 = 2`, population variance `2/2 = 1`.
/// * `[0, 2, 4, 10]`: mean 4, deviations `−4, −2, 0, 6`, `Σd² = 56`, variance `56/3`.
/// * `[0, 0, 2]`: mean `2/3`, `Σd² = 4/9 + 4/9 + 16/9 = 8/3`, variance `4/3`.
fn check_translation_at_the_spacing_of_the_type<T: RealField + FromPrimitive + Debug>(tol: f64) {
    let c = lift::<T>(2.0) / T::epsilon();
    let shifted = |xs: &[f64]| -> Vec<T> { xs.iter().map(|&x| c + lift::<T>(x)).collect() };
    let three = lift::<T>(3.0);

    let pair = shifted(&[0.0, 2.0]);
    assert!(pair[0] < pair[1], "the shift keeps the observations apart");
    assert_relative(
        variance(&pair).expect("two observations"),
        lift(2.0),
        tol,
        "var([0, 2] + c)",
    );
    assert_relative(
        population_variance(&pair).expect("two observations"),
        lift(1.0),
        tol,
        "population var([0, 2] + c)",
    );
    assert_relative(
        variance(&shifted(&[0.0, 2.0, 4.0, 10.0])).expect("four observations"),
        lift::<T>(56.0) / three,
        tol,
        "var([0, 2, 4, 10] + c)",
    );
    assert_relative(
        variance(&shifted(&[0.0, 0.0, 2.0])).expect("three observations"),
        lift::<T>(4.0) / three,
        tol,
        "var([0, 0, 2] + c)",
    );
}

#[test]
fn test_variance_is_translation_invariant_at_the_spacing_of_the_type() {
    check_translation_at_the_spacing_of_the_type::<BFloat16>(BF16.native);
    check_translation_at_the_spacing_of_the_type::<f32>(F32.native);
    check_translation_at_the_spacing_of_the_type::<f64>(F64.native);
    check_translation_at_the_spacing_of_the_type::<Float106>(F106.native);
}

/// A variance the type holds, over squares it does not, where the two divisors differ.
///
/// `[−v, 0, v]` with `v = 0.8·√M` has `Σd² = 2v² = 1.28·M`. The corrected variance is `2v²/2 = v²`
/// and the population variance is `2v²/3`.
fn check_variance_over_an_overflowing_sum<T: RealField + FromPrimitive + Debug>(p: Prec) {
    let v = lift::<T>(p.max_finite).sqrt() * lift::<T>(0.8);
    let xs = [-v, lift(0.0), v];
    assert_relative(
        variance(&xs).expect("three observations"),
        v * v,
        p.native,
        "var([-v, 0, v])",
    );
    assert_relative(
        population_variance(&xs).expect("three observations"),
        v * v / lift::<T>(1.5),
        p.native,
        "population var([-v, 0, v])",
    );
}

#[test]
fn test_a_variance_is_returned_where_its_sum_of_squares_overflows() {
    check_variance_over_an_overflowing_sum::<BFloat16>(BF16);
    check_variance_over_an_overflowing_sum::<f32>(F32);
    check_variance_over_an_overflowing_sum::<f64>(F64);
    check_variance_over_an_overflowing_sum::<Float106>(F106);
}

/// A sample with an infinity or a NaN has no spread, and none is reported.
#[test]
fn test_a_non_finite_sample_has_no_standard_deviation() {
    for xs in [
        [f64::INFINITY, 1.0, 2.0],
        [1.0, f64::NEG_INFINITY, 2.0],
        [f64::INFINITY, f64::NEG_INFINITY, 0.0],
        [1.0, 2.0, f64::NAN],
    ] {
        assert!(std_dev(&xs).expect("three observations").is_nan());
        assert!(
            population_std_dev(&xs)
                .expect("three observations")
                .is_nan()
        );
    }
}

/// The offset of the previous case together with a scale at which the variance leaves the type.
///
/// `[c, c + 2]·s` has the standard deviation `√2·s`, and the mean is not a value of the type.
fn check_offset_and_scale_together<T: RealField + FromPrimitive + Debug>(
    exponents: [i32; 2],
    tol: f64,
) {
    let c = lift::<T>(2.0) / T::epsilon();
    for e in exponents {
        let s = lift::<T>(2f64.powi(e));
        let xs = [c * s, (c + lift::<T>(2.0)) * s];
        assert_relative(
            std_dev(&xs).expect("two observations"),
            lift::<T>(2.0).sqrt() * s,
            tol,
            "std_dev([c, c + 2]·s)",
        );
    }
}

#[test]
fn test_std_dev_at_a_large_offset_beyond_the_reach_of_the_variance() {
    check_offset_and_scale_together::<BFloat16>([-100, 100], BF16.native);
    check_offset_and_scale_together::<f32>([-100, 100], F32.native);
    check_offset_and_scale_together::<f64>([-900, 900], F64.native);
    check_offset_and_scale_together::<Float106>([-800, 800], F106.native);
}

/// Observations at both ends of the type, where a deviation from the mean is itself too large.
///
/// `[M, M, −M]` has mean `M/3` and deviations `2M/3, 2M/3, −4M/3`, so `Σd² = 24M²/9`. The
/// variances are of order `M²` and saturate. The population standard deviation is
/// `M·√(8/9) = 0.9428090415820634·M`, which the type holds; the sample one is `M·√(4/3)`, which it
/// does not.
fn check_both_ends_of_the_type<T: RealField + FromPrimitive + Debug>(p: Prec) {
    let m = lift::<T>(p.max_finite);
    let infinity = lift::<T>(f64::INFINITY);
    for xs in [[m, m, -m], [-m, m, m]] {
        assert_eq!(variance(&xs).expect("three observations"), infinity);
        assert_eq!(
            population_variance(&xs).expect("three observations"),
            infinity
        );
        assert_eq!(std_dev(&xs).expect("three observations"), infinity);
        assert_relative(
            population_std_dev(&xs).expect("three observations") / m,
            lift::<T>(0.942_809_041_582_063_4),
            p.literal,
            "population_std_dev([M, M, −M])",
        );
    }
}

#[test]
fn test_deviations_that_leave_the_type_are_never_a_nan() {
    check_both_ends_of_the_type::<BFloat16>(BF16);
    check_both_ends_of_the_type::<f32>(F32);
    check_both_ends_of_the_type::<f64>(F64);
    check_both_ends_of_the_type::<Float106>(F106);
}

/// One observation: a population of one has no spread, whatever the observation is.
#[test]
fn test_a_population_of_one_has_no_spread() {
    for x in [0.1_f64, -7.5, f64::MAX, f64::MIN_POSITIVE] {
        assert_eq!(population_variance(&[x]).expect("a population of one"), 0.0);
        assert_eq!(population_std_dev(&[x]).expect("a population of one"), 0.0);
    }
}

/// The accumulator reports the mean of what it has seen at every length, including the lengths
/// around a power of two where the arrangement of the partial sums changes.
///
/// The mean of `1..=n` is `(n + 1)/2`, exact at `f64`.
#[test]
fn test_the_accumulator_is_the_mean_at_every_length() {
    let mut acc = MeanAccumulator::<f64>::default();
    let mut seen = Vec::new();
    for n in 1..=130usize {
        acc.push(n as f64);
        seen.push(n as f64);
        let want = (n as f64 + 1.0) / 2.0;
        assert_eq!(acc.count(), n);
        assert_eq!(acc.mean().expect("at least one observation"), want);
        assert_eq!(mean(&seen).expect("at least one observation"), want);
    }
}
