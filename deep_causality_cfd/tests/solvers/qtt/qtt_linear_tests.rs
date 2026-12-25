/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_cfd::{Marcher, QttLinear1d, quantize};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::{CausalTensor, Truncation};

const TAU: f64 = core::f64::consts::TAU;

fn field(data: Vec<f64>) -> CausalTensor<f64> {
    let n = data.len();
    CausalTensor::new(data, vec![n]).unwrap()
}

#[test]
fn diffusion_matches_analytic() {
    // Pure diffusion of a single sine mode: u(x,t) = exp(−ν k² t)·sin(k x), periodic on [0, 1).
    let l = 6usize;
    let n = 1usize << l; // 64
    let lx = 1.0f64;
    let dx = lx / n as f64;
    let (c, nu) = (0.0f64, 0.01f64);
    let dt = 0.2 * dx * dx / (2.0 * nu); // comfortably within the explicit stability limit
    let k = TAU / lx;

    let u0: Vec<f64> = (0..n).map(|j| (k * j as f64 * dx).sin()).collect();
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let solver = QttLinear1d::new(l, dx, dt, c, nu, trunc).unwrap();

    let steps = 40usize;
    let got = solver.run(&field(u0), steps).unwrap();
    let t = dt * steps as f64;
    let decay = (-nu * k * k * t).exp();
    for (j, &g) in got.as_slice().iter().enumerate() {
        let want = decay * (k * j as f64 * dx).sin();
        assert!((g - want).abs() <= 3e-3, "j={j}: {g} vs {want}");
    }
}

#[test]
fn bounded_rank_under_recompression() {
    // A sine stays QTT-rank ~2 under diffusion; recompression must keep the bond bounded over many steps.
    let l = 7usize;
    let n = 1usize << l;
    let dx = 1.0f64 / n as f64;
    let nu = 0.02f64;
    let dt = 0.2 * dx * dx / (2.0 * nu);
    let trunc = Truncation::<f64>::by_tol(1e-10).unwrap();
    let solver = QttLinear1d::new(l, dx, dt, 0.0, nu, trunc).unwrap();

    let u0: Vec<f64> = (0..n).map(|j| (TAU * j as f64 / n as f64).sin()).collect();
    let mut state = quantize(&field(u0), &trunc).unwrap();
    for _ in 0..300 {
        state = solver.advance(&state, &()).unwrap();
        let bond = state
            .cores()
            .iter()
            .map(|core| core.shape()[2])
            .max()
            .unwrap();
        assert!(bond <= 8, "bond grew under recompression: {bond}");
    }
}

#[test]
fn run_rejects_wrong_length_field() {
    // `run` guards `u0` against a length ≠ 2^L; a short buffer must surface a DimensionMismatch.
    let l = 5usize;
    let n = 1usize << l;
    let dx = 1.0f64 / n as f64;
    let trunc = Truncation::<f64>::by_tol(1e-10).unwrap();
    let solver = QttLinear1d::new(l, dx, 0.001, 0.5, 0.01, trunc).unwrap();

    // One cell short of 2^L.
    let bad = field(vec![0.0f64; n - 1]);
    let err = solver.run(&bad, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "wrong-length field must be a DimensionMismatch: {err:?}"
    );
}

#[test]
fn pure_advection_preserves_the_mean() {
    // ν = 0: centered advection conserves the discrete mean (mode 0). Use an exact round so the
    // recompression does not perturb it.
    let l = 6usize;
    let n = 1usize << l;
    let dx = 1.0f64 / n as f64;
    let c = 0.5f64;
    let dt = 0.3 * dx / c;
    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttLinear1d::new(l, dx, dt, c, 0.0, trunc).unwrap();

    let u0: Vec<f64> = (0..n)
        .map(|j| 1.5 + (TAU * j as f64 / n as f64).cos())
        .collect();
    let mean0 = u0.iter().sum::<f64>() / n as f64;
    let got = solver.run(&field(u0), 25).unwrap();
    let mean1 = got.as_slice().iter().sum::<f64>() / n as f64;
    assert!(
        (mean1 - mean0).abs() <= 1e-9,
        "mean drifted: {mean0} -> {mean1}"
    );
}

#[test]
fn a_fourier_mode_follows_the_amplification_factor_of_the_scheme() {
    // Explicit Euler with centered differences multiplies exp(iθk) by
    // G = 1 − i·(cΔt/Δx)·sin θ − (4νΔt/Δx²)·sin²(θ/2), exactly, on every step.
    let (l, dx, dt, c, nu) = (5usize, 0.25f64, 0.05f64, 0.7f64, 0.1f64);
    let n = 1usize << l;
    let theta = TAU * 3.0 / n as f64;
    let re = 1.0 - 4.0 * nu * dt / (dx * dx) * (theta / 2.0).sin().powi(2);
    let im = -c * dt / dx * theta.sin();
    let (amp, phase) = (re.hypot(im), im.atan2(re));

    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttLinear1d::new(l, dx, dt, c, nu, trunc).unwrap();
    let u0 = field((0..n).map(|k| (theta * k as f64).cos()).collect());
    let steps = 7;
    let got = solver.run(&u0, steps).unwrap();
    for (k, &g) in got.as_slice().iter().enumerate() {
        let want = amp.powi(steps as i32) * (theta * k as f64 + steps as f64 * phase).cos();
        assert!((g - want).abs() < 1e-12, "k={k}: {g} vs {want}");
    }
}

#[test]
fn new_rejects_parameters_outside_the_envelope() {
    let t = Truncation::<f64>::by_bond(16).unwrap();
    let ok = |dx, dt, c, nu| QttLinear1d::<f64>::new(3, dx, dt, c, nu, t).is_ok();
    // The diffusive limit is dx²/(2ν) = 0.5 here, and the limit itself is stable.
    assert!(ok(0.5, 0.5, -1.0, 0.25), "dt at the diffusive limit");
    assert!(!ok(0.5, 0.501, 0.0, 0.25), "dt beyond the diffusive limit");
    assert!(
        ok(0.5, 1.0, 1.0, 0.0),
        "no diffusive limit without diffusion"
    );
    for bad in [0.0, -0.5, f64::NAN, f64::INFINITY] {
        assert!(!ok(bad, 0.01, 0.0, 0.1), "dx = {bad}");
        assert!(!ok(0.5, bad, 0.0, 0.1), "dt = {bad}");
    }
    for bad in [-0.1, f64::NAN, f64::INFINITY] {
        assert!(!ok(0.5, 0.01, 0.0, bad), "nu = {bad}");
    }
    assert!(!ok(0.5, 0.01, f64::NAN, 0.1), "c = NaN");
}
