/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Arithmetic operation tests for `DoubleFloat`.

use deep_causality_num::{Float, Float106, FromPrimitive, One, Zero};

// =============================================================================
// Helper Functions
// =============================================================================

fn d(x: f64) -> Float106 {
    Float106::from(x)
}

/// Relative error of a computed value, or its magnitude where the reference is zero.
fn rel_err(got: Float106, want: Float106) -> f64 {
    let error = f64::from(<Float106 as Float>::abs(got - want));
    if want.is_zero() {
        error
    } else {
        error / want.hi().abs()
    }
}

fn pair((hi, lo): (f64, f64)) -> Float106 {
    Float106::from_raw(hi, lo)
}

/// Eight units of `2^-106`, above the error of every single operation on the operands below.
const TOL: f64 = 1e-31;

// =============================================================================
// Basic Arithmetic Tests
// =============================================================================

#[test]
fn test_addition_basic() {
    let a = d(1.0);
    let b = d(2.0);
    let c = a + b;
    assert_eq!(c, d(3.0));
}

#[test]
fn test_subtraction_basic() {
    let a = d(5.0);
    let b = d(3.0);
    let c = a - b;
    assert_eq!(c, d(2.0));
}

#[test]
fn test_subtraction_self() {
    let a = d(42.0);
    let c = a - a;
    assert!(c.is_zero());
}

#[test]
fn test_multiplication_basic() {
    let a = d(3.0);
    let b = d(4.0);
    let c = a * b;
    assert_eq!(c, d(12.0));
}

#[test]
fn test_multiplication_by_zero() {
    let a = d(42.0);
    let c = a * d(0.0);
    assert!(c.is_zero());
}

#[test]
fn test_division_basic() {
    let a = d(12.0);
    let b = d(4.0);
    let c = a / b;
    assert_eq!(c, d(3.0));
}

#[test]
fn test_division_by_self() {
    let a = d(42.0);
    let c = a / a;
    assert_eq!(c, d(1.0));
}

#[test]
fn test_negation() {
    let a = d(5.0);
    let b = -a;
    assert_eq!(b, d(-5.0));
    assert_eq!(-b, a);
}

#[test]
fn test_remainder() {
    let a = d(7.0);
    let b = d(3.0);
    let c = a % b;
    assert_eq!(c, d(1.0));
}

// =============================================================================
// Special Values Tests
// =============================================================================

#[test]
fn test_nan_propagation() {
    let nan = <Float106 as Float>::nan();
    assert!(nan.is_nan());
    assert!((nan + d(1.0)).is_nan());
    assert!((nan * d(1.0)).is_nan());
}

#[test]
fn test_infinity() {
    let inf = <Float106 as Float>::infinity();
    assert!(inf.is_infinite());
    assert!(!inf.is_finite());
    assert!(inf > d(f64::MAX));
}

#[test]
fn test_neg_infinity() {
    let neg_inf = <Float106 as Float>::neg_infinity();
    assert!(neg_inf.is_infinite());
    assert!(neg_inf < d(f64::MIN));
}

#[test]
fn test_zero_and_one() {
    let zero = Float106::zero();
    let one = Float106::one();

    assert!(zero.is_zero());
    assert!(one.is_one());
    assert_eq!(zero + one, one);
    assert_eq!(one * one, one);
}

// =============================================================================
// Comparison Tests
// =============================================================================

#[test]
fn test_equality() {
    let a = d(1.0);
    let b = d(1.0);
    assert_eq!(a, b);
}

#[test]
fn test_inequality() {
    let a = d(1.0);
    let b = d(2.0);
    assert_ne!(a, b);
}

#[test]
fn test_ordering() {
    let a = d(1.0);
    let b = d(2.0);
    assert!(a < b);
    assert!(b > a);
    assert!(a <= b);
    assert!(b >= a);
}

#[test]
fn test_ordering_with_lo_component() {
    let a = Float106::new(1.0, 1e-20);
    let b = Float106::new(1.0, 2e-20);
    assert!(a < b);
}

// =============================================================================
// Assignment Operator Tests
// =============================================================================

#[test]
fn test_add_assign() {
    let mut a = d(1.0);
    a += d(2.0);
    assert_eq!(a, d(3.0));
}

#[test]
fn test_sub_assign() {
    let mut a = d(5.0);
    a -= d(3.0);
    assert_eq!(a, d(2.0));
}

#[test]
fn test_mul_assign() {
    let mut a = d(3.0);
    a *= d(4.0);
    assert_eq!(a, d(12.0));
}

#[test]
fn test_div_assign() {
    let mut a = d(12.0);
    a /= d(4.0);
    assert_eq!(a, d(3.0));
}

#[test]
fn test_rem_assign() {
    let mut a = d(7.0);
    a %= d(3.0);
    assert_eq!(a, d(1.0));
}

// =============================================================================
// Accuracy against exact rational arithmetic
// =============================================================================
//
// Expected values come from Python's `fractions.Fraction` on operands with both words full, each
// result split into the nearest `f64` and the nearest `f64` to the rest. With a zero low word the
// cross terms of a product and the correction terms of a quotient vanish and nothing checks them.

/// `[a, b, a + b, a − b, a · b, a / b]`, each a `(hi, lo)` pair.
#[rustfmt::skip]
const EXACT: [[(f64, f64); 6]; 13] = [
    [
        (0.4183142249636291, 1.4072242594675332e-17), (-116.52297287621006, -6.239603342888855e-15),
        (-116.10465865124644, -5.078825234746237e-16), (116.9412871011737, -2.239530552898917e-15),
        (-48.74321708916979, 4.372206712681904e-17), (-0.0035899721285692866, 1.2182635126968236e-19),
    ],
    [
        (0.03582789180449716, -2.9366643460019043e-18), (-0.14395124173550436, 3.112359783253617e-18),
        (-0.1081233499310072, -6.763198466655516e-18), (0.17977913354000152, -1.298791803316275e-17),
        (-0.005157469514022665, -3.3425178080171e-20), (-0.2488890778054366, 6.721617456344973e-18),
    ],
    [
        (20.63973036555346, 2.0754602918688174e-17), (6.304836938723625, 3.813793362439639e-16),
        (26.944567304277086, 4.0213393916265207e-16), (14.334893426829836, -3.6062473332527573e-16),
        (130.13013441403714, -6.1410781258807675e-15), (3.273634285255892, -1.5633874482546588e-16),
    ],
    [
        (-13.95544596043329, -3.808905773351778e-17), (489.98970876345174, 7.968350559845636e-15),
        (476.03426280301846, -9.515226948891343e-16), (-503.945154723885, -1.6888223814580405e-14),
        (-6838.024901816797, 2.1059753672323454e-13), (-0.028481100135044762, 9.27800241699562e-21),
    ],
    [
        (0.08213483345382488, 4.541687680119637e-18), (0.012925473849014095, -9.365843589349856e-21),
        (0.09506030730283899, -2.4065720673769413e-18), (0.0692093596048108, -2.3878403801982415e-18),
        (0.0010616316419005416, 7.827732476611084e-20), (6.354493027742253, 3.6353204968270307e-16),
    ],
    [
        (0.16184585997965453, 5.650607706250443e-18), (-24.244729531345172, 1.8230890985988136e-16),
        (-24.08288367136552, 1.436960420269433e-15), (24.406575391324825, 1.0723426005496701e-15),
        (-3.923909100974686, -1.2079679992088218e-17), (-0.006675506929058938, 3.0090472518169927e-19),
    ],
    [
        (-1.4339828038081472, 1.461279176705543e-17), (-9.682144141207791e-19, -1.4394071579227562e-35),
        (-1.4339828038081472, 1.364457735293465e-17), (-1.4339828038081472, 1.558100618117621e-17),
        (1.3884028202483774e-18, 7.439936134642479e-36), (1.4810591361731848e+18, -84.77466411622427),
    ],
    [
        (-1.6860403292475536e-18, -4.049791136058203e-35), (-1.1834887298794612, 7.633605547559692e-17),
        (-1.1834887298794612, 7.465001514634938e-17), (1.1834887298794612, -7.802209580484447e-17),
        (1.995409727786736e-18, -1.4744132672714e-34), (1.424635728824623e-18, 7.092763089047092e-35),
    ],
    [
        (5.0456697937592706e+150, -1.6971097978157443e+131), (3.4190589077147537e+120, -2.1689747863802843e+104),
        (5.0456697937592706e+150, -1.6971097977815538e+131), (5.0456697937592706e+150, -1.6971097978499348e+131),
        (1.72514422537399e+271, -1.0036943293515133e+255), (1.475748131269174e+30, -102368906876188.1),
    ],
    [
        (4.616456572526767e-127, 3.29232733692252e-143), (-3.835189347574009e-130, 3.79620463827751e-146),
        (4.612621383179193e-127, 2.727531942528797e-143), (4.620291761874341e-127, 3.857122731316243e-143),
        (-1.7704985070492673e-256, -1.2792172078834778e-272), (-1203.7102093660533, -8.461599311766655e-14),
    ],
    [
        (0.0, 0.0), (-2.1816763077903967, 5.474482401572561e-17),
        (-2.1816763077903967, 5.474482401572561e-17), (2.1816763077903967, -5.474482401572561e-17),
        (0.0, 0.0), (0.0, 0.0),
    ],
    [
        (1.0, 0.0), (11.617539350395633, 6.457769507444085e-16),
        (12.617539350395633, 6.457769507444085e-16), (-10.617539350395633, -6.457769507444085e-16),
        (11.617539350395633, 6.457769507444085e-16), (0.08607674739366776, -1.9220432895450525e-18),
    ],
    [
        (3.0, 0.0), (7.0, 0.0),
        (10.0, 0.0), (-4.0, 0.0),
        (21.0, 0.0), (0.42857142857142855, 2.3790493384824782e-17),
    ],
];

/// `[a, b, a % b]`.
#[rustfmt::skip]
const REMAINDERS: [[(f64, f64); 3]; 27] = [
    [
        (416.79964916678864, 9.890414476096106e-15), (-4.795978344311923, 3.183319642528228e-17),
        (4.34551155596329, 1.9357149286862912e-16),
    ],
    [
        (-440.7984195801962, 2.0093706328330612e-14), (-6.057878805453558, 3.0723466585981543e-17),
        (-4.631145587540022, 1.1804834013743635e-16),
    ],
    [
        (271.7134708857595, -2.206941460923755e-14), (-7.59112198903739, 3.330107495168151e-17),
        (6.024201269450806, 4.1240508687430765e-16),
    ],
    [
        (505.22906949494035, -1.6709122474076225e-14), (4.348647633575894, -3.6993483123769786e-16),
        (0.7859440001367068, 2.0545683430322497e-18),
    ],
    [
        (-384.91325575090724, 2.3816138643959076e-14), (-7.487336311023718, 1.4766867347367747e-16),
        (-3.0591038886976114, -1.4626446765079164e-16),
    ],
    [
        (-2073902456812747.8, 0.08742844063266915), (-0.13649540550732672, -9.517054094940283e-18),
        (-0.06377195709644377, -5.109715556503257e-20),
    ],
    [
        (1.3984556332951872e+27, 86118219386.78424), (-1.1346658774144067, 2.909890906180846e-17),
        (0.3067600171878553, 6.426524919833906e-18),
    ],
    [
        (3.0, -1e-20), (1.0, 0.0),
        (1.0, -1e-20),
    ],
    [
        (7.0, -1e-17), (3.5, 0.0),
        (3.5, -1e-17),
    ],
    [
        (-3.0, 1e-20), (1.0, 0.0),
        (-1.0, 1e-20),
    ],
    [
        (1.329227995784916e+36, 0.0), (3.0, 0.0),
        (1.0, 0.0),
    ],
    [
        (-5.269634837398265e+307, 2.829763848479975e+291), (-1.1526401893668782e+301, -1.0475532668291054e+285),
        (-1.8285171703707764e+300, 1.255860645282409e+284),
    ],
    [
        (-0.2485485316970513, 9.387010088446777e-18), (18.191443116147063, -7.152585634776635e-16),
        (-0.2485485316970513, 9.387010088446777e-18),
    ],
    [
        (1e+17, 3.0), (7.0, 0.0),
        (1.0, 0.0),
    ],
    [
        (1e300, 0.0), (1e-300, 0.0),
        (4.891554850853602e-301, 0.0),
    ],
    [
        (-1e300, 3e283), (1e-300, -2e-317),
        (-3.3649535019478926e-301, 4.91621e-318),
    ],
    [
        (1.7976931348623157e308, 9.9e291), (3e-308, 0.0),
        (2.3677256967037316e-308, 0.0),
    ],
    [
        (1.7976931348623157e308, 9.9e291), (5e-324, 0.0),
        (0.0, 0.0),
    ],
    [
        (1.7976931348623157e308, -9.9e291), (1.25e308, 3e291),
        (5.476931348623156e307, -2.9207984523264006e291),
    ],
    [
        (1e300, 0.0), (0.7, 1e-200),
        (0.09049703762751624, -1.0163478057088492e-18),
    ],
    [
        (1e300, 0.0), (1.0, 5e-324),
        (1.0, -4.940656458412466e-24),
    ],
    [
        (1e200, 0.0), (3.0, 0.0),
        (2.0, 0.0),
    ],
    [
        (1000.0, 5e-324), (7.0, -3e-300),
        (6.0, 4.26e-298),
    ],
    [
        (6.0, 1e-320), (3.0, 0.0),
        (1e-320, 0.0),
    ],
    [
        (1493269.0357261826, -9.639181014194763e-11), (1.0641390156000863, 9.599521543449748e-17),
        (1.2732377590447656e-07, 1.3488094257338434e-24),
    ],
    [
        (2142589.954462622, 2.246413583014937e-10), (1.0619450817588736, 9.022681347024989e-17),
        (1.8268820734270202e-07, -6.783646762819954e-24),
    ],
    [
        (2394129.5258506555, 1.6986192487644063e-10), (1.1625695796428528, 7.319956535553213e-17),
        (2.0413576116741736e-07, -5.307639087449366e-25),
    ],
];

/// `[a, b, c, a · b + c]`.
#[rustfmt::skip]
const FUSED: [[(f64, f64); 4]; 7] = [
    [
        (7.136555750903747, 1.251819507897348e-16), (0.8502448349828993, 4.600731235139863e-17),
        (-3.9448912202874813, 1.64172493688915e-16), (2.122928446485936, 5.236515425985567e-17),
    ],
    [
        (6.8162224071533135, 8.733325595803512e-17), (0.839234593843883, -5.439118738238099e-17),
        (3.5897058494431358, -5.004358598520887e-17), (9.310115492860021, -1.4905632800416616e-17),
    ],
    [
        (-5.663488668919633, 2.336343925925457e-16), (0.8566954994462695, 5.3328279064871905e-17),
        (-2.6418294061563747, 1.4324822942107385e-16), (-7.493714659984768, 2.2241690125495433e-16),
    ],
    [
        (6.337281621682455, -1.7250436444281107e-16), (0.507424104475299, -3.6029291775940093e-17),
        (3.193100151735369, 2.2569602328883836e-17), (6.408789603425358, 4.171745214376743e-16),
    ],
    [
        (10.550786466038952, -2.685475009601487e-16), (45.64641157795398, 1.4425711663151661e-15),
        (-481.60554149992055, 1.0219098001273529e-14), (-1.4176141341121836e-31, 3.744517520223593e-48),
    ],
    [
        (-15.476512685263845, 8.826638787805357e-16), (37.182680778568525, -1.3359463265883188e-15),
        (575.4582307416318, 3.267611403269295e-14), (-2.5582633079794185e-30, -7.560121853727961e-47),
    ],
    [
        (12.852146335773035, 5.743926490084712e-16), (46.24582218824948, 3.181562602456548e-15),
        (-594.3580741815219, 2.1001353713573073e-14), (9.276377635426064e-31, -4.617027841722579e-47),
    ],
];

#[test]
fn test_operations_match_exact_rational_arithmetic() {
    for row in EXACT {
        let [a, b, sum, difference, product, quotient] = row.map(pair);
        for (tag, got, want) in [
            ("a + b", a + b, sum),
            ("b + a", b + a, sum),
            ("a - b", a - b, difference),
            ("b - a", b - a, -difference),
            ("a * b", a * b, product),
            ("b * a", b * a, product),
            ("a / b", a / b, quotient),
            ("-a / b", -a / b, -quotient),
        ] {
            let e = rel_err(got, want);
            assert!(e <= TOL, "{tag} for a = {a:?}, b = {b:?}: {e:e}");
        }
    }
}

#[test]
fn test_f64_operands_match_the_widened_operand() {
    // The `f64` forms of `*` and `/` have kernels of their own; the full kernels on a widened
    // operand are the independent path.
    for row in EXACT {
        let [a, b, ..] = row.map(pair);
        let y = b.hi();
        let e = rel_err(a * y, a * d(y));
        assert!(e <= TOL, "{a:?} * {y:e}: {e:e}");
        let e = rel_err(a / y, a / d(y));
        assert!(e <= TOL, "{a:?} / {y:e}: {e:e}");
    }
}

#[test]
fn test_remainder_matches_exact_rational_arithmetic() {
    for row in REMAINDERS {
        let [a, b, want] = row.map(pair);
        for (x, y, w) in [(a, b, want), (-a, b, -want), (a, -b, want)] {
            let got = x % y;
            let error = f64::from(<Float106 as Float>::abs(got - w));
            let bound = TOL * want.hi().abs();
            assert!(error <= bound, "{x:?} % {y:?} = {got:?}: {error:e}");
        }
    }
}

#[test]
fn test_remainder_is_below_the_divisor_for_every_finite_quotient() {
    for e in (0..1000).step_by(37) {
        let a = d(2f64.powi(e)) * (d(4.0) / d(3.0));
        for b in [d(0.7), d(3.0) / d(7.0), d(1e5) / d(7.0)] {
            let r = a % b;
            assert!(r >= d(0.0) && r < b, "{a:?} % {b:?} = {r:?}");
            assert_eq!(-a % b, -r);
        }
    }
}

#[test]
fn test_remainder_special_cases_follow_ieee_754() {
    let inf = d(f64::INFINITY);
    // A finite value modulo an infinity is itself, low word included.
    let x = Float106::new(-5.0, 1e-20);
    assert_eq!(x % inf, x);
    assert_eq!(x % -inf, x);
    // A zero remainder has the sign of the dividend.
    assert!((d(-6.0) % d(3.0)).hi().is_sign_negative());
    assert!((d(6.0) % d(-3.0)).hi().is_sign_positive());
    // The boundary |a| = |b|.
    assert_eq!(d(3.0) % d(3.0), d(0.0));
    assert_eq!(d(3.0) % Float106::new(3.0, 1e-20), d(3.0));
    // Dividends one low-word step above the divisor, where the rounded quotient can fall below one.
    for n in 1..200 {
        let b = d(n as f64) / d(7.0);
        let step = Float106::from(b.hi().abs() * 2f64.powi(-105));
        assert_eq!((b + step) % b, (b + step) - b, "n = {n}");
    }
}

#[test]
fn test_fused_multiply_add_matches_exact_rational_arithmetic() {
    // The last three rows subtract the rounded product, so the answer is its rounding error.
    for row in FUSED {
        let [a, b, c, want] = row.map(pair);
        let got = Float::mul_add(a, b, c);
        let scale = (a.hi() * b.hi()).abs().max(1.0);
        let error = f64::from(<Float106 as Float>::abs(got - want));
        // Relative to the result, or 2^-155 of the terms that cancel.
        let bound = (TOL * want.hi().abs()).max(2f64.powi(-155) * scale);
        assert!(error <= bound, "{a:?} * {b:?} + {c:?} = {got:?}: {error:e}");
    }
}

// =============================================================================
// Algebraic Property Tests
// =============================================================================

#[test]
fn test_ring_laws_hold_to_the_precision_of_the_type() {
    let a = d(1.0) / d(3.0);
    let b = d(2.2) / d(7.0);
    let c = d(-3.3) / d(11.0);
    for (tag, lhs, rhs) in [
        ("a + b = b + a", a + b, b + a),
        ("ab = ba", a * b, b * a),
        ("(a + b) + c = a + (b + c)", (a + b) + c, a + (b + c)),
        ("(ab)c = a(bc)", (a * b) * c, a * (b * c)),
        ("a(b + c) = ab + ac", a * (b + c), a * b + a * c),
        ("(a / b)b = a", a / b * b, a),
        ("(a + b) - b = a", (a + b) - b, a),
    ] {
        let e = rel_err(lhs, rhs);
        assert!(e <= 1e-30, "{tag}: {e:e}");
    }
}

#[test]
fn test_addition_keeps_a_term_below_f64_resolution() {
    for tiny in [1e-17, 1e-20, -1e-25] {
        let sum = d(1.0) + d(tiny);
        assert_eq!((sum.hi(), sum.lo()), (1.0, tiny));
    }
}

// =============================================================================
// Normalization
// =============================================================================

#[test]
fn test_new_holds_the_exact_sum_in_either_order() {
    // The low word is at most half a unit in the last place of the high word, whichever component
    // is larger. 0.1 + 0.2 rounds, and the low word is the rounding error: with the exact values of
    // the three doubles it is −2^-55 (Python `fractions`).
    for (x, y, hi, lo) in [
        (1.0, 1e-20, 1.0, 1e-20),
        (0.1, 0.2, 0.30000000000000004, -2.7755575615628914e-17),
        (2.0, 3.0, 5.0, 0.0),
        (1.0, -1.0, 0.0, 0.0),
    ] {
        for (a, b) in [(x, y), (y, x)] {
            let got = Float106::new(a, b);
            assert_eq!((got.hi(), got.lo()), (hi, lo), "new({a:e}, {b:e})");
        }
    }
}

#[test]
fn test_results_at_the_last_finite_value_overflow_to_infinity_not_nan() {
    // The high words alone stay finite here and the correction crosses the boundary.
    let max = d(f64::MAX);
    let half_ulp = 2f64.powi(970);
    let inf = d(f64::INFINITY);
    assert_eq!(Float106::new(f64::MAX, half_ulp), inf);
    assert_eq!(Float106::new(-f64::MAX, -half_ulp), -inf);
    assert_eq!(
        Float106::new(f64::MAX, half_ulp / 2.0) + d(half_ulp / 2.0),
        inf
    );
    assert_eq!(max * Float106::new(1.0, 1.1e-16), inf);
    // A correction of the other sign keeps the value finite.
    let below = max * Float106::new(1.0, -5e-17);
    assert!(below.is_finite() && below < max);
}

#[test]
fn test_division_near_the_ends_of_the_range_keeps_both_words() {
    // Scaling both operands by the same power of two leaves the quotient unchanged. The low word
    // of the divisor stays in the normal range, so the scaled operands are exact.
    let a = d(4.0) / d(3.0);
    for b in [d(3.0), d(5.0), d(9.0) / d(7.0)] {
        let want = a / b;
        for k in [1022, 1023, -899, -900, -901, -960] {
            let s = 2f64.powi(k);
            let e = rel_err((a * s) / (b * (s / 8.0)) / 8.0, want);
            assert!(e <= TOL, "k = {k}, b = {b:?}: {e:e}");
        }
        for y in [3.0, 5.0, 7.0] {
            for k in [1022, 1023, -899, -900, -901, -960] {
                let s = 2f64.powi(k);
                let e = rel_err((a * s) / (y * (s / 8.0)) / 8.0, a / y);
                assert!(e <= TOL, "f64 divisor, k = {k}, y = {y}: {e:e}");
            }
        }
    }
    // The first quotient of MAX / 3 rounds up, and multiplied back it overflows for some divisors.
    for n in 3..200 {
        let q = d(f64::MAX) / d(n as f64);
        let e = rel_err(q * 0.5 * d(n as f64), d(f64::MAX * 0.5));
        assert!(e <= TOL, "MAX / {n} = {q:?}");
    }
}

#[test]
fn test_signed_zeros_and_infinities_follow_f64() {
    let special = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        3.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        1e-300,
    ];
    let agree = |got: Float106, want: f64, what: String| {
        if want.is_nan() {
            assert!(got.is_nan(), "{what} = {got:?}, want NaN");
        } else {
            assert_eq!(got.hi().to_bits(), want.to_bits(), "{what} = {got:?}");
            assert!(got.lo().is_finite(), "{what} = {got:?}");
        }
    };
    for x in special {
        for y in special {
            let (a, b) = (d(x), d(y));
            agree(a + b, x + y, format!("{x:e} + {y:e}"));
            agree(a - b, x - y, format!("{x:e} - {y:e}"));
            agree(a * b, x * y, format!("{x:e} * {y:e}"));
            agree(a * y, x * y, format!("{x:e} * f64 {y:e}"));
            agree(a / b, x / y, format!("{x:e} / {y:e}"));
            agree(a / y, x / y, format!("{x:e} / f64 {y:e}"));
            for z in [0.0, -0.0, 1.0, f64::INFINITY, f64::NEG_INFINITY] {
                // An underflowing product is compared by neither side's rounding.
                if x * y != 0.0 || x == 0.0 || y == 0.0 {
                    let got = Float::mul_add(a, b, d(z));
                    agree(got, x.mul_add(y, z), format!("{x:e} * {y:e} + {z:e}"));
                }
            }
        }
    }
}

#[test]
fn test_fused_multiply_add_where_the_product_alone_overflows() {
    let max = d(f64::MAX);
    let two = d(2.0);
    assert_eq!(Float::mul_add(two, max, -max), max);
    assert_eq!(
        Float::mul_add(two, max, d(f64::NEG_INFINITY)),
        d(f64::NEG_INFINITY)
    );
    assert_eq!(Float::mul_add(two, max, max), d(f64::INFINITY));
    assert_eq!(Float::mul_add(max, max, -max), d(f64::INFINITY));
}

/// `s² − 2¹⁰²³` at `s = 2⁵¹²(1 + 2⁻⁶⁰)` is `2¹⁰²³(1 + 2⁻⁵⁸ + 2⁻¹¹⁹)`. The second term comes from the low
/// words of the factors alone.
#[test]
fn test_fused_multiply_add_keeps_the_low_words_where_the_product_alone_overflows() {
    let s = Float106::new(2f64.powi(512), 2f64.powi(452));
    let b = d(2f64.powi(1023));
    let want = Float106::new(2f64.powi(1023), 2f64.powi(965));
    assert_eq!(Float::mul_add(s, s, -b), want);
    assert_eq!(Float::mul_add(-s, s, b), -want);
}

// =============================================================================
// Conversion Tests
// =============================================================================

#[test]
fn test_from_f64() {
    let x = Float106::from(42.0);
    assert_eq!(x.hi(), 42.0);
    assert_eq!(x.lo(), 0.0);
}

#[test]
fn test_to_f64() {
    let x = d(42.0);
    assert_eq!(x.to_f64(), 42.0);
}

#[test]
fn test_from_i32() {
    let x: Float106 = 42_i32.into();
    assert_eq!(x.hi(), 42.0);
}

#[test]
fn test_into_f64() {
    let x = d(42.0);
    let y: f64 = x.into();
    assert_eq!(y, 42.0);
}

// Note: Reference operation impls exist but are trivial passthrough
// to owned operations, so we don't test them separately to avoid
// clippy::op_ref warnings.

// Division follows IEEE 754 where the double-double refinement cannot go.

#[test]
fn test_division_by_zero_is_infinite_with_the_sign_of_the_dividend() {
    let q = Float106::from(1.0) / Float106::from(0.0);
    assert!(q.is_infinite() && q > Float106::from(0.0));
    let q = Float106::from(-1.0) / Float106::from(0.0);
    assert!(q.is_infinite() && q < Float106::from(0.0));
    let q = Float106::from(1.0) / 0.0;
    assert!(q.is_infinite() && q > Float106::from(0.0));
    assert!((Float106::from(0.0) / Float106::from(0.0)).is_nan());
}

#[test]
fn test_division_by_infinity_is_zero_and_of_infinity_is_infinite() {
    let inf = Float106::from(f64::INFINITY);
    assert_eq!(Float106::from(3.0) / inf, Float106::from(0.0));
    assert!((inf / Float106::from(2.0)).is_infinite());
    assert!((inf / inf).is_nan());
}

// Overflow of the high-word sum. The operands are finite, so the non-finite guard in `Add` does
// not fire, but the sum is not representable.

#[test]
fn test_addition_overflowing_finite_operands_is_infinite_not_nan() {
    // Oracle: IEEE 754-2019 §7.4. `f64::MAX + f64::MAX` overflows, and in the default
    // round-to-nearest mode an overflow delivers an infinity carrying the sign of the exact
    // result. `f64` itself is the independent implementation of that rule, and both low words are
    // zero, so the double-double sum has exactly the same exact value as the `f64` sum.
    let overflow = f64::MAX + f64::MAX;
    assert!(overflow.is_infinite() && overflow > 0.0, "f64 oracle");

    let a = d(f64::MAX);
    let b = d(f64::MAX);
    let sum = a + b;
    assert!(
        sum.is_infinite() && sum > Float106::zero(),
        "a finite pair whose sum overflows must give +inf, got hi={} lo={}",
        sum.hi(),
        sum.lo()
    );

    // The negative side, and the mixed pair whose exact sum is representable, both follow the
    // same rule: -inf, and 0 without an intermediate overflow.
    let neg = d(-f64::MAX) + d(-f64::MAX);
    assert!(
        neg.is_infinite() && neg < Float106::zero(),
        "got hi={} lo={}",
        neg.hi(),
        neg.lo()
    );
    assert_eq!((d(f64::MAX) + d(-f64::MAX)).hi(), 0.0);
}

#[test]
fn test_subtraction_overflowing_finite_operands_is_infinite_not_nan() {
    // `Sub` is `self + (-rhs)` and negation is exact, so it inherits `Add`'s guard rather than
    // carrying one. Pinned rather than assumed, and pinned on all three forms, because that
    // inheritance is the whole reason `Sub` needs no guard of its own. Same IEEE 754 §7.4 oracle.
    for (tag, diff) in [
        ("Float106 - Float106", d(f64::MAX) - d(-f64::MAX)),
        ("Float106 - f64", d(f64::MAX) - (-f64::MAX)),
        ("f64 - Float106", f64::MAX - d(-f64::MAX)),
    ] {
        assert_eq!(diff.hi(), f64::INFINITY, "{tag} high word");
        assert_eq!(diff.lo(), 0.0, "{tag} low word");
    }
    let neg = d(-f64::MAX) - d(f64::MAX);
    assert_eq!(neg.hi(), f64::NEG_INFINITY);
    assert_eq!(neg.lo(), 0.0);
}

// The remaining error-free transforms: `two_prod`'s FMA error term is `a·b − inf = −inf` on an
// overflowing product, and the division's refinement multiplies its first quotient back by the
// divisor. Adding either to the infinity is NaN, so both are guarded.

#[test]
fn test_multiplication_overflowing_finite_operands_is_infinite_not_nan() {
    // Oracle: IEEE 754-2019 §7.4 — an overflow under round-to-nearest delivers an infinity with
    // the sign of the exact result. `f64` is the independent implementation of that rule, and
    // every operand below has a zero low word, so the double-double product has the same exact
    // value as the `f64` product.
    assert!((1e200_f64 * 1e200_f64).is_infinite(), "f64 oracle");

    for (tag, got, want) in [
        ("1e200 · 1e200", d(1e200) * d(1e200), f64::INFINITY),
        ("−1e200 · 1e200", d(-1e200) * d(1e200), f64::NEG_INFINITY),
        ("MAX · 2", d(f64::MAX) * d(2.0), f64::INFINITY),
    ] {
        assert_eq!(got.hi(), want, "{tag} high word");
        assert_eq!(got.lo(), 0.0, "{tag} low word");
    }

    // The two answers the guard must not disturb. `inf · 0` is §7.2 invalid, so NaN; and a product
    // below the range underflows to zero (§7.5) without ever reaching the guard.
    assert!((d(f64::INFINITY) * d(0.0)).is_nan());
    assert_eq!((d(1e-200) * d(1e-200)).hi(), 0.0);
}

#[test]
fn test_multiplication_by_f64_guards_non_finite_operands_and_overflow() {
    // IEEE 754-2019 §7.4 for the overflow and §6.1 for the infinite operand.
    assert!((2.0_f64 * f64::INFINITY).is_infinite(), "f64 oracle");

    for (tag, got, want) in [
        ("1e200 · 1e200", d(1e200) * 1e200_f64, f64::INFINITY),
        ("MAX · 2", d(f64::MAX) * 2.0_f64, f64::INFINITY),
        ("2 · inf", d(2.0) * f64::INFINITY, f64::INFINITY),
        ("inf · 2", d(f64::INFINITY) * 2.0_f64, f64::INFINITY),
        // `f64 * Float106` delegates here, so it is the same guard seen from the other side.
        (
            "f64 lhs: 1e200 · 1e200",
            1e200_f64 * d(1e200),
            f64::INFINITY,
        ),
    ] {
        assert_eq!(got.hi(), want, "{tag} high word");
        assert_eq!(got.lo(), 0.0, "{tag} low word");
    }

    // §7.2 invalid operations stay NaN.
    assert!((d(f64::INFINITY) * 0.0_f64).is_nan());
    assert!((d(2.0) * f64::NAN).is_nan());
}

#[test]
fn test_division_overflowing_finite_operands_is_infinite_not_nan() {
    // Oracle: IEEE 754-2019 §7.4 again, on the quotient rather than the sum or product.
    assert!((f64::MAX / 1e-200).is_infinite(), "f64 oracle");

    for (tag, got, want) in [
        ("MAX / 1e-200", d(f64::MAX) / d(1e-200), f64::INFINITY),
        ("1e300 / 1e-300", d(1e300) / d(1e-300), f64::INFINITY),
        ("−1e300 / 1e-300", d(-1e300) / d(1e-300), f64::NEG_INFINITY),
        ("f64 divisor", d(f64::MAX) / 1e-200_f64, f64::INFINITY),
        ("f64 dividend", 1e300_f64 / d(1e-300), f64::INFINITY),
    ] {
        assert_eq!(got.hi(), want, "{tag} high word");
        assert_eq!(got.lo(), 0.0, "{tag} low word");
    }

    // The guard's existing cases are unchanged: a quotient below the range underflows to zero.
    assert_eq!((d(1e-300) / d(1e300)).hi(), 0.0);
}

#[test]
fn test_remainder_is_exact_where_the_quotient_leaves_the_range() {
    // IEEE 754-2019 §5.3.1 defines the remainder of every pair of finite operands with b ≠ 0. For
    // zero low words it is the `f64` remainder, which is exact.
    for a in [f64::MAX, 1e300, 2f64.powi(1023), 1e17, 5.0] {
        for b in [5e-324, 3e-320, 1e-300, 0.7, 1e290] {
            assert_eq!(d(a) % d(b), d(a % b), "{a:e} % {b:e}");
            assert_eq!(d(-a) % d(b), d(-a % b), "-{a:e} % {b:e}");
        }
    }
    // (n·b + r) % b = r for b = 1 + 2^-1000 and n = 2^1000, which needs n·b = 2^1000 + 1.
    let b = Float106::new(1.0, 2f64.powi(-1000));
    let a = Float106::new(2f64.powi(1000), 1.0 + 0.375);
    assert_eq!(a % b, d(0.375));
    // §7.2 makes these invalid.
    assert!((d(1.0) % d(0.0)).is_nan());
    assert!((d(1.0) % d(f64::NAN)).is_nan());
    assert!((d(f64::INFINITY) % d(2.0)).is_nan());
    assert!((d(f64::NAN) % d(2.0)).is_nan());
}

#[test]
fn test_remainder_matches_the_integer_remainder() {
    // Integers below 2^106 are exact in both words, and `u128` has an exact remainder of its own.
    // The sizes give quotients from one to 2^105.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let to_float = |n: u128| Float106::from_u128(n).expect("exact below 2^106");
    for i in 0..6_000_u32 {
        let wide = |a: u64, b: u64| (u128::from(a) << 64 | u128::from(b)) >> 22;
        let a = wide(next(), next()) | 1 << 105;
        let b = (wide(next(), next()) >> (i % 105)) | 1;
        assert_eq!(to_float(a) % to_float(b), to_float(a % b), "{a} % {b}");
        // One below and one above a multiple.
        let multiple = (a / b).max(1) * b;
        for near in [multiple - 1, multiple, multiple + 1] {
            let want = to_float(near % b);
            assert_eq!(to_float(near) % to_float(b), want, "{near} % {b}");
        }
        // The largest dividend, where the product of quotient and divisor can overflow.
        let y = next() as f64 / 1e3;
        assert_eq!(d(f64::MAX) % d(y), d(f64::MAX % y), "MAX % {y:e}");
    }
}

#[test]
fn test_remainder_undoes_the_addition_of_a_multiple() {
    // b has 20 bits and n has 33, so n·b fits one word and r, below b, fits the other.
    let b = d(f64::from(0xF_1234_u32) * 2f64.powi(-10));
    for n in [1u64, 2, 3, 1000, 0x1_2345_6789, 0x1_FFFF_FFFF] {
        for r in [0.0, 2f64.powi(-60), 0.1, 960.0] {
            let a = b * d(n as f64) + d(r);
            assert_eq!(a % b, d(r), "n = {n}, r = {r:e}");
        }
    }
}

/// The high words cancel down to the size of the low words, so the rounding error of the low-word
/// sum decides the last digits of the result.
///
/// With x = 1 + (2⁻⁵⁵ + 2⁻¹⁰⁷) and y = -(1 - 2⁻⁵³) + (2⁻⁵⁶ + 2⁻¹⁰⁸), the exact sum is
/// 2⁻⁵³ + 2⁻⁵⁵ + 2⁻⁵⁶ + 2⁻¹⁰⁷ + 2⁻¹⁰⁸ = 11·2⁻⁵⁶ + 3·2⁻¹⁰⁸, which a double-double holds exactly.
#[test]
fn test_add_and_sub_keep_the_low_words_under_cancellation() {
    let p = |k: i32| 2f64.powi(k);
    let x = Float106::from_raw(1.0, p(-55) + p(-107));
    let y = Float106::from_raw(-(1.0 - p(-53)), p(-56) + p(-108));

    for sum in [x + y, y + x, x - (-y)] {
        assert_eq!(sum.hi(), 11.0 * p(-56));
        assert_eq!(sum.lo(), 3.0 * p(-108));
    }
    for negated in [-x - y, -y - x] {
        assert_eq!(negated.hi(), -11.0 * p(-56));
        assert_eq!(negated.lo(), -3.0 * p(-108));
    }
}
