/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Directly summed discrete Fourier transforms at [`Float106`], and the error measure the tests
//! apply to the plans.
//!
//! The sums share no code with the plans or with [`crate::utils`]: phases are exact integers
//! modulo the transform size, and every root of unity is evaluated in the first octant and moved
//! into place by symmetry.

use crate::traits::fft_scalar::FftScalar;
use crate::types::dct_plan::DctType;
use alloc::vec::Vec;
use deep_causality_algebra::Real;
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

/// A scalar the plans are tested at.
pub trait Precision: FftScalar {
    /// The rounding unit that errors are measured in.
    const EPS: f64;

    /// Converts a sample. Exact for the values of [`samples`].
    fn narrow(x: f64) -> Self;

    /// Converts to the oracle's scalar. Exact.
    fn widen(self) -> Float106;
}

impl Precision for f32 {
    const EPS: f64 = f32::EPSILON as f64;

    fn narrow(x: f64) -> Self {
        x as f32
    }

    fn widen(self) -> Float106 {
        Float106::from(self)
    }
}

impl Precision for f64 {
    const EPS: f64 = f64::EPSILON;

    fn narrow(x: f64) -> Self {
        x
    }

    fn widen(self) -> Float106 {
        Float106::from(self)
    }
}

impl Precision for Float106 {
    /// `2^-104`.
    const EPS: f64 = f64::EPSILON * f64::EPSILON;

    fn narrow(x: f64) -> Self {
        Float106::from(x)
    }

    fn widen(self) -> Float106 {
        self
    }
}

/// `n` pseudo-random multiples of `2^-19` in `[-1, 1)`, exact in every [`Precision`].
pub fn samples(n: usize, seed: u64) -> Vec<f64> {
    (0..n as u64)
        .map(|i| {
            // The SplitMix64 output function.
            let mut z = seed
                .wrapping_mul(0xD1B5_4A32_D192_ED03)
                .wrapping_add((i + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z >> 44) as f64 - 524_288.0) / 524_288.0
        })
        .collect()
}

/// `n` real samples at precision `R`.
pub fn real_signal<R: Precision>(n: usize, seed: u64) -> Vec<R> {
    samples(n, seed).into_iter().map(R::narrow).collect()
}

/// `n` complex samples at precision `R`, with unrelated real and imaginary parts.
pub fn complex_signal<R: Precision>(n: usize, seed: u64) -> Vec<Complex<R>> {
    samples(2 * n, seed)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[re, im]| Complex::new(R::narrow(re), R::narrow(im)))
        .collect()
}

/// Every element at the oracle's scalar.
pub fn widen<R: Precision>(x: &[Complex<R>]) -> Vec<Complex<Float106>> {
    x.iter()
        .map(|z| Complex::new(z.re.widen(), z.im.widen()))
        .collect()
}

/// Every real element as a complex number at the oracle's scalar.
pub fn widen_real<R: Precision>(x: &[R]) -> Vec<Complex<Float106>> {
    x.iter()
        .map(|v| Complex::new(v.widen(), Float106::from(0.0)))
        .collect()
}

/// `e^{-2πi·k/n}`.
pub fn root(k: usize, n: usize) -> Complex<Float106> {
    let k = k % n;
    let quadrant = 4 * k / n;
    // The angle inside the quadrant is (π/2)·r/n; past π/4 use the complement.
    let r = 4 * k % n;
    let mirrored = 2 * r > n;
    let r = if mirrored { n - r } else { r };
    let angle = Float106::FRAC_PI_2 * Float106::from(r as f64) / Float106::from(n as f64);
    let (c, s) = if mirrored {
        (Real::sin(angle), Real::cos(angle))
    } else {
        (Real::cos(angle), Real::sin(angle))
    };
    match quadrant {
        0 => Complex::new(c, -s),
        1 => Complex::new(-s, -c),
        2 => Complex::new(-c, s),
        _ => Complex::new(s, c),
    }
}

/// `X_k = Σ_j x_j·e^{-2πi·Σ_a j_a·k_a/n_a}` over a row-major array of the given shape.
pub fn dft(x: &[Complex<Float106>], shape: &[usize]) -> Vec<Complex<Float106>> {
    sum_against_roots(x, shape, false)
}

/// `x_j = (1/N)·Σ_k X_k·e^{+2πi·Σ_a j_a·k_a/n_a}` over a row-major array of the given shape.
pub fn idft(x: &[Complex<Float106>], shape: &[usize]) -> Vec<Complex<Float106>> {
    let n = Float106::from(x.len() as f64);
    sum_against_roots(x, shape, true)
        .into_iter()
        .map(|z| Complex::new(z.re / n, z.im / n))
        .collect()
}

fn sum_against_roots(
    x: &[Complex<Float106>],
    shape: &[usize],
    positive: bool,
) -> Vec<Complex<Float106>> {
    let total: usize = shape.iter().product();
    assert_eq!(x.len(), total, "data length must match the shape");
    let roots: Vec<Complex<Float106>> = (0..total).map(|k| root(k, total)).collect();
    (0..total)
        .map(|k| {
            let mut acc = Complex::new(Float106::from(0.0), Float106::from(0.0));
            for (j, v) in x.iter().enumerate() {
                // Σ_a j_a·k_a/n_a as an integer numerator over the total size.
                let (mut j, mut k, mut phase) = (j, k, 0);
                for &len in shape.iter().rev() {
                    phase += (j % len) * (k % len) * (total / len);
                    j /= len;
                    k /= len;
                }
                let phase = phase % total;
                let index = if positive {
                    (total - phase) % total
                } else {
                    phase
                };
                acc += *v * roots[index];
            }
            acc
        })
        .collect()
}

/// The cosine sums that [`crate::types::dct_plan`] documents.
pub fn dct(ty: DctType, x: &[Float106]) -> Vec<Float106> {
    let n = x.len();
    // cos(πp/q) is the real part of the 2q-th root of unity with index p.
    let q = match ty {
        DctType::I => n - 1,
        DctType::II | DctType::III => 2 * n,
    };
    let table: Vec<Float106> = (0..2 * q).map(|p| root(p, 2 * q).re).collect();
    let cos = |p: usize| table[p % (2 * q)];
    let half = Float106::from(0.5);
    (0..n)
        .map(|k| {
            let mut acc = Float106::from(0.0);
            for (j, &v) in x.iter().enumerate() {
                acc += match ty {
                    DctType::I if j == 0 || j == n - 1 => half * v * cos(j * k),
                    DctType::I => v * cos(j * k),
                    DctType::II => v * cos((2 * j + 1) * k),
                    DctType::III if j == 0 => half * v,
                    DctType::III => v * cos(j * (2 * k + 1)),
                };
            }
            acc
        })
        .collect()
}

/// The Euclidean norm.
pub fn norm(x: &[Complex<Float106>]) -> Float106 {
    let mut acc = Float106::from(0.0);
    for z in x {
        acc += z.re * z.re + z.im * z.im;
    }
    Real::sqrt(acc)
}

/// The largest component error of `got`, in units of `R::EPS · scale`.
///
/// # Panics
/// On a length mismatch or a value that is not a number.
pub fn error_in_eps<R: Precision>(
    got: &[Complex<R>],
    exact: &[Complex<Float106>],
    scale: Float106,
) -> f64 {
    assert_eq!(got.len(), exact.len(), "lengths must match");
    let mut worst = 0.0f64;
    for (g, e) in got.iter().zip(exact) {
        for d in [g.re.widen() - e.re, g.im.widen() - e.im] {
            let d = (d / scale).hi().abs();
            assert!(
                !d.is_nan(),
                "the transform returned a value that is not a number"
            );
            worst = worst.max(d);
        }
    }
    worst / R::EPS
}

/// [`error_in_eps`] for real results.
pub fn real_error_in_eps<R: Precision>(got: &[R], exact: &[Float106], scale: Float106) -> f64 {
    let zero = Float106::from(0.0);
    let got: Vec<Complex<R>> = got.iter().map(|v| Complex::new(*v, R::zero())).collect();
    let exact: Vec<Complex<Float106>> = exact.iter().map(|v| Complex::new(*v, zero)).collect();
    error_in_eps(&got, &exact, scale)
}
