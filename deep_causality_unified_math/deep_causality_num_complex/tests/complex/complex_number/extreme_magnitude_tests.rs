/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Norm, inverse and quotient of complex numbers whose squared norm leaves the floating-point range.
//!
//! Every law here is invariant under a power of two, so the exact answer at any scale follows from
//! the answer near one.

use deep_causality_algebra::{ComplexField, DivisionAlgebra, Normed};
use deep_causality_num::{BFloat16, Float, Float106};
use deep_causality_num_complex::Complex;

/// Powers of two at which `|z|²` overflows, underflows, and stays in range.
const SCALES: [i32; 9] = [-1040, -1000, -600, -120, 0, 120, 600, 1000, 1020];

/// `2^k`, assembled from two factors so that a subnormal result is exact.
fn pow2(k: i32) -> f64 {
    2f64.powi(k / 2) * 2f64.powi(k - k / 2)
}

/// `|3 + 4i| = 5` at every scale, through each of the three norms.
#[test]
fn test_norm_is_homogeneous_over_the_whole_range() {
    for k in SCALES {
        let p = pow2(k);
        let z = Complex::new(-3.0 * p, 4.0 * p);
        assert_eq!(z.norm(), 5.0 * p, "inherent norm at 2^{k}");
        assert_eq!(ComplexField::norm(&z), 5.0 * p, "field norm at 2^{k}");
        assert_eq!(z.modulus(), 5.0 * p, "modulus at 2^{k}");
    }
}

#[test]
fn test_norm_of_non_finite_and_zero_components() {
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    assert_eq!(Complex::new(-inf, 1.0).norm(), inf);
    assert_eq!(Complex::new(1.0, -inf).norm(), inf);
    assert_eq!(Complex::new(-inf, inf).norm(), inf);
    assert_eq!(Complex::new(0.0, -0.0).norm(), 0.0);
    for z in [(nan, 0.0), (0.0, nan), (nan, 1.0), (1.0, nan)] {
        assert!(Complex::new(z.0, z.1).norm().is_nan(), "{z:?}");
    }
}

/// `1 / (2^k (1 + i)) = 2^-k (1 - i) / 2`, exact in binary.
#[test]
fn test_inverse_is_homogeneous_over_the_whole_range() {
    for k in SCALES.into_iter().filter(|k| k.abs() <= 1000) {
        let z = Complex::new(pow2(k), pow2(k));
        let half = pow2(-k - 1);
        assert_eq!(z.inverse(), Complex::new(half, -half), "at 2^{k}");
    }
}

/// `(1 + 3i) / (1 + i) = 2 + i`, with both operands scaled together, by `/` and by `/=`.
#[test]
fn test_quotient_of_equally_scaled_operands() {
    for k in SCALES {
        let p = pow2(k);
        let a = Complex::new(p, 3.0 * p);
        let b = Complex::new(p, p);
        let expected = Complex::new(2.0, 1.0);
        assert_eq!(a / b, expected, "at 2^{k}");
        let mut c = a;
        c /= b;
        assert_eq!(c, expected, "assigned at 2^{k}");
    }
}

/// The two components of the divisor may differ by hundreds of orders of magnitude.
#[test]
fn test_quotient_by_a_lopsided_divisor() {
    let q = Complex::new(1e200, 1e200) / Complex::new(1e200, 1e-200);
    assert_eq!(q, Complex::new(1.0, 1.0));
    let q = Complex::new(1e-200, 0.0) / Complex::new(0.0, -1e-200);
    assert_eq!(q, Complex::new(0.0, 1.0));
}

/// `z / z = 1` at `f32` and `Float106` scales outside the range of `|z|²`.
#[test]
fn test_quotient_in_other_scalars() {
    for p in [1e-30f32, 1e30] {
        let z = Complex::new(p, -p);
        assert_eq!(z / z, Complex::new(1.0, 0.0));
        assert_eq!(z.norm(), p * std::f32::consts::SQRT_2);
    }
    for p in [1e-220, 1e220] {
        let p = Float106::from_raw(p, 0.0);
        let z = Complex::new(p * Float106::from_raw(3.0, 0.0), p);
        let q = z / z;
        assert!((q.re.hi() - 1.0).abs() + q.re.lo().abs() < 1e-30);
        assert!(q.im.hi().abs() < 1e-30);
    }
}

/// A power whose inverse overflows is itself representable.
#[test]
fn test_powi_reaches_results_whose_reciprocal_overflows() {
    // (2^110 i)^-10 = -2^-1100 underflows to zero, (2^107 i)^-10 = -2^-1070 is subnormal.
    let z = Complex::new(0.0, pow2(107)).powi(-10);
    assert_eq!(z, Complex::new(-pow2(-1070), 0.0));
    let z = Complex::new(0.0, pow2(110)).powi(-10);
    assert_eq!(z, Complex::new(0.0, 0.0));
}

/// `BFloat16` has the exponent range of `f32`, and its safe range for `|z|²` is much narrower.
#[test]
fn test_bfloat16_norm_quotient_and_sqrt_over_its_range() {
    let real = |x: f32| BFloat16::from_f32_exact(x).expect("a power of two times a small integer");
    for k in [-120, -60, -20, 0, 20, 60, 120] {
        let p = 2f32.powi(k);
        let z = Complex::new(real(3.0 * p), real(4.0 * p));
        assert_eq!(z.norm(), real(5.0 * p), "norm at 2^{k}");
        assert_eq!(
            z / z,
            Complex::new(real(1.0), real(0.0)),
            "quotient at 2^{k}"
        );
        // (2 + i)² = 3 + 4i
        let root = z.sqrt();
        let q = 2f32.powi(k / 2);
        assert_eq!(root, Complex::new(real(2.0 * q), real(q)), "sqrt at 2^{k}");
    }
}

/// `|1 + 5i| = √26` correctly rounded, at scales up to the edges of the range `[ε⁴, ε⁻⁴]` in which
/// `|z|²` is formed directly. Dividing by the larger component first rounds this value differently,
/// to `5.099019513592785`, so the test tells the two paths apart.
#[test]
fn test_norm_is_correctly_rounded_across_the_direct_range() {
    for k in [-105, -60, 0, 60, 101] {
        let p = pow2(k);
        let z = Complex::new(p, 5.0 * p);
        assert_eq!(z.norm(), 5.0990195135927845 * p, "at 2^{k}");
    }
}

/// `3·2ᵏ / (1 + i) = 1.5·2ᵏ (1 − i)` at the scale where the quotient is in the last binade and the
/// dividend, divided by the size of the divisor, is not representable.
#[test]
fn test_quotient_in_the_last_binade() {
    let t = pow2(-120);
    let largest = 1.5 * pow2(1023);
    let q = Complex::new(3.0 * pow2(903), 0.0) / Complex::new(t, t);
    assert_eq!(q, Complex::new(largest, -largest));
    // One power of two further the components are infinite, with the same signs.
    let q = Complex::new(3.0 * pow2(904), 0.0) / Complex::new(t, t);
    assert_eq!(q, Complex::new(f64::INFINITY, f64::NEG_INFINITY));
}

/// `1/∞ = 0`, with the signs of the conjugate.
#[test]
fn test_inverse_of_an_infinite_number_is_zero() {
    let inf = f64::INFINITY;
    for (re, im) in [
        (inf, 2.0),
        (-inf, -2.0),
        (2.0, -inf),
        (-0.0, inf),
        (inf, -inf),
    ] {
        let w = Complex::new(re, im).inverse();
        assert_eq!(w, Complex::new(0.0, 0.0), "1/({re} + {im}i)");
        assert_eq!(w.re.is_sign_negative(), re.is_sign_negative());
        assert_eq!(w.im.is_sign_negative(), im.is_sign_positive());
    }
    let w = Complex::new(inf, f64::NAN).inverse();
    assert!(w.re.is_nan() && w.im.is_nan());
}

/// C99, annex G.6.4.2, with the odd symmetry in the sign of the imaginary part.
#[test]
fn test_sqrt_of_infinite_components() {
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    for (z, want) in [
        ((inf, 0.0), (inf, 0.0)),
        ((inf, 3.0), (inf, 0.0)),
        ((-inf, 0.0), (0.0, inf)),
        ((-inf, 3.0), (0.0, inf)),
        ((3.0, inf), (inf, inf)),
        ((inf, inf), (inf, inf)),
        ((-inf, inf), (inf, inf)),
        ((nan, inf), (inf, inf)),
        ((inf, nan), (inf, nan)),
    ] {
        for sign in [1.0, -1.0] {
            let root = Complex::new(z.0, sign * z.1).sqrt();
            assert_eq!(root.re.to_bits(), f64::to_bits(want.0), "√({z:?}), {sign}");
            if want.1.is_nan() {
                assert!(root.im.is_nan());
            } else {
                let im: f64 = sign * want.1;
                assert_eq!(root.im.to_bits(), im.to_bits(), "√({z:?}), {sign}");
            }
        }
    }
}

/// `sin(y) = y` for a subnormal `y`, which offsets an `eˣ` far above the range: even `e^(x/2)`
/// overflows at `x = 1440`.
#[test]
fn test_growth_offset_by_a_subnormal_factor() {
    let y = pow2(-1070);
    let ln_2 = <Float106 as Float>::ln(Float106::from(2.0));
    let log = Float106::from(1440.0) - ln_2 * Float106::from(1070.0);
    let want = <Float106 as Float>::exp(log).hi();
    let near = |got: f64, want: f64| ((got - want) / want).abs() < 16.0 * f64::EPSILON;

    let e = Complex::new(1440.0, y).exp();
    assert_eq!(e.re, f64::INFINITY);
    assert!(near(e.im, want), "{e:?}, want {want:e}");
    // sinh(x + iy) and cosh(x + iy) have the imaginary parts cosh(x) sin(y) and sinh(x) sin(y).
    assert!(near(Complex::new(-1440.0, y).sinh().im, want / 2.0));
    assert!(near(Complex::new(-1440.0, y).cosh().im, -want / 2.0));
}

/// `(-2^1000 + x i) / 2^-200` keeps `x·2^200` beside a real part that overflows.
#[test]
fn test_quotient_keeps_the_component_beside_one_that_overflows() {
    let c = 1.0 + 2f64.powi(-40);
    let q =
        Complex::new(-(2f64.powi(1000)), c * 2f64.powi(-150)) / Complex::new(2f64.powi(-200), 0.0);
    assert_eq!(q, Complex::new(f64::NEG_INFINITY, c * 2f64.powi(50)));
    let q = Complex::new(c * 2f64.powi(-60), 2f64.powi(1020)) / Complex::new(2f64.powi(-10), 0.0);
    assert_eq!(q, Complex::new(c * 2f64.powi(-50), f64::INFINITY));
}
