/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_fft::utils_tests::oracle::{
    Precision, dct, norm, real_error_in_eps, real_signal, widen_real,
};
use deep_causality_fft::{DctPlan, DctType, FftError};
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

const TYPES: [DctType; 3] = [DctType::I, DctType::II, DctType::III];

/// Lengths beyond 70: for types II and III the length itself and for type I `2(n−1)` picks the
/// inner transform, so each power of two comes with its successor.
const LONGER: [usize; 9] = [100, 101, 121, 127, 128, 129, 243, 256, 257];

/// One transform with scratch buffers that are longer than required and hold no usable value.
fn run<R: Precision>(ty: DctType, x: &[R], inverse: bool) -> Vec<R> {
    let plan = DctPlan::<R>::new(x.len(), ty).expect("the length suits the type");
    let nan = R::narrow(f64::NAN);
    let mut out = vec![R::zero(); x.len()];
    let mut rs = vec![nan; plan.scratch_real_len() + 3];
    let mut cs = vec![Complex::new(nan, nan); plan.scratch_complex_len() + 3];
    let done = if inverse {
        plan.execute_inverse(x, &mut out, &mut rs, &mut cs)
    } else {
        plan.execute(x, &mut out, &mut rs, &mut cs)
    };
    done.expect("the buffers fit the plan");
    out
}

/// The largest error over `eps·‖x‖₂` forward and `eps·‖x‖₂·2/n` inverse. The inverses are
/// `2/(n−1)·I`, `2/n·III` and `2/n·II` applied to the direct sums. The bound is about twice the
/// largest value over these lengths.
const BOUND: f64 = 32.0;

fn assert_near<R: Precision>(ty: DctType, n: usize, forward: &[Float106], inverse: &[Float106]) {
    let x = real_signal::<R>(n, 1);
    let size = norm(&widen_real(&x));
    let error = real_error_in_eps(&run(ty, &x, false), forward, size);
    assert!(error < BOUND, "forward {ty:?}, n={n}: {error} eps");

    let scale = Float106::from(2.0) / Float106::from(n as f64);
    let error = real_error_in_eps(&run(ty, &x, true), inverse, size * scale);
    assert!(error < BOUND, "inverse {ty:?}, n={n}: {error} eps");
}

fn assert_all_match(n: usize) {
    for ty in TYPES {
        if ty == DctType::I && n < 2 {
            continue;
        }
        let (partner, period) = match ty {
            DctType::I => (DctType::I, n - 1),
            DctType::II => (DctType::III, n),
            DctType::III => (DctType::II, n),
        };
        // The samples are exact at every precision, so one pair of sums serves all three.
        let x = real_signal::<Float106>(n, 1);
        let scale = Float106::from(2.0) / Float106::from(period as f64);
        let forward = dct(ty, &x);
        let inverse: Vec<Float106> = dct(partner, &x).iter().map(|&v| v * scale).collect();
        assert_near::<f32>(ty, n, &forward, &inverse);
        assert_near::<f64>(ty, n, &forward, &inverse);
        assert_near::<Float106>(ty, n, &forward, &inverse);
    }
}

#[test]
fn every_length_to_70_matches_the_direct_sum() {
    for n in 1..=70 {
        assert_all_match(n);
    }
}

#[test]
// Ignored under Miri: the O(n^2) direct sums at Float106 are interpreter-pathological.
#[cfg_attr(miri, ignore)]
fn longer_lengths_match_the_direct_sum() {
    for n in LONGER {
        assert_all_match(n);
    }
}

#[test]
fn accessors_and_scratch_lengths_by_type() {
    // Type I transforms the even extension of length 2(n−1), types II and III length n. The
    // complex scratch is that real transform's spectrum followed by its own scratch.
    let table = [
        (DctType::I, 2, 2, 2 + 1),
        (DctType::I, 9, 16, 9 + 8),
        (DctType::I, 65, 128, 65 + 64 + 64),
        (DctType::II, 1, 1, 1 + 1),
        (DctType::II, 7, 7, 4 + 7 + 16),
        (DctType::III, 16, 16, 9 + 8),
    ];
    for (ty, n, real, complex) in table {
        let plan = DctPlan::<f64>::new(n, ty).expect("the length suits the type");
        assert_eq!(plan.len(), n);
        assert!(!plan.is_empty());
        assert_eq!(plan.dct_type(), ty);
        assert_eq!(plan.scratch_real_len(), real, "{ty:?} n={n}");
        assert_eq!(plan.scratch_complex_len(), complex, "{ty:?} n={n}");
    }
}

#[test]
fn buffer_lengths_are_checked_in_both_directions() {
    let zero = Complex::new(0.0f64, 0.0);
    // (type, real scratch, complex scratch) for n = 9.
    for (ty, rs, cs) in [(DctType::I, 16, 17), (DctType::II, 9, 5 + 9 + 32)] {
        let plan = DctPlan::<f64>::new(9, ty).expect("the length suits the type");
        let both = |input: usize, output: usize, rs: usize, cs: usize, expected| {
            let (x, mut out) = (vec![0.0; input], vec![0.0; output]);
            let (mut rs, mut cs) = (vec![0.0; rs], vec![zero; cs]);
            assert_eq!(plan.execute(&x, &mut out, &mut rs, &mut cs), expected);
            assert_eq!(
                plan.execute_inverse(&x, &mut out, &mut rs, &mut cs),
                expected
            );
        };
        both(9, 9, rs, cs, Ok(()));
        for got in [8, 10] {
            let expected = Err(FftError::LengthMismatch { expected: 9, got });
            both(got, 9, rs, cs, expected.clone());
            both(9, got, rs, cs, expected);
        }
        let too_small = |required| {
            Err(FftError::ScratchTooSmall {
                required,
                got: required - 1,
            })
        };
        both(9, 9, rs - 1, cs, too_small(rs));
        both(9, 9, rs, cs - 1, too_small(cs));
    }
}

fn rbuf(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| ((i as f64) * 0.37).sin() + 0.25 * ((i as f64) * 1.7).cos())
        .collect()
}

fn run_plan(plan: &DctPlan<f64>, input: &[f64], inverse: bool) -> Vec<f64> {
    let n = input.len();
    let mut out = vec![0.0; n];
    let mut rs = vec![0.0; plan.scratch_real_len()];
    let mut cs = vec![Complex::new(0.0, 0.0); plan.scratch_complex_len()];
    if inverse {
        plan.execute_inverse(input, &mut out, &mut rs, &mut cs)
            .unwrap();
    } else {
        plan.execute(input, &mut out, &mut rs, &mut cs).unwrap();
    }
    out
}

fn assert_close(a: &[f64], b: &[f64], tol: f64, what: &str) {
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        assert!((x - y).abs() < tol, "{what}[{i}]: {x} vs {y}");
    }
}

#[test]
fn all_types_round_trip() {
    for ty in [DctType::I, DctType::II, DctType::III] {
        for n in [2usize, 4, 8, 9, 16, 17, 64] {
            let plan = DctPlan::<f64>::new(n, ty).unwrap();
            let x = rbuf(n);
            let fwd = run_plan(&plan, &x, false);
            let back = run_plan(&plan, &fwd, true);
            assert_close(&back, &x, 1e-11, &format!("{ty:?} round trip n={n}"));
        }
    }
}

#[test]
fn ii_iii_pairing_identity() {
    // DCT-III(DCT-II(x)) = (n/2)·x under the unnormalized conventions.
    let n = 16usize;
    let plan2 = DctPlan::<f64>::new(n, DctType::II).unwrap();
    let plan3 = DctPlan::<f64>::new(n, DctType::III).unwrap();
    let x = rbuf(n);
    let mid = run_plan(&plan2, &x, false);
    let out = run_plan(&plan3, &mid, false);
    let scaled: Vec<f64> = x.iter().map(|v| v * (n as f64) / 2.0).collect();
    assert_close(&out, &scaled, 1e-10, "II∘III pairing");
}

#[test]
fn invalid_lengths_rejected() {
    assert_eq!(
        DctPlan::<f64>::new(0, DctType::II).unwrap_err(),
        FftError::InvalidLength(0)
    );
    assert_eq!(
        DctPlan::<f64>::new(1, DctType::I).unwrap_err(),
        FftError::InvalidLength(1)
    );
}

#[test]
fn plan_is_cloneable_and_debuggable() {
    let plan = DctPlan::<f64>::new(16, DctType::I).unwrap();
    let cloned = plan.clone();
    assert_eq!(cloned.len(), 16);
    assert!(format!("{plan:?}").contains("DctPlan"));
}
