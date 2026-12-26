/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Slopes that the scalar represents while an intermediate product or quotient does not.
//!
//! A slope is linear in the seeds and every operand here is a small integer times a power of two,
//! so the expected values follow by hand from the exponents. `top` is an exponent close to the
//! largest one of the scalar, and the cases are stated in fractions of it.

use core::fmt::Debug;
use deep_causality_algebra::{Real, Scalar};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_num_dual::Dual;

fn lift<T: FromPrimitive>(x: f64) -> T {
    T::from_f64(x).expect("every scalar here represents the value")
}

/// `m · 2^k`, exact in every scalar whose range holds it.
fn scaled<T: FromPrimitive>(m: f64, k: i32) -> T {
    lift(m * 2f64.powi(k))
}

/// Relative agreement to `ulps` units of `ε`.
fn assert_near<T: Scalar + Debug>(got: T, want: T, ulps: f64, what: &str) {
    assert!(
        (got - want).abs() <= lift::<T>(ulps) * T::epsilon() * want.abs(),
        "{what}: got {got:?}, want {want:?}"
    );
}

/// The cases for a scalar with normal values from `2^-top` to `2^(top + 1)`.
fn check_division<T: Scalar + Debug>(top: i32) {
    let p = |m: f64, k: i32| scaled::<T>(m, k);
    let slope = |a, b, c, d| (Dual::new(a, b) / Dual::new(c, d)).derivative();
    let zero = T::zero();

    // −a·d/c², with a/c·d above the range.
    let k = top / 2 + 4;
    let got = slope(p(3.0, k), zero, p(1.0, 8), p(5.0, k));
    assert_near(got, p(-15.0, 2 * k - 16), 8.0, "a/c·d overflows");

    // −a·d/c², with a/c·d below the range.
    let (a, c, d) = (-top + 10, -top / 2, -top + 10);
    let got = slope(p(3.0, a), zero, p(1.0, c), p(5.0, d));
    assert_near(got, p(-15.0, a + d - 2 * c), 8.0, "a/c·d underflows");

    // (b − a/c·d)/c with both terms of the numerator at 2^(top + 1) and c = 2⁴.
    let got = slope(p(1.0, 4), p(1.0, top + 1), p(1.0, 4), p(-1.0, top + 1));
    assert_near(got, p(1.0, top - 2), 8.0, "the numerator overflows");

    // (3.5 − 4)·2^top / 2^-2, where a/c·d, b/c and a·d/c² are above the range.
    let got = slope(p(1.0, 0), p(1.75, top + 1), p(1.0, -2), p(1.0, top));
    assert_near(got, p(-1.0, top + 1), 64.0, "both terms overflow");
}

#[test]
fn division_slope_is_finite_where_an_intermediate_is_not() {
    check_division::<f32>(126);
    check_division::<f64>(1022);
    check_division::<BFloat16>(126);
    check_division::<Float106>(1022);
}

/// The slope of a quotient that is itself beyond the range is infinite with its sign, and it is
/// zero where the two terms are equal.
#[test]
fn division_slope_beyond_the_range() {
    let big = 2f64.powi(1000);
    let tiny = 2f64.powi(-1000);
    let slope = |a, b, c, d| (Dual::new(a, b) / Dual::new(c, d)).derivative();
    assert_eq!(slope(big, 0.0, tiny, 1.0), f64::NEG_INFINITY);
    assert_eq!(slope(1.0, 3.0 * big, tiny, big * tiny), f64::INFINITY);
    assert_eq!(slope(1.0, big, tiny, 3.0), f64::NEG_INFINITY);
    // b/c = 2^1130 and a·d/c² = 2^1060, where a/c is above the range.
    let (c, d) = (2f64.powi(-515) * 2f64.powi(-515), tiny);
    assert_eq!(slope(1.0, 2f64.powi(100), c, d), f64::INFINITY);
    // b/c = 2^2000 and a·d/c² = 2^2000.
    assert_eq!(slope(1.0, big, tiny, 1.0), 0.0);
}

/// The second derivative of `a / x` is `2a/x³`, here with the first-order product out of range.
#[test]
fn nested_division_keeps_the_second_derivative() {
    for (a, x) in [(600, 200), (-600, -200), (900, 100), (0, 300)] {
        let v = Dual::new(Dual::variable(2f64.powi(x)), Dual::constant(1.0));
        let y = Dual::constant(Dual::constant(2f64.powi(a))) / v;
        assert_eq!(y.re.re, 2f64.powi(a - x));
        assert_near(y.du.re, -(2f64.powi(a - 2 * x)), 8.0, "first");
        assert_near(y.du.du, 2f64.powi(a - 3 * x + 1), 16.0, "second");
    }
    // a/x = 2^910 and a seed of 2^200 put the product at 2^1110.
    let v = Dual::new(
        Dual::variable(2f64.powi(100)),
        Dual::constant(2f64.powi(200)),
    );
    let y = Dual::constant(Dual::constant(2f64.powi(1010))) / v;
    assert_near(y.du.re, -(2f64.powi(1010)), 8.0, "seeded first");
    assert_near(y.du.du, 2f64.powi(911), 16.0, "seeded second");
}

/// `d(xⁿ) = xⁿ·(n·dx/x + ln x·dn)`. At `x = 2^j` with `n = 1` the bracket is `dx/x + j·ln 2·dn`,
/// and seeds near the largest value put each term above the range with opposite signs.
#[test]
fn powf_terms_that_overflow_can_cancel() {
    fn check<T: Scalar + Debug>(top: i32) {
        let p = |m: f64, k: i32| scaled::<T>(m, k);
        let two = T::one() + T::one();
        // x² at x = 2 with dx = 2^top·1.5 and dn = −2^top:
        // 4·(1.5 − ln 2)·2^top is above the range, 4·(1.5 − 2 ln 2)·2^top = 0.4548·2^top is not.
        let y = Dual::new(two, p(1.5, top)).powf(Dual::new(two, p(-1.0, top + 1)));
        let bracket = lift::<T>(1.5) - two * two.ln();
        // The bracket cancels to a thirteenth of its terms.
        assert_near(
            y.derivative(),
            two * two * bracket * p(1.0, top),
            120.0,
            "x^2",
        );
        assert_eq!(y.value(), two * two);
    }
    check::<f32>(126);
    check::<f64>(1022);
    check::<Float106>(1022);
}

/// Terms above the range that do not cancel leave the infinity of the larger one.
#[test]
fn powf_slope_beyond_the_range_has_the_sign_of_the_larger_term() {
    let big = 2f64.powi(1010);
    let x = 2f64.powi(100);
    let slope = |dx, dn| Dual::new(x, dx).powf(Dual::new(2.0, dn)).derivative();
    // 2x·dx = 2^1111 against x²·ln x·dn = 69·2^1210.
    assert_eq!(slope(big, -big), f64::NEG_INFINITY);
    assert_eq!(slope(-big, big), f64::INFINITY);
    assert_eq!(slope(big, -1e-60 * big), f64::INFINITY);
    assert_eq!(slope(big, big), f64::INFINITY);
    assert_eq!(slope(big, 0.0), f64::INFINITY);
}

/// The slopes of the logarithm to a variable base cancel at `x = b`: `d(log_b x) = (dx − dx)/…`.
#[test]
fn log_terms_that_overflow_can_cancel() {
    fn check<T: Scalar + Debug>(top: i32) {
        let p = |m: f64, k: i32| scaled::<T>(m, k);
        let quarter = p(1.0, -2);
        // At x = b the value is 1 and the slope (dx − db)/(b·ln b), with dx/x = 5·2^top.
        let y = Dual::new(quarter, p(1.25, top)).log(Dual::new(quarter, p(1.125, top)));
        let want = p(0.5, top) / quarter.ln();
        assert_near(y.derivative(), want, 200.0, "log");
    }
    check::<f32>(126);
    check::<f64>(1022);
    check::<Float106>(1022);
}

/// `d atan x = dx/x²` where `x²` is above the range.
#[test]
fn atan_slope_where_the_square_overflows() {
    fn check<T: Scalar + Debug>(top: i32) {
        let k = top * 2 / 3;
        let y = Dual::new(scaled::<T>(1.0, k), scaled::<T>(3.0, top - 2)).atan();
        assert_near(y.derivative(), scaled(3.0, top - 2 - 2 * k), 8.0, "atan");
    }
    check::<f32>(126);
    check::<f64>(1022);
    check::<BFloat16>(126);
    check::<Float106>(1022);
}

/// `d atan2(y, x) = (x·dy − y·dx)/(x² + y²)` with products of coordinate and seed out of range.
#[test]
fn atan2_slope_where_a_product_leaves_the_range() {
    fn check<T: Scalar + Debug>(top: i32) {
        let p = |m: f64, k: i32| scaled::<T>(m, k);
        let zero = T::zero();
        // x·dy/y² with x·dy below the range.
        let (y, x, dy) = (-top / 3, -top + 4, -top / 2);
        let got = Dual::new(p(1.0, y), p(3.0, dy)).atan2(Dual::constant(p(1.0, x)));
        assert_near(got.derivative(), p(3.0, x + dy - 2 * y), 8.0, "underflow");
        // −y·dx/x², the same by exchange.
        let got = Dual::constant(p(1.0, x)).atan2(Dual::new(p(1.0, y), p(3.0, dy)));
        assert_near(got.derivative(), p(-3.0, x + dy - 2 * y), 8.0, "underflow");
        // x·dy/y² where x/y alone is below the range and the product is not.
        let (y, x, dy) = (top / 2, -top / 2 - top / 8, top);
        let seeded = Dual::new(p(1.0, y), p(3.0, dy));
        let got = seeded.atan2(Dual::constant(p(1.0, x)));
        assert_near(got.derivative(), p(3.0, x + dy - 2 * y), 8.0, "small x/y");
        // (x·dy − y·dx)/2x² at x = y, where the numerator overflows: 6·2^top/2x.
        let x = p(1.0, 4);
        let got = Dual::new(x, p(1.5, top + 1)).atan2(Dual::new(x, p(-1.5, top + 1)));
        assert_near(got.derivative(), p(3.0, top - 4), 8.0, "overflow");
        assert_eq!(
            Dual::new(zero, x).atan2(Dual::constant(x)).derivative(),
            T::one()
        );
    }
    check::<f32>(126);
    check::<f64>(1022);
    check::<BFloat16>(126);
    check::<Float106>(1022);
}

/// `x·dy/y²`, where `x/y` is subnormal and `x/y·dy` is not.
#[test]
fn atan2_slope_where_the_ratio_loses_digits() {
    let mantissa = 1.0 + 2f64.powi(-20);
    let y = Dual::new(2f64.powi(500), 2f64.powi(900));
    let got = y.atan2(Dual::constant(mantissa * 2f64.powi(-570)));
    assert_near(got.derivative(), mantissa * 2f64.powi(-670), 8.0, "x/y");
}

/// `eˣ·dx` and `sech²x·dx` with the first factor below the range.
#[test]
fn exponential_slopes_where_the_value_underflows() {
    fn check<T: Scalar + Debug>(x: f64, top: i32, exp_ulps: f64) {
        let two = lift::<T>(2.0);
        let dx = scaled::<T>(1.0, top);
        let ln = lift::<T>(top as f64) * two.ln();
        let y = Dual::new(lift::<T>(x), dx).exp();
        assert_near(y.derivative(), (lift::<T>(x) + ln).exp(), exp_ulps, "exp");
        // sech²x = 4·e^(2x) to all digits for x far below zero.
        let y = Dual::new(lift::<T>(x / 2.0), dx).tanh();
        let want = (lift::<T>(x) + ln + two * two.ln()).exp();
        assert_near(y.derivative(), want, exp_ulps, "tanh");
        let y = Dual::new(lift::<T>(-x / 2.0), dx).tanh();
        assert_near(y.derivative(), want, exp_ulps, "tanh");
    }
    check::<f32>(-110.0, 126, 400.0);
    check::<f64>(-760.0, 1022, 3000.0);
    check::<Float106>(-760.0, 1022, 3000.0);
    assert_eq!(Dual::new(f64::NEG_INFINITY, 1.0).exp().derivative(), 0.0);
    assert_eq!(Dual::constant(-1000.0f64).exp().derivative(), 0.0);
}

/// `d log₂x = dx/(x·ln 2)` and `d log₁₀x = dx/(x·ln 10)` at both ends of the range.
#[test]
fn logarithm_slopes_at_the_ends_of_the_range() {
    fn check<T: Scalar + Debug>(top: i32) {
        let ten = lift::<T>(10.0);
        let two = lift::<T>(2.0);
        let x = scaled::<T>(1.0, top + 1);
        let y = Dual::new(x, x).log10();
        assert_near(y.derivative(), T::one() / ten.ln(), 8.0, "log10");
        let y = Dual::new(x, x).log2();
        assert_near(y.derivative(), T::one() / two.ln(), 8.0, "log2");
        let x = scaled::<T>(1.0, -top);
        let y = Dual::new(x, x).log2();
        assert_near(y.derivative(), T::one() / two.ln(), 8.0, "log2");
    }
    check::<f32>(126);
    check::<f64>(1022);
    check::<BFloat16>(126);
}

/// An ordinary quotient is formed as `(b − a/c·d)/c`, and a constant divisor divides the slope.
#[test]
fn ordinary_slopes_are_rounded_as_the_plain_quotient_rule() {
    let v = [0.1f64, 0.7, 1.3, 3.0, 1e5, 1e-7];
    for (i, &a) in v.iter().enumerate() {
        let (b, c, d) = (v[(i + 1) % 6], v[(i + 2) % 6], v[(i + 3) % 6]);
        let y = Dual::new(a, b) / Dual::new(c, d);
        assert_eq!(y, Dual::new(a / c, (b - a / c * d) / c));
        assert_eq!(Dual::new(a, b) / Dual::constant(c), Dual::new(a / c, b / c));
        assert_eq!(Dual::new(0.0, b) / Dual::new(c, d), Dual::new(0.0, b / c));
    }
}

/// `2a·c₁·c₂/c³`, the second derivative of `a/c`, where partial products of the slope have partial
/// derivatives above the range.
#[test]
fn nested_slopes_stay_finite_where_a_partial_product_has_none() {
    let p = |k: i32| 2f64.powi(k / 2) * 2f64.powi(k - k / 2);
    let divisor = Dual::new(Dual::new(p(-1040), p(-910)), Dual::constant(p(-1040)));
    let y = Dual::constant(Dual::constant(p(-1040))) / divisor;
    assert_eq!((y.re.re, y.re.du), (1.0, -p(130)));
    assert_eq!((y.du.re, y.du.du), (-1.0, p(131)));
}

/// A partial derivative that is lost in a subnormal product is not returned as a finite number.
#[test]
fn nested_slopes_do_not_replace_a_lost_value() {
    let p = |k: i32| 2f64.powi(k / 2) * 2f64.powi(k - k / 2);
    let divisor = Dual::new(Dual::new(p(-910), p(-650)), Dual::constant(p(-1040)));
    let y = Dual::constant(Dual::constant(p(-1040))) / divisor;
    // −a·c₂/c² = −2^-260, where a/c·c₂ is 2^-1170.
    assert_eq!(y.du.re, -p(-260));
    // 2a·c₁·c₂/c³ = 2.
    assert!(!y.du.du.is_finite() || y.du.du == 2.0, "{:?}", y.du.du);
}

/// A second derivative above the range is infinite with its sign, not `NaN`.
#[test]
fn nested_slopes_above_the_range_are_infinite() {
    let p = |k: i32| 2f64.powi(k / 2) * 2f64.powi(k - k / 2);
    let numerator = Dual::new(Dual::new(p(-520), -p(916)), Dual::constant(-p(-316)));
    let divisor = Dual::new(Dual::constant(-p(-293)), Dual::constant(-p(595)));
    let y = numerator / divisor;
    // −a·f/e² = 2^661, and −b·f/e² = −2^2097.
    assert_eq!((y.du.re, y.du.du), (p(661), f64::NEG_INFINITY));
}

/// Two infinite seeds whose terms have the same sign give an infinite slope, as in
/// `(1 + √x)/(1 − √x)` at `x = 0`.
#[test]
fn infinite_seeds_that_agree_give_an_infinite_slope() {
    let inf = f64::INFINITY;
    let (up, down) = (Dual::new(1.0, inf), Dual::new(1.0, -inf));
    assert_eq!((up / down).derivative(), inf);
    assert_eq!((down / up).derivative(), -inf);
    assert_eq!(up.atan2(down).derivative(), inf);
    assert_eq!(Dual::new(2.0, inf).powf(up).derivative(), inf);
    assert_eq!(
        Dual::new(2.0, inf).log(Dual::new(4.0, -inf)).derivative(),
        inf
    );
    assert!((up / up).derivative().is_nan());
}

/// `log₁ x` is infinite with an infinite slope.
#[test]
fn a_logarithm_to_the_base_one_keeps_an_infinite_slope() {
    let y = Dual::variable(3.0f64).log(Dual::constant(1.0));
    assert_eq!((y.value(), y.derivative()), (f64::INFINITY, f64::INFINITY));
}
