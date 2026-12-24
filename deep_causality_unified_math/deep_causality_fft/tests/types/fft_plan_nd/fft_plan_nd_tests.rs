/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_fft::utils_tests::oracle::{
    Precision, complex_signal, dft, error_in_eps, idft, norm, root, widen,
};
use deep_causality_fft::{FftError, FftPlanNd};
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

/// One transform with a scratch buffer that is longer than required and holds no usable value.
fn run<R: Precision>(shape: &[usize], x: &[Complex<R>], inverse: bool) -> Vec<Complex<R>> {
    let plan = FftPlanNd::<R>::new(shape).expect("the extents are positive");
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

/// The bound on the largest error over `eps·‖x‖₂` forward and `eps·‖x‖₂/N` inverse, about twice
/// the largest value over the shapes.
const BOUND: f64 = 32.0;

fn assert_matches_direct_sum<R: Precision>(shape: &[usize]) {
    let n: usize = shape.iter().product();
    let x = complex_signal::<R>(n, 1);
    let wide = widen(&x);
    let size = norm(&wide);
    let error = error_in_eps(&run(shape, &x, false), &dft(&wide, shape), size);
    assert!(error < BOUND, "forward, {shape:?}: {error} eps");
    let scale = size / Float106::from(n as f64);
    let error = error_in_eps(&run(shape, &x, true), &idft(&wide, shape), scale);
    assert!(error < BOUND, "inverse, {shape:?}: {error} eps");
}

#[test]
// Ignored under Miri: the O(N^2) direct sums at Float106 are interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_shapes_match_the_direct_sum() {
    for shape in SHAPES {
        assert_matches_direct_sum::<f32>(shape);
        assert_matches_direct_sum::<f64>(shape);
        assert_matches_direct_sum::<Float106>(shape);
    }
}

#[test]
// Ignored under Miri: a 134784-point transform is interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn test_impulses_give_their_phase_ramps_above_the_parallel_threshold() {
    // More than 2^17 elements: with the `parallel` feature the first and the last axis fan out,
    // the middle axis works on smaller blocks and stays serial.
    let shape = [96usize, 52, 27];
    let zero = Complex::new(0.0f64, 0.0);
    let impulses = [
        ([5usize, 7, 11], Complex::new(0.75, -0.5)),
        ([90, 31, 2], Complex::new(-0.25, 1.0)),
    ];
    let index = |p: [usize; 3]| (p[0] * shape[1] + p[1]) * shape[2] + p[2];
    let mut x = vec![zero; shape.iter().product()];
    for (at, weight) in impulses {
        x[index(at)] = weight;
    }
    let tables: Vec<Vec<Complex<f64>>> = shape
        .iter()
        .map(|&n| {
            (0..n)
                .map(|k| root(k, n))
                .map(|w| Complex::new(w.re.hi(), w.im.hi()))
                .collect()
        })
        .collect();
    let phase = |a: usize, j: usize, k: usize| tables[a][j * k % shape[a]];

    let forward = run(&shape, &x, false);
    let mut worst = 0.0f64;
    for k0 in 0..shape[0] {
        for k1 in 0..shape[1] {
            for k2 in 0..shape[2] {
                let mut expected = zero;
                for ([j0, j1, j2], weight) in impulses {
                    expected += weight * phase(0, j0, k0) * phase(1, j1, k1) * phase(2, j2, k2);
                }
                let d = forward[index([k0, k1, k2])] - expected;
                worst = worst.max(d.re.abs()).max(d.im.abs());
            }
        }
    }
    assert!(worst < 2e-14, "forward error {worst:e}");

    let error = max_err(&run(&shape, &forward, true), &x);
    assert!(error < 2e-15, "round-trip error {error:e}");
}

#[test]
fn test_scratch_length_and_accessors_by_shape() {
    // The last axis needs its own transform's scratch. Any other axis needs one block, its length
    // times the extents after it, on top. The largest requirement wins.
    let table: [(&[usize], usize); 8] = [
        (&[16], 0),
        (&[1, 1], 0),
        (&[1, 16], 0),
        (&[4, 6], 24),
        (&[6, 4], 24 + 16),
        (&[2, 33], 128 + 128),
        (&[5, 1, 3], 15 + 16),
        (&[2, 7, 4], 56),
    ];
    for (shape, scratch) in table {
        let plan = FftPlanNd::<f64>::new(shape).expect("the extents are positive");
        assert_eq!(plan.scratch_len(), scratch, "{shape:?}");
        assert_eq!(plan.shape(), shape);
        assert_eq!(plan.len(), shape.iter().product::<usize>());
        assert!(!plan.is_empty());
    }
}

#[test]
fn test_buffer_lengths_are_checked_in_both_directions() {
    let zero = Complex::new(0.0f64, 0.0);
    // Shape [6, 4] holds 24 elements and needs 40 of scratch.
    let plan = FftPlanNd::<f64>::new(&[6, 4]).expect("the extents are positive");
    let both = |n: usize, work: usize, expected: Result<(), FftError>| {
        let (mut data, mut scratch) = (vec![zero; n], vec![zero; work]);
        assert_eq!(plan.execute(&mut data, &mut scratch), expected);
        assert_eq!(plan.execute_inverse(&mut data, &mut scratch), expected);
    };
    both(24, 40, Ok(()));
    for got in [23, 25] {
        both(got, 40, Err(FftError::LengthMismatch { expected: 24, got }));
    }
    let (required, got) = (40, 39);
    both(24, got, Err(FftError::ScratchTooSmall { required, got }));
}

fn buf(n: usize) -> Vec<Complex<f64>> {
    (0..n)
        .map(|i| {
            let x = i as f64;
            Complex::new((x * 0.37).sin() + 0.2, (x * 0.11).cos() - 0.4)
        })
        .collect()
}

fn max_err(a: &[Complex<f64>], b: &[Complex<f64>]) -> f64 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| ((x.re - y.re).abs()).max((x.im - y.im).abs()))
        .fold(0.0, f64::max)
}

#[test]
fn test_round_trip_16_cubed() {
    let shape = [16usize, 16, 16];
    let n = 16 * 16 * 16;
    let plan = FftPlanNd::<f64>::new(&shape).unwrap();
    let original = buf(n);
    let mut data = original.clone();
    let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];
    plan.execute(&mut data, &mut scratch).unwrap();
    plan.execute_inverse(&mut data, &mut scratch).unwrap();
    let err = max_err(&data, &original);
    assert!(err < 1e-11, "round-trip error {err:e}");
}

#[test]
// Ignored under Miri: a 32x32x32 = 32768-point 3-D FFT round-trip is ~117 s
// under Miri (large buffer + allocation churn). The N-D walk's UB is covered
// under Miri by the smaller-shape tests; full correctness runs in normal CI.
#[cfg_attr(miri, ignore)]
fn test_round_trip_32_cubed() {
    let shape = [32usize, 32, 32];
    let n = 32 * 32 * 32;
    let plan = FftPlanNd::<f64>::new(&shape).unwrap();
    let original = buf(n);
    let mut data = original.clone();
    let mut scratch = vec![Complex::new(0.0, 0.0); plan.scratch_len()];
    plan.execute(&mut data, &mut scratch).unwrap();
    plan.execute_inverse(&mut data, &mut scratch).unwrap();
    let err = max_err(&data, &original);
    assert!(err < 1e-11, "round-trip error {err:e}");
}

#[test]
fn test_invalid_shapes_rejected() {
    assert_eq!(
        FftPlanNd::<f64>::new(&[]).unwrap_err(),
        FftError::InvalidLength(0)
    );
    assert_eq!(
        FftPlanNd::<f64>::new(&[4, 0, 2]).unwrap_err(),
        FftError::InvalidLength(0)
    );
}

#[test]
fn test_plan_is_cloneable_and_debuggable() {
    let plan = FftPlanNd::<f64>::new(&[8, 8]).unwrap();
    let cloned = plan.clone();
    assert_eq!(cloned.len(), 64);
    assert!(format!("{plan:?}").contains("FftPlanNd"));
}
