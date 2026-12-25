/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The strapdown-INS error state (`InsErrorState`) — the load-bearing GNSS-denial drift laws: a constant
//! accelerometer bias grows the position error as `t²`, a constant gyro bias as `t³`, and the carried
//! clock error accumulates linearly. These are the growth rates the closed-loop navigation gate reads.

use deep_causality_cfd::InsErrorState;

/// March the error state for `steps` of `dt` under a constant specific force; return the position-error
/// norm at the end.
fn drift_norm(state: InsErrorState<f64>, dt: f64, steps: usize, f: [f64; 3]) -> f64 {
    let mut s = state;
    for _ in 0..steps {
        s = s.propagate(dt, f);
    }
    s.position_error_norm()
}

#[test]
fn accelerometer_bias_grows_position_error_as_t_squared() {
    // b_a only, zero specific force ⇒ δp = ½·b_a·t². Doubling the horizon quadruples the drift.
    let state = InsErrorState::from_biases([1e-3, 0.0, 0.0], [0.0; 3]);
    let dt = 0.01;
    let d_t = drift_norm(state, dt, 1000, [0.0; 3]); // horizon T
    let d_2t = drift_norm(state, dt, 2000, [0.0; 3]); // horizon 2T
    let ratio = d_2t / d_t;
    assert!(
        (ratio - 4.0).abs() < 0.05,
        "accel-bias drift should scale as t² (ratio ≈ 4): {ratio}"
    );
}

#[test]
fn gyro_bias_grows_position_error_as_t_cubed() {
    // b_g only, with a non-zero specific force f (the gyro tilt mis-projects f) ⇒ δp ∝ t³.
    let state = InsErrorState::from_biases([0.0; 3], [0.0, 0.0, 1e-4]);
    let f = [9.81, 0.0, 0.0]; // specific-force reaction
    let dt = 0.01;
    let d_t = drift_norm(state, dt, 1000, f);
    let d_2t = drift_norm(state, dt, 2000, f);
    let ratio = d_2t / d_t;
    assert!(
        (ratio - 8.0).abs() < 0.2,
        "gyro-bias drift should scale as t³ (ratio ≈ 8): {ratio}"
    );
}

#[test]
fn carried_clock_error_accumulates_linearly() {
    // A clock drift with zero initial bias ⇒ bias grows linearly in time (doubling ⇒ ×2).
    let state = InsErrorState::<f64>::zero().with_clock(0.0, 2.5e-9);
    let dt = 0.01;
    let mut s = state;
    for _ in 0..1000 {
        s = s.propagate(dt, [0.0; 3]);
    }
    let b_t = s.clock_bias();
    for _ in 0..1000 {
        s = s.propagate(dt, [0.0; 3]);
    }
    let b_2t = s.clock_bias();
    assert!((b_t - 2.5e-9 * 10.0).abs() < 1e-18, "bias = drift·t: {b_t}");
    assert!(
        (b_2t / b_t - 2.0).abs() < 1e-9,
        "linear accumulation: {}",
        b_2t / b_t
    );
    // Drift is unchanged by the deterministic step.
    assert!((s.clock_drift() - 2.5e-9).abs() < 1e-24);
}

#[test]
fn zero_error_state_never_drifts() {
    let s = InsErrorState::<f64>::zero();
    let out = drift_norm(s, 0.01, 5000, [9.81, 0.0, 0.0]);
    assert!(
        out < 1e-12,
        "a perfectly-known nominal does not drift: {out}"
    );
}

#[test]
fn getters_round_trip_the_error_state() {
    let s = InsErrorState::from_biases([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]).with_clock(7.0, 8.0);
    assert_eq!(s.accel_bias(), [1.0, 2.0, 3.0]);
    assert_eq!(s.gyro_bias(), [4.0, 5.0, 6.0]);
    assert_eq!(s.clock_bias(), 7.0);
    assert_eq!(s.clock_drift(), 8.0);
    assert_eq!(s.position_error(), [0.0; 3]);
    assert_eq!(s.velocity_error(), [0.0; 3]);
    assert_eq!(s.attitude_error(), [0.0; 3]);
}

#[test]
fn the_drift_has_the_sign_and_size_of_the_error_dynamics() {
    // After n Euler steps: δp = −b_a·dt²·n(n−1)/2 for an accelerometer bias. A gyro bias b along z tilts
    // the frame by −b·t, and δv̇ = δψ × f with f along x points to −y, so
    // δp_y = −f·b·dt³·n(n−1)(n−2)/6. With dt = 0.5 and n = 10: 45·0.25 = 11.25 and 120·0.125 = 15.
    let mut s = InsErrorState::<f64>::from_biases([1e-3, -2e-3, 3e-3], [0.0; 3]);
    let mut g = InsErrorState::<f64>::from_biases([0.0; 3], [0.0, 0.0, 1e-4]);
    for _ in 0..10 {
        s = s.propagate(0.5, [0.0; 3]);
        g = g.propagate(0.5, [8.0, 0.0, 0.0]);
    }
    let expected = [-11.25e-3, 22.5e-3, -33.75e-3];
    for (got, want) in s.position_error().iter().zip(expected) {
        assert!((got - want).abs() < 1e-15, "{got} vs {want}");
    }
    let p = g.position_error();
    assert!((p[1] + 8.0 * 1e-4 * 15.0).abs() < 1e-15, "δp_y = {}", p[1]);
    assert_eq!([p[0], p[2]], [0.0, 0.0]);
    assert!((g.attitude_error()[2] + 5e-4).abs() < 1e-18);
}

#[test]
fn the_array_form_keeps_the_documented_order() {
    let a: [f64; 17] = core::array::from_fn(|i| (i + 1) as f64);
    let s = InsErrorState::from_array(a);
    assert_eq!(s.position_error(), [1.0, 2.0, 3.0]);
    assert_eq!(s.velocity_error(), [4.0, 5.0, 6.0]);
    assert_eq!(s.attitude_error(), [7.0, 8.0, 9.0]);
    assert_eq!(s.accel_bias(), [10.0, 11.0, 12.0]);
    assert_eq!(s.gyro_bias(), [13.0, 14.0, 15.0]);
    assert_eq!((s.clock_bias(), s.clock_drift()), (16.0, 17.0));
    assert_eq!(s.to_array(), a);
}

#[test]
fn the_reset_clears_the_navigation_error_and_keeps_the_learned_states() {
    let a: [f64; 17] = core::array::from_fn(|i| (i + 1) as f64);
    let expected: [f64; 17] = core::array::from_fn(|i| if i < 9 { 0.0 } else { a[i] });
    let reset = InsErrorState::from_array(a).reset_navigation();
    assert_eq!(reset.to_array(), expected);
}

#[test]
fn the_position_error_norm_uses_every_component() {
    let mut a = [0.0f64; 17];
    a[..3].copy_from_slice(&[3.0, -4.0, 12.0]);
    let norm = InsErrorState::from_array(a).position_error_norm();
    assert!((norm - 13.0).abs() < 1e-14);
}
