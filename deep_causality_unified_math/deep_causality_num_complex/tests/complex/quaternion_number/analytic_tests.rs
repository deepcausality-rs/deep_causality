/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The quaternion elementary functions against reference values, against their power series, and
//! against the laws of analytic functions on the quaternions.
//!
//! The reference values were computed with mpmath 400-digit arithmetic: the complex function at
//! `w + i|v|`, with its imaginary part laid along `v/|v|`, rounded to the nearest `f64`. The third
//! and fourth argument have a vector part whose square is lost beside `w²` or underflows.

use deep_causality_algebra::{DivisionAlgebra, Real};
use deep_causality_num::{Float106, One, Zero};
use deep_causality_num_complex::{Complex, Complex64, Quaternion, Quaternion64};
use std::f64::consts::{FRAC_PI_2, LN_2, PI};

/// Allowed relative error of each component: eight units of rounding.
const REL_TOL: f64 = 8.0 * f64::EPSILON;

const ARGUMENTS: [[f64; 4]; 4] = [
    [0.5, 1.0, -2.0, 3.0],
    [-0.75, 0.5, -0.25, 0.125],
    [2.0, -1e-09, 2e-09, 2e-09],
    [-1.5, 2e-160, -3e-160, 6e-160],
];

const EXP: [[f64; 4]; 4] = [
    [
        -1.3606881183323443,
        -0.24882720238984973,
        0.49765440477969947,
        -0.7464816071695491,
    ],
    [
        0.39696494912605174,
        0.22347726304081605,
        -0.11173863152040803,
        0.055869315760204014,
    ],
    [
        7.38905609893065,
        -7.38905609893065e-09,
        1.47781121978613e-08,
        1.47781121978613e-08,
    ],
    [
        0.22313016014842982,
        4.4626032029685964e-161,
        -6.693904804452895e-161,
        1.338780960890579e-160,
    ],
];
const LN: [[f64; 4]; 4] = [
    [
        1.3283784533573297,
        0.38430902736817246,
        -0.7686180547363449,
        1.1529270821045174,
    ],
    [
        -0.05791590776256085,
        2.1728753997377668,
        -1.0864376998688834,
        0.5432188499344417,
    ],
    [LN_2, -5e-10, 1e-09, 1e-09],
    [
        0.4054651081081644,
        0.8975979010256552,
        -1.3463968515384828,
        2.6927937030769655,
    ],
];
const SIN: [[f64; 4]; 4] = [
    [
        10.113849800279617,
        4.942319486257665,
        -9.88463897251533,
        14.826958458772994,
    ],
    [
        -0.7965616501589637,
        0.3861823698272419,
        -0.19309118491362096,
        0.09654559245681048,
    ],
    [
        0.9092974268256817,
        4.161468365471424e-10,
        -8.322936730942848e-10,
        -8.322936730942848e-10,
    ],
    [
        -0.9974949866040544,
        1.414744033354058e-161,
        -2.1221160500310873e-161,
        4.244232100062175e-161,
    ],
];
const COS: [[f64; 4]; 4] = [
    [
        18.513277878655774,
        -2.7000014409460458,
        5.4000028818920915,
        -8.100004322838137,
    ],
    [
        0.8550501042122729,
        0.35976612862387114,
        -0.17988306431193557,
        0.08994153215596778,
    ],
    [
        -0.4161468365471424,
        9.092974268256818e-10,
        -1.8185948536513635e-09,
        -1.8185948536513635e-09,
    ],
    [
        0.0707372016677029,
        1.9949899732081088e-160,
        -2.992484959812163e-160,
        5.984969919624326e-160,
    ],
];
const TAN: [[f64; 4]; 4] = [
    [
        0.0009458948076107647,
        0.26709875128608174,
        -0.5341975025721635,
        0.8012962538582451,
    ],
    [
        -0.5535551282298083,
        0.6845595976268745,
        -0.34227979881343723,
        0.17113989940671862,
    ],
    [
        -2.185039863261519,
        -5.774399204041918e-09,
        1.1548798408083836e-08,
        1.1548798408083836e-08,
    ],
    [
        -14.101419947171719,
        3.9970008905298494e-158,
        -5.995501335794773e-158,
        1.1991002671589547e-157,
    ],
];
const SINH: [[f64; 4]; 4] = [
    [
        -0.4300594668758101,
        -0.1701828072766405,
        0.340365614553281,
        -0.5105484218299216,
    ],
    [
        -0.6910542623397401,
        0.612516435139953,
        -0.3062582175699765,
        0.15312910878498825,
    ],
    [
        3.6268604078470186,
        -3.762195691083632e-09,
        7.524391382167264e-09,
        7.524391382167264e-09,
    ],
    [
        -2.1292794550948173,
        4.704819230486495e-160,
        -7.057228845729742e-160,
        1.4114457691459484e-159,
    ],
];
const COSH: [[f64; 4]; 4] = [
    [
        -0.9306286514565343,
        -0.07864439511320921,
        0.15728879022641842,
        -0.23593318533962765,
    ],
    [
        1.0880192114657918,
        -0.38903917209913697,
        0.19451958604956848,
        -0.09725979302478424,
    ],
    [
        3.7621956910836314,
        -3.626860407847019e-09,
        7.253720815694038e-09,
        7.253720815694038e-09,
    ],
    [
        2.352409615243247,
        -4.258558910189635e-160,
        6.387838365284453e-160,
        -1.2775676730568905e-159,
    ],
];
const TANH: [[f64; 4]; 4] = [
    [
        0.6168006428578352,
        0.13074483965565978,
        -0.26148967931131956,
        0.39223451896697936,
    ],
    [
        -0.7701194061480935,
        0.28759585828734036,
        -0.14379792914367018,
        0.07189896457183509,
    ],
    [
        0.9640275800758169,
        -7.065082485316447e-11,
        1.4130164970632894e-10,
        1.4130164970632894e-10,
    ],
    [
        -0.9051482536448664,
        3.6141327784729705e-161,
        -5.421199167709456e-161,
        1.0842398335418911e-160,
    ],
];
const ACOS: [[f64; 4]; 4] = [
    [
        1.4423374923282537,
        -0.5446966073396434,
        1.0893932146792868,
        -1.6340898220189302,
    ],
    [
        2.2245652655545145,
        -0.5850774701164618,
        0.2925387350582309,
        -0.14626936752911546,
    ],
    [
        1.7320508075688774e-09,
        0.4389859656416056,
        -0.8779719312832112,
        -0.8779719312832112,
    ],
    [
        PI,
        -0.2749781857483448,
        0.41246727862251725,
        -0.8249345572450345,
    ],
];
fn quat(c: [f64; 4]) -> Quaternion64 {
    Quaternion::new(c[0], c[1], c[2], c[3])
}

fn components(q: Quaternion64) -> [f64; 4] {
    [q.w, q.x, q.y, q.z]
}

fn assert_table(name: &str, f: fn(Quaternion64) -> Quaternion64, expected: &[[f64; 4]; 4]) {
    for (argument, row) in ARGUMENTS.iter().zip(expected) {
        let actual = components(f(quat(*argument)));
        for (a, e) in actual.iter().zip(row) {
            assert!(
                (a - e).abs() <= REL_TOL * e.abs(),
                "{name}({argument:?}): got {actual:?}, expected {row:?}"
            );
        }
    }
}

#[test]
fn test_exp_reference_values() {
    assert_table("exp", Quaternion::exp, &EXP);
}

#[test]
fn test_ln_reference_values() {
    assert_table("ln", Quaternion::ln, &LN);
}

#[test]
fn test_sin_reference_values() {
    assert_table("sin", Quaternion::sin, &SIN);
}

#[test]
fn test_cos_reference_values() {
    assert_table("cos", Quaternion::cos, &COS);
}

#[test]
fn test_tan_reference_values() {
    assert_table("tan", Quaternion::tan, &TAN);
}

#[test]
fn test_sinh_reference_values() {
    assert_table("sinh", Quaternion::sinh, &SINH);
}

#[test]
fn test_cosh_reference_values() {
    assert_table("cosh", Quaternion::cosh, &COSH);
}

#[test]
fn test_tanh_reference_values() {
    assert_table("tanh", Quaternion::tanh, &TANH);
}

#[test]
fn test_acos_reference_values() {
    assert_table("acos", Quaternion::acos, &ACOS);
}

/// At `0.5 + i - 2j + 3k`, the scalar and the `i` component as pairs of `f64`. The vector part of
/// the result is parallel to the vector part of the argument.
#[test]
fn test_float106_reference_values() {
    type Wide = Quaternion<Float106>;
    type Pair = (f64, f64);
    type Case = (&'static str, fn(Wide) -> Wide, Pair, Pair);
    let cases: [Case; 9] = [
        (
            "exp",
            Quaternion::exp,
            (-1.3606881183323443, -8.995860735158618e-17),
            (-0.24882720238984973, 1.2872946163345538e-17),
        ),
        (
            "ln",
            Quaternion::ln,
            (1.3283784533573297, 3.033390628420749e-17),
            (0.38430902736817246, 1.4980717531649524e-17),
        ),
        (
            "sin",
            Quaternion::sin,
            (10.113849800279617, 2.800589432782263e-16),
            (4.942319486257665, -2.5902210237003934e-16),
        ),
        (
            "cos",
            Quaternion::cos,
            (18.513277878655774, -1.0536353889298527e-15),
            (-2.7000014409460458, 9.290070280829969e-17),
        ),
        (
            "tan",
            Quaternion::tan,
            (0.0009458948076107647, 2.01088903596318e-20),
            (0.26709875128608174, -2.1758078781301994e-17),
        ),
        (
            "sinh",
            Quaternion::sinh,
            (-0.4300594668758101, 2.6664772904871605e-17),
            (-0.1701828072766405, 1.2007338034097488e-18),
        ),
        (
            "cosh",
            Quaternion::cosh,
            (-0.9306286514565343, -5.601077793942131e-18),
            (-0.07864439511320921, -2.205575447878667e-18),
        ),
        (
            "tanh",
            Quaternion::tanh,
            (0.6168006428578352, -4.1330136178482805e-17),
            (0.13074483965565978, 7.509503539373538e-18),
        ),
        (
            "acos",
            Quaternion::acos,
            (1.4423374923282537, 6.547950463624785e-17),
            (-0.5446966073396434, 3.833301652892001e-17),
        ),
    ];
    let real = |x: f64| Float106::from_raw(x, 0.0);
    let q = Quaternion::new(real(0.5), real(1.0), real(-2.0), real(3.0));
    for (name, f, w, x) in cases {
        let w = Float106::from_raw(w.0, w.1);
        let x = Float106::from_raw(x.0, x.1);
        let expected = Quaternion::new(w, x, x * real(-2.0), x * real(3.0));
        let error = ((f(q) - expected).norm() / expected.norm()).hi();
        assert!(error < 1e-30, "{name}: relative error {error:e}");
    }
}

// ---- Oracles that share no code with the functions ----------------------------------------------

fn assert_close(actual: Quaternion64, expected: Quaternion64, tol: f64, label: &str) {
    let error = (actual - expected).norm();
    assert!(
        error <= tol * expected.norm(),
        "{label}: got {actual}, expected {expected}, relative error {:e}",
        error / expected.norm()
    );
}

/// `Σ c(n) qⁿ / n!` over the first forty terms, by quaternion multiplication alone.
fn power_series(q: Quaternion64, coefficient: fn(usize) -> f64) -> Quaternion64 {
    let mut term = Quaternion::one();
    let mut sum = Quaternion::zero();
    for n in 0..40 {
        sum += term * coefficient(n);
        term = term * q * (1.0 / (n + 1) as f64);
    }
    sum
}

/// The entire functions equal their power series. The tolerance covers the cancellation between
/// terms of size `|q|ⁿ/n! < 2` at `|q| < 1.5`.
#[test]
fn test_entire_functions_equal_their_power_series() {
    type Case = (
        &'static str,
        fn(Quaternion64) -> Quaternion64,
        fn(usize) -> f64,
    );
    let cases: [Case; 5] = [
        ("exp", Quaternion::exp, |_| 1.0),
        ("cosh", Quaternion::cosh, |n| [1.0, 0.0][n % 2]),
        ("sinh", Quaternion::sinh, |n| [0.0, 1.0][n % 2]),
        ("cos", Quaternion::cos, |n| [1.0, 0.0, -1.0, 0.0][n % 4]),
        ("sin", Quaternion::sin, |n| [0.0, 1.0, 0.0, -1.0][n % 4]),
    ];
    for q in [
        Quaternion::new(0.4, -0.3, 0.9, 0.6),
        Quaternion::new(-0.7, 0.8, 0.2, -0.5),
    ] {
        for (name, f, coefficient) in cases {
            assert_close(f(q), power_series(q, coefficient), 2.0 * REL_TOL, name);
        }
    }
}

type Map<Q> = fn(Q) -> Q;

const FUNCTIONS: [(&str, Map<Quaternion64>); 9] = [
    ("exp", Quaternion::exp),
    ("ln", Quaternion::ln),
    ("sin", Quaternion::sin),
    ("cos", Quaternion::cos),
    ("tan", Quaternion::tan),
    ("sinh", Quaternion::sinh),
    ("cosh", Quaternion::cosh),
    ("tanh", Quaternion::tanh),
    ("acos", Quaternion::acos),
];

/// `u f(q) u⁻¹ = f(u q u⁻¹)`: a rotation of the vector part passes through an analytic function.
#[test]
fn test_functions_commute_with_conjugation_by_a_unit_quaternion() {
    let u = Quaternion::new(0.5, -0.1, 0.7, 0.3).normalize();
    let rotate = |q: Quaternion64| u * q * u.conjugate();
    for q in [
        Quaternion::new(0.4, -0.3, 0.9, 0.6),
        Quaternion::new(-1.7, 0.8, 0.2, -0.5),
    ] {
        for (name, f) in FUNCTIONS {
            assert_close(f(rotate(q)), rotate(f(q)), 8.0 * REL_TOL, name);
        }
    }
}

/// On the plane of `1` and the unit direction `(2, -3, 6)/7`, each function is the complex one.
/// The direction lies on no axis, so a component mix-up changes the result.
#[test]
fn test_functions_restrict_to_the_complex_ones_on_a_slice() {
    let functions: [(Map<Quaternion64>, Map<Complex64>); 8] = [
        (Quaternion::exp, Complex::exp),
        (Quaternion::ln, Complex::ln),
        (Quaternion::sin, Complex::sin),
        (Quaternion::cos, Complex::cos),
        (Quaternion::tan, Complex::tan),
        (Quaternion::sinh, Complex::sinh),
        (Quaternion::cosh, Complex::cosh),
        (Quaternion::tanh, Complex::tanh),
    ];
    let embed =
        |z: Complex64| Quaternion::new(z.re, z.im * 2.0 / 7.0, z.im * -3.0 / 7.0, z.im * 6.0 / 7.0);
    for z in [
        Complex::new(0.6, 1.4),
        Complex::new(-1.1, 0.35),
        Complex::new(0.2, -0.7),
    ] {
        for (i, (f, g)) in functions.iter().enumerate() {
            assert_close(
                f(embed(z)),
                embed(g(z)),
                4.0 * REL_TOL,
                &format!("{i} at {z}"),
            );
        }
    }
}

#[test]
fn test_exp_inverts_ln() {
    for q in [
        Quaternion::new(0.5, 1.0, -2.0, 3.0),
        Quaternion::new(-0.75, 0.5, -0.25, 0.125),
        Quaternion::new(-1.0, 1e-9, 2e-9, -1e-9),
        Quaternion::new(1.0, 1e-12, 0.0, 0.0),
        Quaternion::new(-2.0, 0.0, 0.0, 0.0),
    ] {
        assert_close(q.ln().exp(), q, 4.0 * REL_TOL, "exp(ln(q))");
    }
}

/// `ln` picks the vector part of length at most `π`, so it inverts `exp` only on that ball.
#[test]
fn test_ln_inverts_exp_within_the_principal_ball() {
    let direction = Quaternion::new(0.0, 2.0, -3.0, 6.0) / 7.0;
    let inside = Quaternion::from_real(-0.3) + direction * 3.0;
    assert_close(inside.exp().ln(), inside, 8.0 * REL_TOL, "|v| = 3");

    // One turn further along the same direction gives the same exponential.
    let outside = inside + direction * (2.0 * PI);
    assert_close(outside.exp().ln(), inside, 16.0 * REL_TOL, "|v| = 3 + 2π");
}

/// `cos(acos(q)) = q`, and the scalar part of `acos` lies in `[0, π]`.
#[test]
fn test_cos_inverts_acos() {
    for q in [
        Quaternion::new(0.5, 1.0, -2.0, 3.0),
        Quaternion::new(-0.5, 0.1, 0.2, -0.1),
        Quaternion::new(2.0, 1.0, 0.0, 0.0),
        Quaternion::new(-2.0, 0.0, 1.0, 0.0),
        Quaternion::new(1.0, 0.0, 0.0, 1e-9),
        Quaternion::new(0.0, 1e200, 0.0, -1e200),
        Quaternion::new(0.25, 0.0, 0.0, 0.0),
    ] {
        let a = q.acos();
        assert!((0.0..=PI).contains(&a.w), "acos({q}) = {a}");
        // The logarithm inside acos reaches 461, which multiplies its rounding error.
        let tol = if q.norm() > 1e100 {
            1e-12
        } else {
            16.0 * REL_TOL
        };
        assert_close(a.cos(), q, tol, "cos(acos(q))");
    }
}

/// `acos(i) = π/2 - i asinh(1)`.
#[test]
fn test_acos_of_an_imaginary_unit() {
    let a = Quaternion::new(0.0, 1.0, 0.0, 0.0).acos();
    // asinh(1) = ln(1 + √2) = 0.88137358701954302...
    let expected = Quaternion::new(FRAC_PI_2, -0.881373587019543, 0.0, 0.0);
    assert_close(a, expected, REL_TOL, "acos(i)");
}

/// A real number outside `[-1, 1]` singles out no direction for the vector part.
#[test]
fn test_acos_of_a_real_outside_the_unit_interval_is_nan() {
    for w in [2.0f64, -1.5] {
        assert!(Quaternion::from_real(w).acos().w.is_nan());
    }
}

/// `exp(a + b) = exp(a) exp(b)` for commuting `a` and `b`, here with parallel vector parts.
#[test]
fn test_exp_of_a_sum_of_commuting_arguments() {
    let a = Quaternion::new(0.3, 0.5, -1.0, 0.75);
    let b = Quaternion::new(-0.2, -0.25, 0.5, -0.375);
    assert_close((a + b).exp(), a.exp() * b.exp(), 2.0 * REL_TOL, "commuting");
}

/// For anticommuting `a = ti` and `b = tj` the two sides differ by the commutator term
/// `[a, b]/2 = t² k` to leading order.
#[test]
fn test_exp_of_a_sum_of_non_commuting_arguments_differs_by_the_commutator() {
    let t = 1e-3;
    let a = Quaternion::new(0.0, t, 0.0, 0.0);
    let b = Quaternion::new(0.0, 0.0, t, 0.0);
    let gap = a.exp() * b.exp() - (a + b).exp();
    let leading = Quaternion::new(0.0, 0.0, 0.0, t * t);
    assert_close(gap, leading, 2.0 * t, "t² k");
}

/// `cosh` and `exp` of the scalar part overflow near 710 while the function values are still representable.
#[test]
fn test_functions_near_the_overflow_threshold() {
    // e^710 (cos 0.8 + k sin 0.8), from mpmath. e^710 alone is above f64::MAX. The tolerance is that
    // of squaring e^355.
    let actual = Quaternion::new(710.0, 0.0, 0.0, 0.8).exp();
    let expected = Quaternion::new(1.556439142231316e+308, 0.0, 0.0, 1.6025697525437586e+308);
    assert_close(actual, expected, REL_TOL, "exp");

    // tanh(±x + v) → ±1 and tan(w ± x k) → ±k.
    let t = Quaternion::new(-800.0, 0.0, 1.0, 0.0).tanh();
    assert_eq!(t, Quaternion::new(-1.0, 0.0, 0.0, 0.0));
    let t = Quaternion::new(1.0, 0.0, 0.0, -800.0).tan();
    assert_eq!(t, Quaternion::new(0.0, 0.0, 0.0, -1.0));
}

// ---- Powers -------------------------------------------------------------------------------------

/// Reference values from mpmath, as `exp(n ln(q))` at `q = 0.5 + i - 2j + 3k`.
#[test]
fn test_powf_reference_values() {
    let q = Quaternion::new(0.5, 1.0, -2.0, 3.0);
    let cases = [
        (
            2.5,
            [
                -24.890514031514932,
                -3.240441314224275,
                6.48088262844855,
                -9.721323942672825,
            ],
        ),
        (
            -1.5,
            [
                -0.0754182744873204,
                -0.030357408711891957,
                0.060714817423783915,
                -0.09107222613567588,
            ],
        ),
    ];
    for (n, expected) in cases {
        assert_close(q.powf(n), quat(expected), 4.0 * REL_TOL, "powf");
    }
}

#[test]
fn test_powf_agrees_with_powi_and_with_a_square_root() {
    let q = Quaternion::new(-0.75, 0.5, -0.25, 0.125);
    for n in [-3, -1, 2, 5] {
        assert_close(q.powf(n as f64), q.powi(n), 8.0 * REL_TOL, "q^n");
    }
    let root = q.powf(0.5);
    assert!(root.w > 0.0);
    assert_close(root * root, q, 4.0 * REL_TOL, "(√q)²");
}

/// `q^p = exp(p ln(q))` with the exponent on the left; from mpmath. The other order gives
/// `(-0.0253.., -2.5176.., 0.2957.., 0.5898..)`.
#[test]
fn test_powc_reference_value() {
    let q = Quaternion::new(0.5, 1.0, -2.0, 3.0);
    let p = Quaternion::new(0.25, -0.5, 0.75, 0.125);
    let expected = quat([
        -0.025324183943712643,
        0.6466061502811523,
        2.352570935321703,
        0.9062885140972434,
    ]);
    assert_close(q.powc(p), expected, 8.0 * REL_TOL, "powc");
}

/// `(1 + i + j + k)² = -2 + 2(i + j + k)` and `(1 + i + j + k)³ = -8`.
#[test]
fn test_powi_on_hurwitz_integers() {
    let q = Quaternion::new(1.0, 1.0, 1.0, 1.0);
    assert_eq!(q.powi(1), q);
    assert_eq!(q.powi(2), Quaternion::new(-2.0, 2.0, 2.0, 2.0));
    assert_eq!(q.powi(3), Quaternion::from_real(-8.0));
    assert_eq!(q.powi(6), Quaternion::from_real(64.0));
    assert_eq!(q.powi(-2), Quaternion::new(-0.125, -0.125, -0.125, -0.125));
    assert_eq!(q.powi(-3), Quaternion::from_real(-0.125));
}

#[test]
fn test_powi_at_the_exponent_limits() {
    let j = Quaternion::new(0.0, 0.0, 1.0, 0.0);
    assert_eq!(j.powi(i32::MIN), Quaternion::one());
    assert_eq!(j.powi(i32::MAX), -j);
}

#[test]
fn test_every_power_with_exponent_zero_is_one() {
    for q in [Quaternion::zero(), Quaternion::new(1.0, -2.0, 3.0, 4.0)] {
        assert_eq!(q.powi(0), Quaternion::one());
        assert_eq!(q.powf(0.0), Quaternion::one());
        assert_eq!(q.powc(Quaternion::zero()), Quaternion::one());
    }
}

// ---- The end of the range -----------------------------------------------------------------------

/// Every component is finite and `|v| = √3 f64::MAX` is not. The plane of `q` is that of `v/|v|`.
#[test]
fn test_functions_of_a_quaternion_whose_norm_overflows() {
    let m = f64::MAX;
    let third = 3f64.sqrt().recip();
    let along = |w: f64, v: f64| Quaternion::new(w, v * third, -v * third, v * third);
    let ln_max = m.ln();
    let pi = std::f64::consts::PI;

    // |q| = √3 MAX at an angle of π/2, and 2 MAX at 2π/3 from the real axis.
    let q = Quaternion::new(0.0, m, -m, m);
    let want = along(3f64.ln() / 2.0 + ln_max, pi / 2.0);
    assert_close(q.ln(), want, REL_TOL, "ln(v)");
    let q = Quaternion::new(-m, m, -m, m);
    let want = along(2f64.ln() + ln_max, 2.0 * pi / 3.0);
    assert_close(q.ln(), want, REL_TOL, "ln(w + v)");
    // acos(z) = arg(z) - i ln(2|z|) for a large z in the upper half plane.
    let want = along(2.0 * pi / 3.0, -(4f64.ln() + ln_max));
    assert_close(q.acos(), want, REL_TOL, "acos(w + v)");
    // tan(w + v) tends to v/|v|.
    assert_close(q.tan(), along(0.0, 1.0), REL_TOL, "tan(w + v)");
    // sin(w + v) overflows along v/|v| with the sign of cos(w).
    let s = Quaternion::new(1.0, m, -m, m).sin();
    let inf = f64::INFINITY;
    assert_eq!(s, Quaternion::new(inf, inf, -inf, inf));
}

/// Name, function, `w`, and the real and imaginary part of the complex function at `w + iθ`.
type PeriodicCase = (
    &'static str,
    fn(Quaternion64) -> Quaternion64,
    f64,
    f64,
    f64,
);

/// `exp` and the hyperbolic functions have the period `2πi`. For `v = a(2, -2, 1)` with
/// `a = 3·2^1021` the length `θ = 3a` overflows and a quarter of it is an `f64`. Expected: mpmath at
/// 3000 bits.
#[test]
fn test_periodic_functions_of_a_quaternion_whose_vector_part_overflows() {
    let a = 3.0 * 2f64.powi(1021);
    let cases: [PeriodicCase; 8] = [
        (
            "exp",
            Quaternion64::exp,
            0.5,
            -0.8764415746088711,
            -1.396471265281233,
        ),
        (
            "sinh",
            Quaternion64::sinh,
            0.5,
            -0.2770083689611703,
            -0.955102166982435,
        ),
        (
            "cosh",
            Quaternion64::cosh,
            0.5,
            -0.5994332056477008,
            -0.441369098298798,
        ),
        (
            "tanh",
            Quaternion64::tanh,
            0.5,
            1.0604080959408113,
            0.8125522531271906,
        ),
        (
            "exp",
            Quaternion64::exp,
            -1.25,
            -0.15230270862370104,
            -0.24267031868315256,
        ),
        (
            "sinh",
            Quaternion64::sinh,
            -1.25,
            0.8515620596916589,
            -1.5995000052413229,
        ),
        (
            "cosh",
            Quaternion64::cosh,
            -1.25,
            -1.0038647683153599,
            1.3568296865581704,
        ),
        (
            "tanh",
            Quaternion64::tanh,
            -1.25,
            -1.06191211185863,
            0.15805528031641083,
        ),
    ];
    for (name, f, w, re, im) in cases {
        let got = f(Quaternion::new(w, 2.0 * a, -2.0 * a, a));
        let v = im / 3.0;
        let want = Quaternion::new(re, 2.0 * v, -2.0 * v, v);
        assert_close(got, want, 4.0 * REL_TOL, name);
    }

    // cosh² - sinh² = 1 in the other scalars, and e^q has the norm e^w.
    let a = 3.0 * 2f32.powi(125);
    let q = Quaternion::new(0.5f32, 2.0 * a, -2.0 * a, a);
    let one = q.cosh() * q.cosh() - q.sinh() * q.sinh();
    assert!((one - Quaternion::one()).norm() <= 1e-6, "f32: {one:?}");
    let a = Float106::from(3.0 * 2f64.powi(1021));
    let two = Float106::from(2.0);
    let q = Quaternion::new(Float106::from(0.5), two * a, -two * a, a);
    let one = q.cosh() * q.cosh() - q.sinh() * q.sinh();
    assert!((one - Quaternion::one()).norm() <= Float106::from(1e-30));
    let norm = q.exp().norm();
    assert!((norm - Float106::from(0.5).exp()).abs() <= Float106::from(1e-30));

    // An infinite component has no direction and no angle.
    assert!(
        Quaternion::new(0.0, f64::INFINITY, 1.0, 0.0)
            .exp()
            .w
            .is_nan()
    );
}

/// `|v|` is representable and `|z| = √2 f64::MAX` is not.
#[test]
fn test_acos_where_only_the_full_norm_overflows() {
    let m = f64::MAX;
    let want = Quaternion::new(
        std::f64::consts::FRAC_PI_4,
        0.0,
        -(1.5 * 2f64.ln() + m.ln()),
        0.0,
    );
    let got = Quaternion::new(m, 0.0, m, 0.0).acos();
    assert_close(got, want, REL_TOL, "acos");
}

/// `acos(iy) = π/2 - iy` for a tiny `y`. At the smallest `y` the vector part rounds to a zero, which
/// keeps the sign.
#[test]
fn test_acos_keeps_the_sign_of_a_vanishing_vector_part() {
    let r = Quaternion::new(0.0, 5e-324, 0.0, 0.0).acos();
    assert_eq!(r.w, std::f64::consts::FRAC_PI_2);
    assert!(r.x.is_sign_negative() && r.x.abs() <= 5e-324, "{r:?}");
}
