/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The wake-probe frequency reduction (mean-crossing counting → Strouhal number),
//! pinned on synthetic signals so the math is verified independently of a shedding sim.

use deep_causality_cfd::{dominant_frequency, strouhal_number};

/// A clean sine at a known frequency is recovered to within the mean-crossing
/// quantization (one crossing ≈ half a sample period).
#[test]
fn dominant_frequency_recovers_a_known_sine() {
    let f = 2.0_f64; // Hz
    let dt = 0.001_f64;
    let n = 4000; // 4 s ⇒ 8 full periods
    let signal: Vec<f64> = (0..n)
        .map(|i| (2.0 * std::f64::consts::PI * f * i as f64 * dt).sin())
        .collect();

    let estimate = dominant_frequency(&signal, dt);
    assert!(
        (estimate - f).abs() < 0.05,
        "recovered frequency {estimate} far from {f}"
    );
}

/// `St = f·L / U`: a 2 Hz signal with diameter 0.5 and free-stream 4 gives St = 0.25.
#[test]
fn strouhal_number_composes_f_length_speed() {
    let f = 2.0_f64;
    let dt = 0.001_f64;
    let n = 4000;
    let signal: Vec<f64> = (0..n)
        .map(|i| (2.0 * std::f64::consts::PI * f * i as f64 * dt).sin())
        .collect();

    let st = strouhal_number(&signal, dt, 0.5, 4.0);
    let expected = f * 0.5 / 4.0; // 0.25
    assert!((st - expected).abs() < 0.02, "St {st} far from {expected}");
}

/// A monotone (non-oscillating) signal has no detectable frequency.
#[test]
fn dominant_frequency_of_a_ramp_is_zero() {
    let dt = 0.01_f64;
    let signal: Vec<f64> = (0..200).map(|i| i as f64).collect();
    assert_eq!(dominant_frequency(&signal, dt), 0.0);
    assert_eq!(strouhal_number(&signal, dt, 1.0, 1.0), 0.0);
}

/// Degenerate inputs (too few samples, non-positive dt or speed) return zero, not NaN.
#[test]
fn frequency_guards_degenerate_inputs() {
    assert_eq!(dominant_frequency(&[1.0_f64, 2.0], 0.01), 0.0);
    assert_eq!(dominant_frequency(&[1.0_f64, 2.0, 3.0], 0.0), 0.0);
    let sine: Vec<f64> = (0..400).map(|i| (0.1 * i as f64).sin()).collect();
    assert_eq!(strouhal_number(&sine, 0.01, 1.0, 0.0), 0.0);
}

/// `(+, 0, +, −)` touches the mean once and crosses it once per period: a touch is no crossing.
#[test]
fn a_sample_on_the_mean_is_a_crossing_only_when_the_sign_changes() {
    // Mean zero. Period 4 samples, two crossings per period; 5 periods over 19 intervals.
    let touching: Vec<f64> = [2.0, 0.0, 2.0, -4.0].repeat(5);
    let expected = 9.0 / 2.0 / 19.0; // 5 downward and 4 upward crossings
    assert!((dominant_frequency(&touching, 1.0) - expected).abs() < 1e-15);

    // `(+, 0, −, 0)` passes through the mean: the zero sample does not count twice.
    let through: Vec<f64> = [1.0, 0.0, -1.0, 0.0].repeat(5);
    assert!((dominant_frequency(&through, 1.0) - expected).abs() < 1e-15);
}

/// The estimate is within half a period per record of the true tone, at any offset, amplitude,
/// phase and sampling.
#[test]
fn the_estimate_stays_within_its_stated_resolution() {
    for (f, phase, offset, amplitude) in [
        (0.2_f64, 0.3, 0.0, 1.0),
        (1.7, 1.1, 5.0, 1e-3),
        (3.3, 2.9, -40.0, 1e4),
    ] {
        let dt = 0.01;
        let n = 3001;
        let signal: Vec<f64> = (0..n)
            .map(|i| offset + amplitude * (std::f64::consts::TAU * f * i as f64 * dt + phase).sin())
            .collect();
        let periods = f * (n - 1) as f64 * dt;
        let got = dominant_frequency(&signal, dt);
        assert!(
            (got - f).abs() / f <= 0.5 / periods + 1e-12,
            "{got} against {f}"
        );
    }
}

/// A record with a non-finite sample has no frequency; zero would read as "no shedding".
#[test]
fn a_non_finite_signal_has_no_frequency() {
    let mut signal: Vec<f64> = (0..400).map(|i| (0.1 * i as f64).sin()).collect();
    assert!(strouhal_number(&signal, 0.01, 1.0, 1.0) > 0.0);
    for bad in [f64::NAN, f64::INFINITY] {
        signal[7] = bad;
        assert!(dominant_frequency(&signal, 0.01).is_nan());
        assert!(strouhal_number(&signal, 0.01, 1.0, 1.0).is_nan());
    }
    assert!(dominant_frequency(&[1.0_f64, -1.0, 1.0, -1.0], f64::NAN).is_nan());
}

/// Three samples are the shortest record with two crossings; a non-positive step has no frequency
/// even when the signal oscillates.
#[test]
fn the_shortest_record_and_a_non_positive_step() {
    let v = [1.0_f64, -1.0, 1.0];
    assert_eq!(dominant_frequency(&v, 0.25), 2.0); // one period in 0.5
    assert_eq!(dominant_frequency(&v, 0.0), 0.0);
    assert_eq!(dominant_frequency(&v, -0.25), 0.0);
}

/// The reduction agrees across the scalar types.
#[test]
fn the_reduction_is_precision_generic() {
    fn st<R: deep_causality_cfd::CfdScalar>() -> R {
        let lift = |x: f64| R::from_f64(x).expect("lifts");
        let signal: Vec<R> = (0..1001)
            .map(|i| lift(1.0 + 0.2 * (0.0628 * i as f64 + 0.5).sin()))
            .collect();
        strouhal_number(&signal, lift(0.125), lift(0.5), lift(4.0))
    }
    // 20 crossings in 125 time units: 0.08 Hz, times 0.5 / 4.
    assert!((st::<f64>() - 0.01).abs() < 1e-15);
    assert!((st::<f32>() - 0.01).abs() < 1e-8);
    let hi = st::<deep_causality_num::Float106>();
    assert!((f64::from(hi) - 0.01).abs() < 1e-15);
}

/// A non-finite argument has no Strouhal number, whichever argument it is.
#[test]
fn a_non_finite_argument_has_no_strouhal_number() {
    let sine: Vec<f64> = (0..400).map(|i| (0.1 * i as f64).sin()).collect();
    let mut bad_signal = sine.clone();
    bad_signal[7] = f64::NAN;
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(dominant_frequency(&sine, bad).is_nan(), "dt = {bad}");
        for u_ref in [1.0, 0.0, -1.0] {
            assert!(strouhal_number(&sine, bad, 1.0, u_ref).is_nan());
            assert!(strouhal_number(&sine, 0.01, bad, u_ref).is_nan());
            assert!(strouhal_number(&bad_signal, 0.01, 1.0, u_ref).is_nan());
        }
        assert!(
            strouhal_number(&sine, 0.01, 1.0, bad).is_nan(),
            "u_ref = {bad}"
        );
    }
}

/// The sample sum overflows, so the crossings of the mean cannot be counted.
#[test]
fn a_signal_whose_sum_overflows_has_no_frequency() {
    let signal: Vec<f64> = (0..8)
        .map(|i| if i % 2 == 0 { 1.7e308 } else { 1.0e308 })
        .collect();
    assert!(dominant_frequency(&signal, 0.01).is_nan());
}
