/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The complex elementary functions against reference values and against the laws they satisfy.
//!
//! Every tabulated value was computed with mpmath 60-digit arithmetic at the exact binary value of
//! the input and rounded to the nearest `f64`, or to the nearest pair of `f64` for `Float106`.
//! The rows cover the four quadrants, arguments near zero, arguments where `cosh` or `exp` alone
//! overflows while the result does not, and the neighbourhood of poles and branch cuts.

use deep_causality_algebra::DivisionAlgebra;
use deep_causality_num::Float106;
use deep_causality_num_complex::{Complex, Complex64};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// `(re(z), im(z), re(f(z)), im(f(z)))`.
type Row = (f64, f64, f64, f64);

/// Allowed relative error of each component: eight units of rounding.
const REL_TOL: f64 = 8.0 * f64::EPSILON;

const EXP: [Row; 12] = [
    (0.75, 1.25, 0.6675374464291316, 2.009000454940949),
    (-0.75, 1.25, 0.14894773732680602, 0.4482685932492423),
    (-1.5, -0.4, 0.20551648709833573, -0.08689097708406526),
    (2.0, -3.0, -7.315110094901103, -1.0427436562359045),
    (1e-10, 2e-09, 1.0000000001, 2.0000000002e-09),
    (-3e-09, 1e-12, 0.999999997, 9.99999997e-13),
    (6.5, 0.001, 665.141300473573, 0.6651415221874285),
    (-20.0, 1.0, 1.1136460549520217e-09, 1.7344009685137365e-09),
    (0.3, -18.0, 0.8913343244128655, 1.0137267494320004),
    (710.0, 0.8, 1.556439142231316e+308, 1.6025697525437586e+308),
    (
        710.0,
        -2.4,
        -1.6473337011196798e+308,
        -1.5089812100862142e+308,
    ),
    (-700.0, 2.0, -4.103073203063691e-305, 8.96537851057429e-305),
];
const SIN: [Row; 12] = [
    (0.75, 1.25, 1.2872229100264918, 1.1721063598927026),
    (-0.75, 1.25, -1.2872229100264918, 1.1721063598927026),
    (-1.5, -0.4, -1.0783642710650128, -0.02905547010579177),
    (2.0, -3.0, 9.15449914691143, 4.168906959966565),
    (1e-10, 2e-09, 1e-10, 2e-09),
    (-3e-09, 1e-12, -3e-09, 1e-12),
    (6.5, 0.001, 0.21512009564781853, 0.0009765877884926359),
    (-20.0, 1.0, -1.4087481370443495, 0.47957852614772184),
    (0.3, -18.0, 9701923.824420547, -31363682.195876483),
    (1.0, 711.0, f64::INFINITY, 1.640527287432755e+308),
    (0.8, 710.6, 1.4600362375236074e+308, 1.4180085113617112e+308),
    (
        -2.4,
        -710.6,
        -1.374771516167087e+308,
        1.5008188536635582e+308,
    ),
];
const COS: [Row; 12] = [
    (0.75, 1.25, 1.3817387306342588, -1.0919301355539746),
    (-0.75, 1.25, 1.3817387306342588, 1.0919301355539746),
    (-1.5, -0.4, 0.07647203438411869, -0.4097233857242637),
    (2.0, -3.0, -4.189625690968807, 9.109227893755337),
    (1e-10, 2e-09, 1.0, -2.0000000000000002e-19),
    (-3e-09, 1e-12, 1.0, 3e-21),
    (6.5, 0.001, 0.9765881140218771, -0.00021512002394114867),
    (-20.0, 1.0, 0.6297035269997224, 1.0728943483865476),
    (0.3, -18.0, 31363682.195876494, 9701923.824420543),
    (1.57, -711.5, 3.986439356179972e+305, f64::INFINITY),
    (
        0.8,
        710.6,
        1.4180085113617112e+308,
        -1.4600362375236074e+308,
    ),
    (
        -2.4,
        -710.6,
        -1.5008188536635582e+308,
        -1.374771516167087e+308,
    ),
];
const TAN: [Row; 12] = [
    (0.75, 1.25, 0.16080778591620642, 0.9753632850312356),
    (-0.75, 1.25, -0.16080778591620642, 0.9753632850312356),
    (-1.5, -0.4, -0.40616800906144546, -2.5561239938965876),
    (2.0, -3.0, -0.0037640256415042484, -1.0032386273536098),
    (1e-10, 2e-09, 1e-10, 2e-09),
    (-3e-09, 1e-12, -3e-09, 1e-12),
    (6.5, 0.001, 0.22027696938056143, 0.0010485216446086373),
    (-20.0, 1.0, -0.24072734799016832, 1.1717475060430786),
    (0.3, -18.0, 2.6194022159299626e-16, -0.9999999999999997),
    (1.0, -400.0, 0.0, -1.0),
    (2.0, 30.0, -1.3253898390798914e-26, 1.0),
    (1.5703125, 1e-09, 2066.8551897377743, 0.00427189137536422),
];
const SINH: [Row; 12] = [
    (0.75, 1.25, 0.2592948545511628, 1.2286345240950955),
    (-0.75, 1.25, -0.2592948545511628, 1.2286345240950955),
    (-1.5, -0.4, -1.961196251419554, -0.9160714527989557),
    (2.0, -3.0, -3.59056458998578, -0.5309210862485199),
    (1e-10, 2e-09, 1e-10, 2e-09),
    (-3e-09, 1e-12, -3e-09, 1e-12),
    (6.5, 0.001, 332.5698985175659, 0.3325715128131855),
    (-20.0, 1.0, -131067936.90343814, 204126217.3879959),
    (0.3, -18.0, 0.20107983776253854, 0.7850358926700278),
    (711.0, 1.0, 1.640527287432755e+308, f64::INFINITY),
    (710.6, 0.8, 1.4180085113617112e+308, 1.4600362375236074e+308),
    (
        -710.6,
        -2.4,
        1.5008188536635582e+308,
        -1.374771516167087e+308,
    ),
];
const COSH: [Row; 12] = [
    (0.75, 1.25, 0.4082425918779688, 0.7803659308458533),
    (-0.75, 1.25, 0.4082425918779688, -0.7803659308458533),
    (-1.5, -0.4, 2.16671273851789, 0.8291804757148905),
    (2.0, -3.0, -3.7245455049153224, -0.5118225699873846),
    (1e-10, 2e-09, 1.0, 2.0000000000000002e-19),
    (-3e-09, 1e-12, 1.0, -3e-21),
    (6.5, 0.001, 332.57140195600715, 0.3325700093742431),
    (-20.0, 1.0, 131067936.90343814, -204126217.3879959),
    (0.3, -18.0, 0.6902544866503271, 0.2286908567619725),
    (711.4, 1.57, 3.607079494202737e+305, f64::INFINITY),
    (710.6, 0.8, 1.4180085113617112e+308, 1.4600362375236074e+308),
    (
        -710.6,
        -2.4,
        -1.5008188536635582e+308,
        1.374771516167087e+308,
    ),
];
const TANH: [Row; 12] = [
    (0.75, 1.25, 1.3726075705337832, 0.3857959526097507),
    (-0.75, 1.25, -1.3726075705337832, 0.3857959526097507),
    (-1.5, -0.4, -0.930651411321537, -0.0666417242432423),
    (2.0, -3.0, 0.9653858790221331, 0.009884375038322494),
    (1e-10, 2e-09, 1e-10, 2e-09),
    (-3e-09, 1e-12, -3e-09, 1e-12),
    (6.5, 0.001, 0.9999954793604454, 9.041270727915685e-09),
    (-20.0, 1.0, -1.0, 7.726035185161155e-18),
    (0.3, -18.0, 0.6020356140592469, 0.9378509880190602),
    (400.0, 1.0, 1.0, 0.0),
    (-30.0, 2.0, -1.0, -1.3253898390798914e-26),
    (1e-09, 1.5703125, 0.00427189137536422, 2066.8551897377743),
];
const SQRT: [Row; 15] = [
    (0.75, 1.25, 1.050651696260784, 0.594868882070379),
    (-0.75, 1.25, 0.594868882070379, 1.050651696260784),
    (-1.5, -0.4, 0.16189112024135602, -1.235398209005097),
    (2.0, -3.0, 1.6741492280355401, -0.8959774761298381),
    (1e-10, 2e-09, 3.24229736410009e-05, 3.084232837716763e-05),
    (-3e-09, 1e-12, 9.128709164965146e-09, 5.477225651124236e-05),
    (6.5, 0.001, 2.5495097643393207, 0.0001961161345579588),
    (-20.0, 1.0, 0.11176849847069104, 4.473532407086194),
    (0.3, -18.0, 3.0251032896756596, -2.97510502557582),
    (-1.0, 1e-10, 5e-11, 1.0),
    (1e+300, -1e+290, 1e+150, -5e+139),
    (-1e+300, 1e+290, 5e+139, 1e+150),
    (
        3e-310,
        4e-310,
        1.999999999999997e-155,
        9.999999999999986e-156,
    ),
    (
        1.5e+308,
        1.5e+308,
        1.345607733249115e+154,
        5.5736897274590134e+153,
    ),
    (-10000000000.0, 1.0, 5e-06, 100000.0),
];
const LN: [Row; 15] = [
    (0.75, 1.25, 0.3768859011881901, 1.0303768265243125),
    (-0.75, 1.25, 0.3768859011881901, 2.1112158270654806),
    (-1.5, -0.4, 0.4398133737512818, -2.8809902618424523),
    (2.0, -3.0, 1.2824746787307684, -0.982793723247329),
    (1e-10, 2e-09, -20.02887021628717, 1.5208379310729538),
    (-3e-09, 1e-12, -19.62465349272275, 3.1412593202688055),
    (6.5, 0.001, 1.8718021887359109, 0.0001538461526323775),
    (-20.0, 1.0, 2.9969807136532847, 3.0916342578678506),
    (0.3, -18.0, 2.8905106274985015, -1.554131203080956),
    (1.0, 1e-10, 5.0000000000000005e-21, 1e-10),
    (
        1.0000000009313226,
        1e-10,
        9.313225741867976e-10,
        9.999999990686775e-11,
    ),
    (1.5e+308, -1.5e+308, 709.9482473405542, -FRAC_PI_4),
    (3e-320, 4e-320, -735.2178029785398, 0.9272952180016122),
    (1e+200, 1e-200, 460.51701859880916, 0.0),
    (-1e-200, 1e+180, 414.4653167389282, FRAC_PI_2),
];

fn assert_component(actual: f64, expected: f64, label: &str) {
    let close = actual == expected || (actual - expected).abs() <= REL_TOL * expected.abs();
    assert!(close, "{label}: got {actual:e}, expected {expected:e}");
}

/// Checks each component on its own, so a lost small component cannot hide behind a large one.
fn assert_table(name: &str, f: fn(Complex64) -> Complex64, rows: &[Row]) {
    for &(re, im, expected_re, expected_im) in rows {
        let actual = f(Complex::new(re, im));
        assert_component(
            actual.re,
            expected_re,
            &format!("re {name}({re:e}, {im:e})"),
        );
        assert_component(
            actual.im,
            expected_im,
            &format!("im {name}({re:e}, {im:e})"),
        );
    }
}

#[test]
fn test_exp_reference_values() {
    assert_table("exp", Complex::exp, &EXP);
}

#[test]
fn test_sin_reference_values() {
    assert_table("sin", Complex::sin, &SIN);
}

#[test]
fn test_cos_reference_values() {
    assert_table("cos", Complex::cos, &COS);
}

#[test]
fn test_tan_reference_values() {
    assert_table("tan", Complex::tan, &TAN);
}

#[test]
fn test_sinh_reference_values() {
    assert_table("sinh", Complex::sinh, &SINH);
}

#[test]
fn test_cosh_reference_values() {
    assert_table("cosh", Complex::cosh, &COSH);
}

#[test]
fn test_tanh_reference_values() {
    assert_table("tanh", Complex::tanh, &TANH);
}

#[test]
fn test_sqrt_reference_values() {
    assert_table("sqrt", Complex::sqrt, &SQRT);
}

#[test]
fn test_ln_reference_values() {
    assert_table("ln", Complex::ln, &LN);
}

// ---- Float106 ---------------------------------------------------------------------------------

type Pair = (f64, f64);
type Wide = Complex<Float106>;

fn wide(re: Pair, im: Pair) -> Wide {
    Complex::new(
        Float106::from_raw(re.0, re.1),
        Float106::from_raw(im.0, im.1),
    )
}

/// Relative error of `actual` in the norm, measured in `Float106`.
fn wide_error(actual: Wide, expected: Wide) -> f64 {
    ((actual - expected).norm() / expected.norm()).hi()
}

/// At `-0.75 + 1.25i` each function carries the 106 bits of its scalar.
#[test]
fn test_float106_reference_values() {
    type Case = (&'static str, fn(Wide) -> Wide, Pair, Pair);
    let cases: [Case; 9] = [
        (
            "exp",
            Complex::exp,
            (0.14894773732680602, 5.2297792484802435e-18),
            (0.4482685932492423, -4.6462228668788204e-18),
        ),
        (
            "sin",
            Complex::sin,
            (-1.2872229100264918, -7.906891612156337e-17),
            (1.1721063598927026, -5.957344656970476e-17),
        ),
        (
            "cos",
            Complex::cos,
            (1.3817387306342588, 1.025927030949169e-16),
            (1.0919301355539746, 1.0488125670379663e-16),
        ),
        (
            "tan",
            Complex::tan,
            (-0.16080778591620642, -1.7997318096660666e-18),
            (0.9753632850312356, 5.222432518992009e-17),
        ),
        (
            "sinh",
            Complex::sinh,
            (-0.2592948545511628, 2.1972846369511492e-17),
            (1.2286345240950955, -2.5998524277434282e-17),
        ),
        (
            "cosh",
            Complex::cosh,
            (0.4082425918779688, 1.1012508494597665e-17),
            (-0.7803659308458533, 2.135230141055546e-17),
        ),
        (
            "tanh",
            Complex::tanh,
            (-1.3726075705337832, 3.630588562576615e-17),
            (0.3857959526097507, -2.7753060024468267e-17),
        ),
        (
            "sqrt",
            Complex::sqrt,
            (0.594868882070379, 4.422983271269309e-17),
            (1.050651696260784, 5.095740280148452e-18),
        ),
        (
            "ln",
            Complex::ln,
            (0.3768859011881901, -2.1778034153368298e-17),
            (2.1112158270654806, 1.6441648116420377e-16),
        ),
    ];
    let z = wide((-0.75, 0.0), (1.25, 0.0));
    for (name, f, re, im) in cases {
        let error = wide_error(f(z), wide(re, im));
        assert!(error < 1e-30, "{name}: relative error {error:e}");
    }
}

/// `ln(1 + 2⁻⁴⁰i)` has the real part `2⁻⁸¹`, far below the rounding of `|z|` itself.
#[test]
fn test_float106_ln_keeps_a_small_real_part() {
    let z = wide((1.0, 0.0), (2f64.powi(-40), 0.0)).ln();
    let expected = Float106::from_raw(4.1359030627651384e-25, -1.7105694144590052e-49);
    let error = ((z.re - expected) / expected).hi().abs();
    assert!(error < 1e-30, "relative error {error:e}");
}

/// `sqrt(-1 + 2⁻⁴⁰i)`: the real part is the small component beside the branch cut.
#[test]
fn test_float106_sqrt_keeps_the_small_component() {
    let z = wide((-1.0, 0.0), (2f64.powi(-40), 0.0)).sqrt();
    let expected = Float106::from_raw(4.547473508864641e-13, -4.70197740328915e-38);
    let error = ((z.re - expected) / expected).hi().abs();
    assert!(error < 1e-30, "relative error {error:e}");
}

// ---- Branch cuts ------------------------------------------------------------------------------

/// The sign of a zero imaginary part selects the side of the cut along the negative real axis.
#[test]
fn test_branch_cut_sides_follow_the_sign_of_zero() {
    let above = Complex::new(-4.0, 0.0);
    let below = Complex::new(-4.0, -0.0);

    assert_eq!(above.sqrt(), Complex::new(0.0, 2.0));
    assert_eq!(below.sqrt(), Complex::new(0.0, -2.0));
    assert_eq!(above.ln().im, PI);
    assert_eq!(below.ln().im, -PI);
    assert_eq!(above.arg(), PI);
    assert_eq!(below.arg(), -PI);
}

/// The same holds for `Float106` and `f32`.
#[test]
fn test_sqrt_branch_cut_in_other_scalars() {
    let below = wide((-4.0, 0.0), (-0.0, 0.0)).sqrt();
    assert_eq!((below.re.hi(), below.im.hi()), (0.0, -2.0));
    let below = Complex::new(-4.0f32, -0.0).sqrt();
    assert_eq!((below.re, below.im), (0.0, -2.0));
}

/// `sqrt(±0 ± 0i)` is zero with the sign of the imaginary part kept.
#[test]
fn test_sqrt_of_zero_keeps_the_sign_of_the_imaginary_zero() {
    for (im, negative) in [(0.0, false), (-0.0, true)] {
        let root = Complex64::new(-0.0, im).sqrt();
        assert_eq!(root, Complex::new(0.0, 0.0));
        assert!(root.re.is_sign_positive());
        assert_eq!(root.im.is_sign_negative(), negative);
    }
}

// ---- Laws -------------------------------------------------------------------------------------

const SAMPLES: [(f64, f64); 8] = [
    (0.75, 1.25),
    (-0.75, 1.25),
    (-1.5, -0.4),
    (2.0, -3.0),
    (1e-8, -1e-8),
    (-4.0, 0.0),
    (-4.0, -0.0),
    (0.0, 1.5),
];

fn assert_close(actual: Complex64, expected: Complex64, tol: f64, label: &str) {
    let error = (actual - expected).norm();
    assert!(
        error <= tol * expected.norm(),
        "{label}: got {actual:?}, expected {expected:?}"
    );
}

/// `f(conj(z)) = conj(f(z))` exactly, on both sides of the branch cuts.
#[test]
fn test_conjugation_commutes_with_every_function() {
    let functions: [fn(Complex64) -> Complex64; 9] = [
        Complex::exp,
        Complex::ln,
        Complex::sqrt,
        Complex::sin,
        Complex::cos,
        Complex::tan,
        Complex::sinh,
        Complex::cosh,
        Complex::tanh,
    ];
    for (i, f) in functions.iter().enumerate() {
        for (re, im) in SAMPLES {
            let z = Complex::new(re, im);
            assert_eq!(f(z.conjugate()), f(z).conjugate(), "function {i} at {z:?}");
        }
    }
}

#[test]
fn test_principal_sqrt_squares_back_and_lies_in_the_right_half_plane() {
    for (re, im) in SAMPLES {
        let z = Complex::new(re, im);
        let root = z.sqrt();
        assert!(root.re >= 0.0, "sqrt({z:?}) = {root:?}");
        assert_close(root * root, z, REL_TOL, "sqrt(z)^2");
        assert_close(z.powf(0.5), root, REL_TOL, "z^0.5");
    }
}

#[test]
fn test_exp_inverts_ln() {
    for (re, im) in SAMPLES {
        let z = Complex::new(re, im);
        // The logarithm reaches 19 here, which multiplies its rounding error.
        assert_close(z.ln().exp(), z, 8.0 * REL_TOL, "exp(ln(z))");
    }
}

// ---- Powers -----------------------------------------------------------------------------------

#[test]
fn test_powf_reference_values() {
    let cases = [
        ((0.5, 1.0), 2.5, (-1.2304832602318714, 0.48253399228536775)),
        (
            (-1.5, -0.4),
            -1.5,
            (-0.19698789784984458, -0.4779965222896093),
        ),
        (
            (3.0, -4.0),
            1.0 / 3.0,
            (1.6289371459221758, -0.5201745023045458),
        ),
    ];
    for ((re, im), n, (expected_re, expected_im)) in cases {
        let actual = Complex::new(re, im).powf(n);
        assert_close(
            actual,
            Complex::new(expected_re, expected_im),
            2.0 * REL_TOL,
            "powf",
        );
    }
}

/// `(-2 + 0.5i)^(0.75 - 1.25i)`, where both parts of the exponent contribute.
#[test]
fn test_powc_reference_value() {
    let actual = Complex::new(-2.0, 0.5).powc(Complex::new(0.75, -1.25));
    let expected = Complex::new(19.161507640822226, 61.36524766382744);
    assert_close(actual, expected, 4.0 * REL_TOL, "powc");
}

/// `(2 + i)^n` for `n` up to seven, in Gaussian integers.
#[test]
fn test_powi_is_exact_on_gaussian_integers() {
    let z = Complex::new(2.0, 1.0);
    let powers = [
        (1.0, 0.0),
        (2.0, 1.0),
        (3.0, 4.0),
        (2.0, 11.0),
        (-7.0, 24.0),
        (-38.0, 41.0),
        (-117.0, 44.0),
        (-278.0, -29.0),
    ];
    for (n, (re, im)) in (0..).zip(powers) {
        assert_eq!(z.powi(n), Complex::new(re, im), "(2 + i)^{n}");
        assert_close(
            z.powi(-n) * z.powi(n),
            Complex::new(1.0, 0.0),
            2.0 * REL_TOL,
            "z^-n z^n",
        );
    }
}

/// The largest exponents: `i` has order four, so `i^n` depends on `n mod 4` alone.
#[test]
fn test_powi_at_the_exponent_limits() {
    let i = Complex::new(0.0, 1.0);
    assert_eq!(i.powi(i32::MIN), Complex::new(1.0, 0.0));
    assert_eq!(i.powi(i32::MAX), Complex::new(0.0, -1.0));
}

#[test]
fn test_every_power_with_exponent_zero_is_one() {
    let one = Complex::new(1.0, 0.0);
    for z in [Complex::new(0.0, 0.0), Complex::new(-2.0, 3.0)] {
        assert_eq!(z.powi(0), one);
        assert_eq!(z.powf(0.0), one);
        assert_eq!(z.powc(Complex::new(0.0, 0.0)), one);
    }
}

#[test]
fn test_a_negative_power_of_zero_is_nan() {
    let z = Complex64::new(0.0, 0.0).powi(-2);
    assert!(z.re.is_nan() && z.im.is_nan());
}

// ---- Real and infinite arguments --------------------------------------------------------------

/// On the real axis `exp` and `cosh` overflow to a real infinity, without a `NaN` beside it.
#[test]
fn test_overflow_on_an_axis_leaves_the_other_component_zero() {
    let inf = f64::INFINITY;
    for x in [1000.0, inf] {
        assert_eq!(Complex::new(x, 0.0).exp(), Complex::new(inf, 0.0));
        assert_eq!(Complex::new(-x, 0.0).cosh(), Complex::new(inf, 0.0));
        assert_eq!(Complex::new(-x, 0.0).sinh(), Complex::new(-inf, 0.0));
        assert_eq!(Complex::new(0.0, x).sin(), Complex::new(0.0, inf));
        assert_eq!(Complex::new(0.0, -x).cos(), Complex::new(inf, 0.0));
        assert_eq!(Complex::new(x, 0.0).tanh(), Complex::new(1.0, 0.0));
        assert_eq!(Complex::new(0.0, -x).tan(), Complex::new(0.0, -1.0));
    }
}

/// The zero component keeps the sign of the product it stands for: `sinh(-x + 0i)` is
/// `-sinh(x) + 0i` and `cos(0 + iy)` is `cosh(y) - 0i`, also where the hyperbolic factor overflows.
#[test]
fn test_overflow_on_an_axis_keeps_the_sign_of_the_zero() {
    for x in [1.0f64, 1000.0] {
        assert!(Complex::new(-x, 0.0).sinh().im.is_sign_positive());
        assert!(Complex::new(-x, 0.0).cosh().im.is_sign_negative());
        assert!(Complex::new(0.0, x).cos().im.is_sign_negative());
        assert!(Complex::new(0.0, -x).cos().im.is_sign_positive());
    }
}

/// `√(iy) = √(y/2) · (1 + i)`. The real part is the correctly rounded `√(y/2)`, since `y/2` is exact.
#[test]
fn test_sqrt_on_the_imaginary_axis_has_a_correctly_rounded_real_part() {
    for y in [1.0f64, 3.0, 5.0, 13.0] {
        assert_eq!(Complex::new(0.0, y).sqrt().re, (y / 2.0).sqrt(), "y = {y}");
    }
}
