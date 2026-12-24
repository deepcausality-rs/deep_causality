/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_fft::utils_tests::oracle::{
    Precision, complex_signal, dft, error_in_eps, idft, norm, real_error_in_eps, real_signal,
    widen_real,
};
use deep_causality_fft::{FftError, RfftPlan};
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

/// Lengths beyond 70 whose inner transform is Stockham, Bluestein over an even or odd length, or
/// a prime power.
const LONGER: [usize; 10] = [100, 101, 121, 127, 128, 129, 242, 243, 256, 258];

/// A scratch buffer that is longer than required and holds no usable value.
fn scratch<R: Precision>(plan: &RfftPlan<R>) -> Vec<Complex<R>> {
    let nan = R::narrow(f64::NAN);
    vec![Complex::new(nan, nan); plan.scratch_len() + 3]
}

fn forward<R: Precision>(x: &[R]) -> Vec<Complex<R>> {
    let plan = RfftPlan::<R>::new(x.len()).expect("the length is positive");
    let mut out = vec![Complex::new(R::zero(), R::zero()); plan.spectrum_len()];
    plan.execute(x, &mut out, &mut scratch(&plan))
        .expect("the buffers fit the plan");
    out
}

fn inverse<R: Precision>(spectrum: &[Complex<R>], n: usize) -> Vec<R> {
    let plan = RfftPlan::<R>::new(n).expect("the length is positive");
    let mut out = vec![R::zero(); n];
    plan.execute_inverse(spectrum, &mut out, &mut scratch(&plan))
        .expect("the buffers fit the plan");
    out
}

/// The full spectrum of the real signal that `half` describes: bins 0 and n/2 are their own
/// mirror images, so only their real parts enter.
fn hermitian_extension(half: &[Complex<Float106>], n: usize) -> Vec<Complex<Float106>> {
    let zero = Float106::from(0.0);
    (0..n)
        .map(|k| {
            if k == 0 || 2 * k == n {
                Complex::new(half[k].re, zero)
            } else if 2 * k < n {
                half[k]
            } else {
                Complex::new(half[n - k].re, -half[n - k].im)
            }
        })
        .collect()
}

/// Bin errors over `eps·‖x‖₂` forward and `eps·‖X‖₂/n` inverse, against the direct sums. The
/// bound is about twice the largest value over these lengths.
const BOUND: f64 = 32.0;

fn assert_matches_direct_sums(n: usize) {
    // The samples are exact at every precision, so one pair of sums serves all three.
    let x = widen_real(&real_signal::<Float106>(n, 1));
    let spectrum = &dft(&x, &[n])[..n / 2 + 1];
    // Generic bins, with imaginary parts at DC and Nyquist.
    let full = hermitian_extension(&complex_signal::<Float106>(n / 2 + 1, 2), n);
    let signal: Vec<Float106> = idft(&full, &[n]).iter().map(|z| z.re).collect();
    let scale = norm(&full) / Float106::from(n as f64);
    assert_near::<f32>(n, spectrum, &signal, scale);
    assert_near::<f64>(n, spectrum, &signal, scale);
    assert_near::<Float106>(n, spectrum, &signal, scale);
}

fn assert_near<R: Precision>(
    n: usize,
    spectrum: &[Complex<Float106>],
    signal: &[Float106],
    scale: Float106,
) {
    let x = real_signal::<R>(n, 1);
    let error = error_in_eps(&forward(&x), spectrum, norm(&widen_real(&x)));
    assert!(error < BOUND, "forward, n={n}: {error} eps");

    let half = complex_signal::<R>(n / 2 + 1, 2);
    let error = real_error_in_eps(&inverse(&half, n), signal, scale);
    assert!(error < BOUND, "inverse, n={n}: {error} eps");
}

#[test]
fn test_every_length_to_70_matches_the_direct_sums() {
    for n in 1..=70 {
        assert_matches_direct_sums(n);
    }
}

#[test]
// Ignored under Miri: the O(n^2) direct sums at Float106 are interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_longer_lengths_match_the_direct_sums() {
    for n in LONGER {
        assert_matches_direct_sums(n);
    }
}

#[test]
fn test_inverse_ignores_the_imaginary_part_of_dc_and_nyquist() {
    // i·k·X_k, the spectral derivative, puts an imaginary part into the Nyquist bin.
    for n in [2, 4, 6, 64, 66, 9] {
        let mut clean = forward(&real_signal::<f64>(n, 3));
        clean[0].im = 0.0;
        if n % 2 == 0 {
            clean[n / 2].im = 0.0;
        }
        let mut dirty = clean.clone();
        dirty[0].im = 3.0;
        if n % 2 == 0 {
            dirty[n / 2].im = -5.0;
        }
        assert_eq!(inverse(&dirty, n), inverse(&clean, n), "n={n}");
    }
}

#[test]
fn test_lengths_by_parity() {
    // (n, spectrum, scratch): the inner transform has length n/2 for even n and n for odd n, and
    // its input buffer comes on top of its own scratch.
    let table = [
        (1, 1, 1),
        (2, 2, 1),
        (6, 4, 3 + 8),
        (7, 4, 7 + 16),
        (16, 9, 8),
        (128, 65, 64 + 64),
        (129, 65, 129 + 512 + 512),
    ];
    for (n, spectrum, scratch) in table {
        let plan = RfftPlan::<f64>::new(n).expect("the length is positive");
        assert_eq!(plan.len(), n);
        assert!(!plan.is_empty());
        assert_eq!(plan.spectrum_len(), spectrum, "n={n}");
        assert_eq!(plan.scratch_len(), scratch, "n={n}");
    }
}

#[test]
fn test_buffer_lengths_are_checked_in_both_directions() {
    let zero = Complex::new(0.0f64, 0.0);
    // (n, spectrum length, scratch length)
    for (n, bins, work) in [(8, 5, 4), (7, 4, 23)] {
        let plan = RfftPlan::<f64>::new(n).expect("the length is positive");
        let both = |n: usize, bins: usize, work: usize, expected: Result<(), FftError>| {
            let (mut real, mut spec) = (vec![0.0; n], vec![zero; bins]);
            let mut scratch = vec![zero; work];
            assert_eq!(plan.execute(&real, &mut spec, &mut scratch), expected);
            assert_eq!(
                plan.execute_inverse(&spec, &mut real, &mut scratch),
                expected
            );
        };
        let mismatch = |expected, got| Err(FftError::LengthMismatch { expected, got });
        both(n, bins, work, Ok(()));
        both(n - 1, bins, work, mismatch(n, n - 1));
        both(n + 1, bins, work, mismatch(n, n + 1));
        both(n, bins - 1, work, mismatch(bins, bins - 1));
        both(n, bins + 1, work, mismatch(bins, bins + 1));
        let (required, got) = (work, work - 1);
        both(
            n,
            bins,
            got,
            Err(FftError::ScratchTooSmall { required, got }),
        );
    }
}

fn rbuf(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| ((i as f64) * 0.37).sin() + 0.25 * ((i as f64) * 1.7).cos())
        .collect()
}

#[test]
fn test_edge_bins_are_real() {
    // Bin 0 (DC) and bin n/2 (Nyquist, even n) of a real signal are real.
    let n = 64usize;
    let plan = RfftPlan::<f64>::new(n).unwrap();
    let input = rbuf(n);
    let mut output = vec![Complex::new(0.0, 0.0); plan.spectrum_len()];
    let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];
    plan.execute(&input, &mut output, &mut scratch).unwrap();
    assert!(output[0].im.abs() < 1e-12);
    assert!(output[n / 2].im.abs() < 1e-12);
}

#[test]
fn test_round_trip_identity() {
    for n in [2usize, 4, 16, 64, 100, 1, 3, 31, 101] {
        let plan = RfftPlan::<f64>::new(n).unwrap();
        let input = rbuf(n);
        let mut spectrum = vec![Complex::new(0.0, 0.0); plan.spectrum_len()];
        let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];
        plan.execute(&input, &mut spectrum, &mut scratch).unwrap();
        let mut back = vec![0.0f64; n];
        plan.execute_inverse(&spectrum, &mut back, &mut scratch)
            .unwrap();
        for (a, b) in input.iter().zip(back.iter()) {
            assert!((a - b).abs() < 1e-10, "n={n}: {a} vs {b}");
        }
    }
}

#[test]
fn test_zero_length_rejected() {
    assert_eq!(
        RfftPlan::<f64>::new(0).unwrap_err(),
        FftError::InvalidLength(0)
    );
}

#[test]
fn test_plan_is_cloneable_and_debuggable() {
    let plan = RfftPlan::<f64>::new(16).unwrap();
    let cloned = plan.clone();
    assert_eq!(cloned.spectrum_len(), 9);
    assert!(format!("{plan:?}").contains("RfftPlan"));
}
