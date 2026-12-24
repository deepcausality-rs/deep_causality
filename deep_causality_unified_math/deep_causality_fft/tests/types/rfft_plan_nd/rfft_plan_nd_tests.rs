/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_fft::utils_tests::oracle::{
    Precision, dft, error_in_eps, norm, real_error_in_eps, real_signal, widen_real,
};
use deep_causality_fft::{FftError, RfftPlanNd};
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

/// Extents are distinct within each shape, so a swapped axis order or stride changes the result.
/// The set has unit axes at the front, in the middle and at the end, and small, Stockham and
/// Bluestein transforms on last and non-last axes.
const SHAPES: [&[usize]; 14] = [
    &[7],
    &[1, 1],
    &[2, 3],
    &[5, 4],
    &[1, 7, 2],
    &[3, 1, 4],
    &[3, 8, 1],
    &[2, 3, 5],
    &[6, 5, 4],
    &[4, 9, 7],
    &[5, 4, 3, 2],
    &[2, 1, 3, 5, 4],
    &[64, 3],
    &[3, 66],
];

/// A scratch buffer that is longer than required and holds no usable value.
fn scratch<R: Precision>(plan: &RfftPlanNd<R>) -> Vec<Complex<R>> {
    let nan = R::narrow(f64::NAN);
    vec![Complex::new(nan, nan); plan.scratch_len() + 3]
}

/// Compares the forward transform with the direct sum, and the inverse of the rounded direct sum
/// with the signal, so neither direction is judged by the other. Errors are in `eps·‖x‖₂`; the
/// bound is about twice the largest value over the shapes.
fn assert_matches_direct_sum<R: Precision>(shape: &[usize], narrow: fn(Float106) -> R) {
    const BOUND: f64 = 32.0;
    let n: usize = shape.iter().product();
    let n_last = shape[shape.len() - 1];
    let bins = n_last / 2 + 1;
    let plan = RfftPlanNd::<R>::new(shape).expect("the extents are positive");

    let x = real_signal::<R>(n, 1);
    let wide = widen_real(&x);
    let half: Vec<Complex<Float106>> = dft(&wide, shape)
        .chunks_exact(n_last)
        .flat_map(|line| line[..bins].to_vec())
        .collect();

    let mut spectrum = vec![Complex::new(R::zero(), R::zero()); half.len()];
    plan.execute(&x, &mut spectrum, &mut scratch(&plan))
        .expect("the buffers fit the plan");
    let error = error_in_eps(&spectrum, &half, norm(&wide));
    assert!(error < BOUND, "forward, {shape:?}: {error} eps");

    let mut spectrum: Vec<Complex<R>> = half
        .iter()
        .map(|z| Complex::new(narrow(z.re), narrow(z.im)))
        .collect();
    let mut back = vec![R::zero(); n];
    plan.execute_inverse(&mut spectrum, &mut back, &mut scratch(&plan))
        .expect("the buffers fit the plan");
    let expected: Vec<Float106> = wide.iter().map(|z| z.re).collect();
    let error = real_error_in_eps(&back, &expected, norm(&wide));
    assert!(error < BOUND, "inverse, {shape:?}: {error} eps");
}

#[test]
// Ignored under Miri: the O(N^2) direct sums at Float106 are interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_shapes_match_the_direct_sum() {
    for shape in SHAPES {
        assert_matches_direct_sum::<f32>(shape, f32::from);
        assert_matches_direct_sum::<f64>(shape, f64::from);
        assert_matches_direct_sum::<Float106>(shape, |v| v);
    }
}

#[test]
fn test_inverse_ignores_an_imaginary_mean() {
    // The inverse is the real part of the full inverse transform, to which an imaginary DC bin
    // adds an imaginary constant.
    for shape in [[3usize, 4], [4, 5]] {
        let plan = RfftPlanNd::<f64>::new(&shape).expect("the extents are positive");
        let x = rbuf(shape[0] * shape[1]);
        let mut spectrum = vec![Complex::new(0.0, 0.0); plan.spectrum_len()];
        plan.execute(&x, &mut spectrum, &mut scratch(&plan))
            .expect("the buffers fit the plan");
        spectrum[0].im = 6.0;
        let mut back = vec![0.0; x.len()];
        plan.execute_inverse(&mut spectrum, &mut back, &mut scratch(&plan))
            .expect("the buffers fit the plan");
        for (a, b) in x.iter().zip(&back) {
            assert!((a - b).abs() < 1e-14, "{shape:?}: {a} vs {b}");
        }
    }
}

#[test]
fn test_layout_and_scratch_by_shape() {
    // The real transform of the last axis needs its own scratch. Any other axis needs one block,
    // its length times the half-spectrum extents after it, plus its transform's scratch.
    let table: [(&[usize], &[usize], usize); 5] = [
        (&[16], &[9], 8),
        (&[1, 8], &[1, 5], 4),
        (&[5, 6], &[5, 4], 20 + 16),
        (&[2, 33], &[2, 17], 33 + 128 + 128),
        (&[4, 3, 2], &[4, 3, 2], 24),
    ];
    for (shape, spectrum, scratch) in table {
        let plan = RfftPlanNd::<f64>::new(shape).expect("the extents are positive");
        assert_eq!(plan.shape(), shape);
        assert_eq!(plan.spectrum_shape(), spectrum);
        assert_eq!(plan.len(), shape.iter().product::<usize>());
        assert_eq!(plan.spectrum_len(), spectrum.iter().product::<usize>());
        assert_eq!(plan.scratch_len(), scratch, "{shape:?}");
        assert!(!plan.is_empty());
    }
}

#[test]
fn test_buffer_lengths_are_checked_in_both_directions() {
    let zero = Complex::new(0.0f64, 0.0);
    // Shape [5, 6]: 30 real elements, 20 bins and 36 of scratch.
    let plan = RfftPlanNd::<f64>::new(&[5, 6]).expect("the extents are positive");
    let both = |n: usize, bins: usize, work: usize, expected: Result<(), FftError>| {
        let (mut real, mut spectrum) = (vec![0.0; n], vec![zero; bins]);
        let mut scratch = vec![zero; work];
        assert_eq!(plan.execute(&real, &mut spectrum, &mut scratch), expected);
        assert_eq!(
            plan.execute_inverse(&mut spectrum, &mut real, &mut scratch),
            expected
        );
    };
    both(30, 20, 36, Ok(()));
    for got in [29, 31] {
        let expected = 30;
        both(got, 20, 36, Err(FftError::LengthMismatch { expected, got }));
    }
    for got in [19, 21] {
        let expected = 20;
        both(30, got, 36, Err(FftError::LengthMismatch { expected, got }));
    }
    let (required, got) = (36, 35);
    both(
        30,
        20,
        got,
        Err(FftError::ScratchTooSmall { required, got }),
    );
}

fn rbuf(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| ((i as f64) * 0.37).sin() + 0.25 * ((i as f64) * 1.7).cos())
        .collect()
}

#[test]
// Ignored under Miri: the 32x32x32 = 32768-point real N-D round-trip is ~72 s
// under Miri (large buffer + allocation churn). The real N-D walk's UB is
// covered under Miri by the smaller-shape tests; full correctness runs in normal CI.
#[cfg_attr(miri, ignore)]
fn test_round_trip_3d() {
    for shape in [[16usize, 16, 16], [8, 4, 32], [32, 32, 32]] {
        let n: usize = shape.iter().product();
        let rplan = RfftPlanNd::<f64>::new(&shape).unwrap();
        let input = rbuf(n);
        let mut spec = vec![Complex::new(0.0, 0.0); rplan.spectrum_len()];
        let mut scratch = vec![Complex::new(0.0, 0.0); rplan.scratch_len()];
        rplan.execute(&input, &mut spec, &mut scratch).unwrap();
        let mut back = vec![0.0f64; n];
        rplan
            .execute_inverse(&mut spec, &mut back, &mut scratch)
            .unwrap();
        for (a, b) in input.iter().zip(back.iter()) {
            assert!((a - b).abs() < 1e-11, "shape {shape:?}: {a} vs {b}");
        }
    }
}

#[test]
fn test_invalid_shapes_rejected() {
    assert_eq!(
        RfftPlanNd::<f64>::new(&[]).unwrap_err(),
        FftError::InvalidLength(0)
    );
    assert_eq!(
        RfftPlanNd::<f64>::new(&[4, 0]).unwrap_err(),
        FftError::InvalidLength(0)
    );
}

#[test]
fn test_plan_is_cloneable_and_debuggable() {
    let plan = RfftPlanNd::<f64>::new(&[4, 8]).unwrap();
    let cloned = plan.clone();
    assert_eq!(cloned.spectrum_len(), 20);
    assert!(format!("{plan:?}").contains("RfftPlanNd"));
}
