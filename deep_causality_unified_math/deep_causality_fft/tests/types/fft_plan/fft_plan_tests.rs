/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::Real;
use deep_causality_fft::utils_tests::oracle::{
    Precision, complex_signal, dft, error_in_eps, idft, norm, real_signal, root, widen,
};
use deep_causality_fft::{FftError, FftPlan, naive_dft};
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

/// Every length to 70, then prime powers, odd composites, primes and powers of two with their
/// neighbours. Together they reach each small kernel, Stockham schedules with an even and an odd
/// number of stages and with and without the radix-2 stage, and Bluestein over both.
const LONGER: [usize; 14] = [
    81, 96, 100, 101, 121, 125, 127, 128, 129, 243, 255, 256, 257, 343,
];

fn q(x: f64) -> Float106 {
    Float106::from(x)
}

/// One transform with a scratch buffer that is longer than required and holds no usable value.
fn run<R: Precision>(x: &[Complex<R>], inverse: bool) -> Vec<Complex<R>> {
    let plan = FftPlan::<R>::new(x.len()).expect("the length is positive");
    let nan = R::narrow(f64::NAN);
    let mut scratch = vec![Complex::new(nan, nan); plan.scratch_len() + 3];
    let mut data = x.to_vec();
    let done = if inverse {
        plan.execute_inverse(&mut data, &mut scratch)
    } else {
        plan.execute(&mut data, &mut scratch)
    };
    done.expect("the buffers fit the plan");
    data
}

fn buf_f64(n: usize) -> Vec<Complex<f64>> {
    (0..n)
        .map(|i| {
            let x = i as f64;
            Complex::new((x * 0.37).sin() + 0.2, (x * 0.11).cos() - 0.4)
        })
        .collect()
}

fn max_err_f64(a: &[Complex<f64>], b: &[Complex<f64>]) -> f64 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| ((x.re - y.re).abs()).max((x.im - y.im).abs()))
        .fold(0.0, f64::max)
}

/// Forward transform via the plan, compared against the naïve DFT.
fn assert_matches_naive_f64(n: usize, tol: f64) {
    let plan = FftPlan::<f64>::new(n).unwrap();
    assert_eq!(plan.len(), n);
    assert!(!plan.is_empty());
    let mut data = buf_f64(n);
    let reference = naive_dft(&data);
    let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];
    plan.execute(&mut data, &mut scratch).unwrap();
    let err = max_err_f64(&data, &reference);
    assert!(err < tol, "n={n}: max error {err:e} exceeds {tol:e}");
}

#[test]
// Ignored under Miri: the O(n^2) naive-DFT reference at n up to 1024 is
// interpreter-pathological (>6 min). The Stockham kernel's UB is covered under
// Miri by the O(n log n) round-trip test; full correctness runs in normal CI.
#[cfg_attr(miri, ignore)]
fn test_stockham_powers_of_two_match_naive() {
    for n in [64usize, 128, 256, 512, 1024] {
        assert_matches_naive_f64(n, 1e-9);
    }
}

#[test]
// Ignored under Miri: the O(n^2) naive-DFT reference at n up to 1009 is
// interpreter-pathological (>6 min). The Bluestein kernel's UB is covered under
// Miri by the O(n log n) round-trip test; full correctness runs in normal CI.
#[cfg_attr(miri, ignore)]
fn test_bluestein_lengths_match_naive() {
    // Primes and composites that are not powers of two, including ones
    // below the small-kernel cutoff.
    for n in [3usize, 5, 6, 7, 12, 31, 100, 121, 127, 1000, 1009] {
        assert_matches_naive_f64(n, 1e-8);
    }
}

#[test]
fn test_round_trip_identity() {
    for n in [1usize, 2, 8, 32, 64, 256, 12, 127, 1000] {
        let plan = FftPlan::<f64>::new(n).unwrap();
        let original = buf_f64(n);
        let mut data = original.clone();
        let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];
        plan.execute(&mut data, &mut scratch).unwrap();
        plan.execute_inverse(&mut data, &mut scratch).unwrap();
        let err = max_err_f64(&data, &original);
        assert!(err < 1e-10, "n={n}: round-trip error {err:e}");
    }
}

#[test]
fn test_inverse_matches_conjugate_reuse_definition() {
    // ifft(x) must be bit-identical to conj(fft(conj(x)))/n computed by hand.
    let n = 64usize;
    let plan = FftPlan::<f64>::new(n).unwrap();
    let original = buf_f64(n);
    let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];

    let mut via_inverse = original.clone();
    plan.execute_inverse(&mut via_inverse, &mut scratch)
        .unwrap();

    let mut by_hand: Vec<Complex<f64>> =
        original.iter().map(|z| Complex::new(z.re, -z.im)).collect();
    plan.execute(&mut by_hand, &mut scratch).unwrap();
    let inv_n = 1.0 / n as f64;
    for z in by_hand.iter_mut() {
        *z = Complex::new(z.re * inv_n, -z.im * inv_n);
    }

    for (a, b) in via_inverse.iter().zip(by_hand.iter()) {
        assert_eq!(a.re.to_bits(), b.re.to_bits());
        assert_eq!(a.im.to_bits(), b.im.to_bits());
    }
}

#[test]
fn test_zero_length_rejected() {
    assert_eq!(
        FftPlan::<f64>::new(0).unwrap_err(),
        FftError::InvalidLength(0)
    );
}

#[test]
fn test_plan_is_cloneable_and_debuggable() {
    let plan = FftPlan::<f64>::new(16).unwrap();
    let cloned = plan.clone();
    assert_eq!(cloned.len(), 16);
    assert!(format!("{plan:?}").contains("FftPlan"));
}

/// The largest bin error over `eps·‖x‖₂` (forward) or `eps·‖x‖₂/n` (inverse), the size of the
/// rounding error a backward-stable transform leaves. It grows with `log₂ n`; the bound is about
/// twice the largest value over these lengths and the three precisions.
const BOUND: f64 = 32.0;

fn assert_matches_direct_sum(n: usize) {
    // The samples are exact at every precision, so one pair of sums serves all three.
    let x = complex_signal::<Float106>(n, 1);
    let (forward, inverse) = (dft(&x, &[n]), idft(&x, &[n]));
    assert_near::<f32>(n, &forward, &inverse);
    assert_near::<f64>(n, &forward, &inverse);
    assert_near::<Float106>(n, &forward, &inverse);
}

fn assert_near<R: Precision>(
    n: usize,
    forward: &[Complex<Float106>],
    inverse: &[Complex<Float106>],
) {
    let x = complex_signal::<R>(n, 1);
    let size = norm(&widen(&x));
    let forward = error_in_eps(&run(&x, false), forward, size);
    let inverse = error_in_eps(&run(&x, true), inverse, size / q(n as f64));
    assert!(forward < BOUND, "forward, n={n}: {forward} eps");
    assert!(inverse < BOUND, "inverse, n={n}: {inverse} eps");
}

#[test]
fn test_every_length_to_70_matches_the_direct_sum() {
    for n in 1..=70 {
        assert_matches_direct_sum(n);
    }
}

#[test]
// Ignored under Miri: the O(n^2) direct sums at Float106 are interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_longer_lengths_match_the_direct_sum() {
    for n in LONGER {
        assert_matches_direct_sum(n);
    }
}

/// Lengths beyond the direct sums: a prime, prime powers, a round composite and Stockham schedules
/// of four, five and six stages.
const LARGE: [usize; 7] = [512, 1000, 1009, 1024, 2048, 2187, 4096];

#[test]
// Ignored under Miri: large transforms at Float106 are interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_impulses_give_their_phase_ramps_at_large_lengths() {
    // x = Σ a_i·δ_{j_i} has the closed form X_k = Σ a_i·e^{-2πi·j_i·k/n}.
    for n in LARGE {
        let weights = complex_signal::<Float106>(5, 2);
        let positions = [1, n / 7, n / 3 + 1, n / 2 + 5, n - 2];
        let zero = Complex::new(q(0.0), q(0.0));
        let mut x = vec![zero; n];
        for (&j, &a) in positions.iter().zip(&weights) {
            x[j] = a;
        }
        let expected: Vec<Complex<Float106>> = (0..n)
            .map(|k| {
                let mut acc = zero;
                for (&j, &a) in positions.iter().zip(&weights) {
                    acc += a * root(j * k, n);
                }
                acc
            })
            .collect();
        let error = error_in_eps(&run(&x, false), &expected, norm(&x));
        assert!(error < BOUND, "n={n}: {error} eps");
    }
}

#[test]
fn test_single_tone_lands_in_its_own_bin() {
    // e^{+2πi·j·k0/n} is the forward transform's bin k0, not n − k0.
    for (n, k0) in [(8, 3), (64, 5), (128, 100), (45, 7), (101, 1)] {
        let x: Vec<Complex<f64>> = (0..n)
            .map(|j| {
                let w = root(j * k0, n);
                Complex::new(w.re.hi(), -w.im.hi())
            })
            .collect();
        for (k, z) in run(&x, false).iter().enumerate() {
            let expected = if k == k0 { n as f64 } else { 0.0 };
            assert!(
                (z.re - expected).abs() < 1e-12 && z.im.abs() < 1e-12,
                "n={n}, k0={k0}, bin {k}: {z:?}"
            );
        }
    }
}

/// Lengths for the operational laws, one per kernel.
const LAW_LENGTHS: [usize; 5] = [16, 48, 128, 243, 256];

#[test]
fn test_linearity_over_the_complex_numbers() {
    let a = Complex::new(q(0.75), q(-1.5));
    for n in LAW_LENGTHS {
        let (x, y) = (
            complex_signal::<Float106>(n, 3),
            complex_signal::<Float106>(n, 4),
        );
        let combined: Vec<_> = x.iter().zip(&y).map(|(&x, &y)| a * x + y).collect();
        let (fx, fy) = (run(&x, false), run(&y, false));
        let expected: Vec<_> = fx.iter().zip(&fy).map(|(&x, &y)| a * x + y).collect();
        let error = error_in_eps(&run(&combined, false), &expected, norm(&combined));
        assert!(error < BOUND, "n={n}: {error} eps");
    }
}

#[test]
fn test_shift_theorem() {
    // y_j = x_{j+s} gives Y_k = X_k·e^{+2πi·s·k/n}.
    for n in LAW_LENGTHS {
        let s = n / 3 + 1;
        let x = complex_signal::<Float106>(n, 5);
        let mut y = x.clone();
        y.rotate_left(s);
        let expected: Vec<_> = run(&x, false)
            .iter()
            .enumerate()
            .map(|(k, &z)| z * root(n - (s * k) % n, n))
            .collect();
        let error = error_in_eps(&run(&y, false), &expected, norm(&x));
        assert!(error < BOUND, "n={n}: {error} eps");
    }
}

#[test]
// Ignored under Miri: the O(n^2) convolution sum is interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_convolution_theorem() {
    // ifft(X·Y)_j = Σ_i x_i·y_{j−i}, indices modulo n.
    for n in LAW_LENGTHS {
        let (x, y) = (
            complex_signal::<Float106>(n, 6),
            complex_signal::<Float106>(n, 7),
        );
        let product: Vec<_> = run(&x, false)
            .iter()
            .zip(run(&y, false))
            .map(|(&a, b)| a * b)
            .collect();
        let expected: Vec<_> = (0..n)
            .map(|j| {
                let mut acc = Complex::new(q(0.0), q(0.0));
                for (i, &v) in x.iter().enumerate() {
                    acc += v * y[(j + n - i) % n];
                }
                acc
            })
            .collect();
        let error = error_in_eps(&run(&product, true), &expected, norm(&x) * norm(&y));
        assert!(error < BOUND, "n={n}: {error} eps");
    }
}

#[test]
fn test_parseval_carries_the_factor_n() {
    // Σ|X_k|² = n·Σ|x_j|².
    for n in LAW_LENGTHS {
        let x = complex_signal::<Float106>(n, 8);
        let ratio = norm(&run(&x, false)) / (norm(&x) * Real::sqrt(q(n as f64)));
        let error = (ratio - q(1.0)).hi().abs();
        assert!(error < 1e-30, "n={n}: {error:e}");
    }
}

#[test]
fn test_real_input_has_a_conjugate_symmetric_spectrum() {
    for n in LAW_LENGTHS {
        let x: Vec<Complex<f64>> = real_signal(n, 9)
            .into_iter()
            .map(|v| Complex::new(v, 0.0))
            .collect();
        let spectrum = run(&x, false);
        let mirrored: Vec<Complex<Float106>> = (0..n)
            .map(|k| {
                let z = spectrum[(n - k) % n];
                Complex::new(q(z.re), q(-z.im))
            })
            .collect();
        let error = error_in_eps(&spectrum, &mirrored, norm(&widen(&x)));
        assert!(error < BOUND, "n={n}: {error} eps");
    }
}

#[test]
fn test_scale_of_the_input_carries_through() {
    // Powers of two scale without rounding, so the two runs agree to the bit.
    for n in LAW_LENGTHS {
        let x = complex_signal::<f64>(n, 10);
        for scale in [1e300f64.log2().floor().exp2(), 2f64.powi(-900)] {
            let y: Vec<_> = x
                .iter()
                .map(|z| Complex::new(z.re * scale, z.im * scale))
                .collect();
            for (a, b) in run(&x, false).iter().zip(run(&y, false)) {
                assert_eq!((a.re * scale, a.im * scale), (b.re, b.im), "n={n}");
            }
        }
    }
}

#[test]
fn test_scratch_length_by_kernel() {
    // Small kernels are scratch-free, Stockham needs n, and Bluestein needs its convolution length
    // m = 2^⌈log₂(2n−1)⌉ plus the scratch of the length-m transform.
    let table = [
        (1, 0),
        (2, 0),
        (4, 0),
        (8, 0),
        (16, 0),
        (32, 0),
        (64, 64),
        (2048, 2048),
        (3, 8),
        (5, 16),
        (9, 32),
        (16 + 1, 64 + 64),
        (33, 128 + 128),
        (1009, 2048 + 2048),
        (1025, 4096 + 4096),
    ];
    for (n, expected) in table {
        let plan = FftPlan::<f64>::new(n).expect("the length is positive");
        assert_eq!(plan.scratch_len(), expected, "n={n}");
        assert_eq!(plan.len(), n);
        assert!(!plan.is_empty());
    }
}

#[test]
fn test_buffer_lengths_are_checked_in_both_directions() {
    let zero = Complex::new(0.0f64, 0.0);
    for (n, required) in [(8, 0), (64, 64), (33, 256)] {
        let plan = FftPlan::<f64>::new(n).expect("the length is positive");
        for got in [0, n - 1, n + 1] {
            let expected = Err(FftError::LengthMismatch { expected: n, got });
            let mut data = vec![zero; got];
            let mut scratch = vec![zero; required];
            assert_eq!(plan.execute(&mut data, &mut scratch), expected);
            assert_eq!(plan.execute_inverse(&mut data, &mut scratch), expected);
        }
        let x = complex_signal::<f64>(n, 11);
        if required > 0 {
            let got = required - 1;
            let expected = Err(FftError::ScratchTooSmall { required, got });
            let mut data = x.clone();
            let mut scratch = vec![zero; got];
            assert_eq!(plan.execute(&mut data, &mut scratch), expected);
            assert_eq!(plan.execute_inverse(&mut data, &mut scratch), expected);
            assert_eq!(data, x, "a refused transform leaves the data unchanged");
        }
        let mut data = x.clone();
        let mut scratch = vec![zero; required];
        assert_eq!(plan.execute(&mut data, &mut scratch), Ok(()));
        assert_eq!(data, run(&x, false), "the exact scratch length suffices");
    }
}
