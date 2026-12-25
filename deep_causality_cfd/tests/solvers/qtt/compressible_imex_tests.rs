/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B Stage 3 gates: the IMEX split-acoustic integrator (`AcousticImex1d`) and its conservation /
//! positivity helpers. The acoustic operator is exercised in isolation (task 3.1), per design D10 and the
//! `studies/qtt_acoustic_precond` result.

use deep_causality_cfd::{
    AcousticImex1d, conservation_round, dequantize, positivity_floor, quantize,
};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::{CausalTensor, CausalTensorTrain, Truncation};

const TAU: f64 = core::f64::consts::TAU;

fn tr() -> Truncation<f64> {
    Truncation::by_tol(1e-10).unwrap()
}

fn enc(v: Vec<f64>) -> CausalTensorTrain<f64> {
    let n = v.len();
    quantize(&CausalTensor::new(v, vec![n]).unwrap(), &tr()).unwrap()
}

fn dense(u: &CausalTensorTrain<f64>) -> Vec<f64> {
    dequantize(u).unwrap().as_slice().to_vec()
}

fn maxabs(u: &CausalTensorTrain<f64>) -> f64 {
    dense(u).iter().map(|v| v.abs()).fold(0.0, f64::max)
}

fn sum(u: &CausalTensorTrain<f64>) -> f64 {
    dense(u).iter().sum()
}

/// Smooth `c²(x) = (1 + 0.3·sin 2πx)²` and its mean.
fn c2_smooth(n: usize) -> (Vec<f64>, f64) {
    let c2: Vec<f64> = (0..n)
        .map(|i| {
            let x = i as f64 / n as f64;
            let c = 1.0 + 0.3 * (TAU * x).sin();
            c * c
        })
        .collect();
    let cbar2 = c2.iter().sum::<f64>() / n as f64;
    (c2, cbar2)
}

/// Build an integrator at a chosen acoustic diffusion number `s = Δt·κ·c̄²/Δx²` (κ = 1).
fn build(l: usize, s: f64) -> (AcousticImex1d<f64>, usize, f64) {
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let (c2, cbar2) = c2_smooth(n);
    let dt = s * dx * dx / cbar2;
    let imex = AcousticImex1d::<f64>::new(l, dx, 1.0, 1.0, dt, &c2, tr()).unwrap();
    (imex, n, dx)
}

#[test]
fn closed_form_acoustic_step_in_isolation() {
    // Task 3.1 / D10: the implicit acoustic step runs via the closed-form core inverse (no iterative
    // solve, so nothing to "converge"), gated in isolation before any coupling. It is also free-stream-
    // exact at the integrator level: a uniform field has zero advection and zero remainder, so the
    // implicit core must return it unchanged to round-off — the property an AMEn-per-step solve lost.
    let (imex, n, _dx) = build(7, 4.0);
    let u0 = enc((0..n).map(|i| (TAU * i as f64 / n as f64).sin()).collect());
    assert!(
        imex.step(&u0).is_ok(),
        "the closed-form acoustic step must run"
    );

    let c = 2.5;
    let uniform = enc(vec![c; n]);
    let stepped = dense(&imex.step(&uniform).unwrap());
    for v in stepped {
        assert!(
            (v - c).abs() < 1e-9,
            "free-stream must be a fixed point of the implicit acoustic step: {v} vs {c}"
        );
    }
}

#[test]
fn imex_stable_beyond_explicit_cfl() {
    // Gate 3.3: at acoustic diffusion number 1.0 (≫ the 0.5 explicit limit), a fully-explicit control
    // diverges while the IMEX step stays bounded. The instability rides the Nyquist mode (alternating ±).
    let (imex, n, _dx) = build(7, 1.0);
    let u0 = enc((0..n)
        .map(|i| {
            let x = i as f64 / n as f64;
            (TAU * x).sin() + 0.2 * if i % 2 == 0 { 1.0 } else { -1.0 }
        })
        .collect());

    let mut explicit = u0.clone();
    let mut imex_state = u0.clone();
    for _ in 0..12 {
        explicit = imex.explicit_step(&explicit).unwrap();
        imex_state = imex.step(&imex_state).unwrap();
    }
    let me = maxabs(&explicit);
    let mi = maxabs(&imex_state);
    assert!(
        me > 10.0,
        "explicit control must diverge beyond the acoustic CFL: max = {me}"
    );
    assert!(
        mi.is_finite() && mi < 3.0,
        "IMEX must stay bounded where explicit diverges: max = {mi}"
    );
}

#[test]
fn conservation_round_preserves_integral() {
    // Task 3.2: rounding drifts the integral; the rank-1 fixup restores it, even under coarse truncation.
    let n = 1usize << 7;
    let u = enc((0..n)
        .map(|i| 1.0 + 0.5 * (TAU * i as f64 / n as f64).sin())
        .collect());
    let s0 = sum(&u);
    let coarse = Truncation::<f64>::by_tol(1e-2).unwrap();
    let rounded = conservation_round(&u, s0, &coarse).unwrap();
    assert!(
        (sum(&rounded) - s0).abs() < 1e-9,
        "conservation_round must restore the carried integral under coarse rounding"
    );
}

#[test]
fn imex_run_conserves_mass() {
    // Task 3.2: no secular drift of ∫u over a long IMEX run with conservation rounding (periodic mass).
    let (imex, n, _dx) = build(7, 1.0);
    let u0 = enc((0..n)
        .map(|i| 1.0 + 0.5 * (TAU * i as f64 / n as f64).sin())
        .collect());
    let s0 = sum(&u0);
    let mut u = u0;
    for _ in 0..200 {
        u = imex.step(&u).unwrap();
        u = conservation_round(&u, s0, &tr()).unwrap();
    }
    assert!(
        (sum(&u) - s0).abs() / s0.abs() < 1e-8,
        "mass must not drift secularly over the run"
    );
}

#[test]
fn positivity_floor_holds_through_a_steep_front() {
    // Task 3.3: a steep positive profile (central advection would undershoot) stays ≥ floor under the
    // positivity limiter.
    let floor = 0.01;
    let (imex, n, _dx) = build(7, 1.0);
    let u0 = enc((0..n)
        .map(|i| {
            let x = i as f64 / n as f64;
            0.5 - 0.49 * ((x - 0.5) / 0.02).tanh()
        })
        .collect());

    let mut u = u0;
    let mut worst = f64::INFINITY;
    for _ in 0..60 {
        u = imex.step(&u).unwrap();
        u = positivity_floor(&u, floor, &tr()).unwrap();
        worst = worst.min(dense(&u).iter().cloned().fold(f64::INFINITY, f64::min));
    }
    assert!(
        worst >= floor - 1e-9,
        "the positivity floor must hold through the steep front: min = {worst}"
    );
}

#[test]
fn new_rejects_wrong_length_c2() {
    // The constructor guards the sound-speed field against a length ≠ 2^l: a short `c2` must surface a
    // `DimensionMismatch`.
    let l = 6usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let c2 = vec![1.0f64; n - 1]; // one cell short of 2^l
    match AcousticImex1d::<f64>::new(l, dx, 1.0, 1.0, 1e-3, &c2, tr()) {
        Ok(_) => panic!("wrong-length c2 must error"),
        Err(e) => assert!(
            matches!(e.0, PhysicsErrorEnum::DimensionMismatch(_)),
            "wrong-length c2 must be a DimensionMismatch: {e:?}"
        ),
    }
}

#[test]
fn grid_getter_returns_two_to_the_l() {
    // The `grid()` accessor reports the grid size 2^l.
    let (imex, n, _dx) = build(5, 1.0);
    assert_eq!(imex.grid(), n, "grid() must report 2^l");
    assert_eq!(imex.grid(), 1usize << 5);
}

#[test]
fn a_constant_sound_speed_step_divides_by_the_core_eigenvalue() {
    // For constant c² the lagged remainder is zero and the mode cos(θk) maps to
    // [cos(θk) + (aΔt/Δx)·sin θ·sin(θk)] / (1 + 4s·sin²(θ/2)), s = Δt·κ·c²/Δx². The explicit control
    // multiplies by the numerator with −4s·sin²(θ/2) added instead.
    let (l, dx, a, kappa, dt, c2) = (4usize, 0.5f64, 0.6, 0.8, 0.3, 1.5);
    let n = 1usize << l;
    let imex = AcousticImex1d::<f64>::new(l, dx, a, kappa, dt, &vec![c2; n], tr()).unwrap();
    let theta = TAU * 3.0 / n as f64;
    let lam = 4.0 * dt * kappa * c2 / (dx * dx) * (theta / 2.0).sin().powi(2);
    let adv = a * dt / dx * theta.sin();
    let u0 = enc((0..n).map(|k| (theta * k as f64).cos()).collect());
    let (im, ex) = (
        dense(&imex.step(&u0).unwrap()),
        dense(&imex.explicit_step(&u0).unwrap()),
    );
    for k in 0..n {
        let (s, c) = (theta * k as f64).sin_cos();
        let wi = (c + adv * s) / (1.0 + lam);
        let we = c + adv * s - lam * c;
        assert!(
            (im[k] - wi).abs() < 1e-9,
            "implicit k={k}: {} vs {wi}",
            im[k]
        );
        assert!(
            (ex[k] - we).abs() < 1e-9,
            "explicit k={k}: {} vs {we}",
            ex[k]
        );
    }
}

#[test]
fn a_variable_sound_speed_step_solves_the_split_system() {
    // A₀uⁿ⁺¹ = uⁿ − Δt·a·∂ₓuⁿ + Δt·κ·(c² − c̄²)·∂²uⁿ, both sides evaluated densely.
    let (l, dx, a, kappa, dt) = (4usize, 0.5f64, 0.6, 0.8, 0.3);
    let n = 1usize << l;
    let (c2, cbar2) = c2_smooth(n);
    let imex = AcousticImex1d::<f64>::new(l, dx, a, kappa, dt, &c2, tr()).unwrap();
    let u: Vec<f64> = (0..n).map(|k| (0.9 * (k * k) as f64).sin()).collect();
    let un = dense(&imex.step(&enc(u.clone())).unwrap());
    let d1 = |v: &[f64], k: usize| (v[(k + 1) % n] - v[(k + n - 1) % n]) / (2.0 * dx);
    let d2 = |v: &[f64], k: usize| (v[(k + 1) % n] + v[(k + n - 1) % n] - 2.0 * v[k]) / (dx * dx);
    for k in 0..n {
        let lhs = un[k] - dt * kappa * cbar2 * d2(&un, k);
        let rhs = u[k] - dt * a * d1(&u, k) + dt * kappa * (c2[k] - cbar2) * d2(&u, k);
        assert!((lhs - rhs).abs() < 1e-8, "k={k}: {lhs} vs {rhs}");
    }
}

#[test]
fn new_rejects_non_physical_parameters() {
    let new = |a, kappa, dt, c: f64| {
        AcousticImex1d::<f64>::new(2, 0.5, a, kappa, dt, &[1.0, 1.0, c, 1.0], tr()).is_ok()
    };
    assert!(new(-1.0, 1.0, 0.1, 2.0));
    assert!(!new(f64::NAN, 1.0, 0.1, 2.0));
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(!new(1.0, bad, 0.1, 2.0), "kappa = {bad}");
        assert!(!new(1.0, 1.0, bad, 2.0), "dt = {bad}");
        assert!(!new(1.0, 1.0, 0.1, bad), "c2 = {bad}");
    }
    // Both signs flipped leave the product Δt·κ·c² positive.
    assert!(!new(1.0, -1.0, -0.1, 2.0));
}

#[test]
fn the_helpers_shift_and_clamp_every_cell() {
    let u = enc(vec![1.0, 2.0, 3.0, 6.0]);
    // Total 12 → 20: every cell gains 2.
    for (g, w) in dense(&conservation_round(&u, 20.0, &tr()).unwrap())
        .iter()
        .zip([3.0, 4.0, 5.0, 8.0])
    {
        assert!((g - w).abs() < 1e-9, "{g} vs {w}");
    }
    for (g, w) in dense(&positivity_floor(&u, 2.5, &tr()).unwrap())
        .iter()
        .zip([2.5, 2.5, 3.0, 6.0])
    {
        assert!((g - w).abs() < 1e-9, "{g} vs {w}");
    }
}

#[test]
fn the_helpers_reject_non_finite_input() {
    // A NaN fails `v > floor`, so an unchecked clamp would replace it with the floor.
    let u = enc(vec![1.0; 4]);
    let nan = u.scale(f64::NAN);
    assert!(positivity_floor(&nan, 0.1, &tr()).is_err());
    for bad in [0.0, -1.0, f64::NAN] {
        assert!(positivity_floor(&u, bad, &tr()).is_err(), "floor = {bad}");
    }
    assert!(conservation_round(&u, f64::NAN, &tr()).is_err());
}

#[test]
fn conservation_round_refuses_an_offset_that_is_not_finite() {
    let u = enc(vec![1.0; 4]);
    assert!(conservation_round(&u.scale(f64::NAN), 4.0, &tr()).is_err());
    // Finite cells whose total overflows, and a finite total too far from the target.
    assert!(conservation_round(&u.scale(1e308), 4.0, &tr()).is_err());
    assert!(conservation_round(&u.scale(-4e307), 1.7e308, &tr()).is_err());
}
