/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Norm, inverse and quotient of complex numbers whose squared norm leaves the floating-point range.
//!
//! Every law here is invariant under a power of two, so the exact answer at any scale follows from
//! the answer near one.

use deep_causality_algebra::{ComplexField, DivisionAlgebra, Normed};
use deep_causality_num::{BFloat16, Float106};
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
