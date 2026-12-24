/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::Real;
use deep_causality_fft::utils_tests::oracle::{
    Precision, complex_signal, dft, error_in_eps, idft, norm, root, widen,
};
use deep_causality_fft::{naive_dft, naive_idft};
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

fn buf(n: usize) -> Vec<Complex<f64>> {
    (0..n)
        .map(|i| {
            let x = i as f64;
            Complex::new((x * 0.7).sin(), (x * 0.3).cos())
        })
        .collect()
}

#[test]
fn test_dft_impulse_is_constant() {
    // FFT of the unit impulse is all-ones.
    let mut input: Vec<Complex<f64>> = vec![Complex::new(0.0, 0.0); 8];
    input[0] = Complex::new(1.0, 0.0);
    let out = naive_dft(&input);
    for z in out {
        assert!((z.re - 1.0).abs() < 1e-12);
        assert!(z.im.abs() < 1e-12);
    }
}

#[test]
fn test_dft_constant_is_impulse() {
    // FFT of all-ones is n at bin zero, zero elsewhere (unnormalized).
    let input: Vec<Complex<f64>> = vec![Complex::new(1.0, 0.0); 8];
    let out = naive_dft(&input);
    assert!((out[0].re - 8.0).abs() < 1e-12);
    assert!(out[0].im.abs() < 1e-12);
    for z in &out[1..] {
        assert!(z.re.abs() < 1e-12 && z.im.abs() < 1e-12);
    }
}

#[test]
fn test_dft_single_tone() {
    // x_j = e^{2πi·j·k0/n} concentrates on bin k0 with weight n.
    let n = 16usize;
    let k0 = 3usize;
    let input: Vec<Complex<f64>> = (0..n)
        .map(|j| {
            let theta = 2.0 * std::f64::consts::PI * (j * k0) as f64 / n as f64;
            Complex::new(theta.cos(), theta.sin())
        })
        .collect();
    let out = naive_dft(&input);
    for (k, z) in out.iter().enumerate() {
        let expected = if k == k0 { n as f64 } else { 0.0 };
        assert!(
            (z.re - expected).abs() < 1e-10 && z.im.abs() < 1e-10,
            "bin {k}: {z:?}"
        );
    }
}

#[test]
fn test_idft_round_trip() {
    let input = buf(12);
    let spec = naive_dft(&input);
    let back = naive_idft(&spec);
    for (a, b) in input.iter().zip(back.iter()) {
        assert!((a.re - b.re).abs() < 1e-12);
        assert!((a.im - b.im).abs() < 1e-12);
    }
}

#[test]
fn test_dft_empty() {
    let input: Vec<Complex<f64>> = Vec::new();
    assert!(naive_dft(&input).is_empty());
    assert!(naive_idft(&input).is_empty());
}

/// The largest error over `eps·‖x‖₂` forward and `eps·‖x‖₂/n` inverse. It grows with the length,
/// because the reference is a plain sum with angles up to `2π`; the bound is about twice the
/// largest value to length 40.
fn assert_matches_oracle<R: Precision>(n: usize) {
    const BOUND: f64 = 12.0;
    let x = complex_signal::<R>(n, 1);
    let wide = widen(&x);
    let size = norm(&wide);
    let error = error_in_eps(&naive_dft(&x), &dft(&wide, &[n]), size);
    assert!(error < BOUND, "forward, n={n}: {error} eps");
    let scale = size / Float106::from(n as f64);
    let error = error_in_eps(&naive_idft(&x), &idft(&wide, &[n]), scale);
    assert!(error < BOUND, "inverse, n={n}: {error} eps");
}

#[test]
fn test_naive_sums_match_the_oracle() {
    for n in 1..=40 {
        assert_matches_oracle::<f32>(n);
        assert_matches_oracle::<f64>(n);
        assert_matches_oracle::<Float106>(n);
    }
}

/// The transform of the impulse at one is the table of roots `e^{-2πi·k/n}`. The angle is at most
/// `π/4` and carries at most `1.5` eps relative error, so a component is off by less than `1.5` eps
/// absolutely, the rounding of `sin` and `cos` included.
fn assert_roots_are_accurate<R: Precision>() {
    for n in 2..=130 {
        let mut impulse = vec![Complex::new(R::zero(), R::zero()); n];
        impulse[1] = Complex::new(R::one(), R::zero());
        for (k, got) in widen(&naive_dft(&impulse)).into_iter().enumerate() {
            let want = root(k, n);
            for (g, w) in [(got.re, want.re), (got.im, want.im)] {
                let error: Float106 = Real::abs(g - w) / Float106::from(R::EPS);
                assert!(error < Float106::from(1.5), "n = {n}, k = {k}: {error} eps");
            }
        }
    }
}

#[test]
fn test_every_root_of_unity_is_accurate_to_the_scalar() {
    assert_roots_are_accurate::<f32>();
    assert_roots_are_accurate::<f64>();
}

#[test]
fn test_the_quarter_turns_are_exact() {
    for n in [4, 8, 12, 100, 128] {
        let mut impulse = vec![Complex::new(0.0, 0.0); n];
        impulse[1] = Complex::new(1.0, 0.0);
        let roots = naive_dft(&impulse);
        for (q, want) in [(1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(roots[q * n / 4], Complex::new(want.0, want.1), "n = {n}");
        }
    }
}

/// Reflecting an index about an eighth of a turn swaps sine and cosine exactly. The eighth itself is
/// left out: there the two are one number that `sin` and `cos` may round differently.
#[test]
fn test_roots_mirror_exactly_about_an_eighth_turn() {
    for n in (4..=256).step_by(4) {
        let mut impulse = vec![Complex::new(0.0, 0.0); n];
        impulse[1] = Complex::new(1.0, 0.0);
        let roots = naive_dft(&impulse);
        for k in (0..=n / 4).filter(|k| 8 * k != n) {
            assert_eq!(roots[k].re, -roots[n / 4 - k].im, "n = {n}, k = {k}");
        }
    }
}
