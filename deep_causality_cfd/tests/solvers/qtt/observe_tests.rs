/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_cfd::{
    QttProjector2d, body_mask_2d, dequantize_2d, divergence_residual, drag_lift, kinetic_energy,
    max_bond, max_speed, penalization_heat_integral, quantize_2d,
};
use deep_causality_tensor::{CausalTensor, Truncation};

const TAU: f64 = core::f64::consts::TAU;
const N: usize = 16;
const L: usize = 4;

fn field(dx: f64, f: impl Fn(f64, f64) -> f64) -> CausalTensor<f64> {
    let mut data = vec![0.0; N * N];
    for i in 0..N {
        for j in 0..N {
            data[i * N + j] = f(i as f64 * dx, j as f64 * dx);
        }
    }
    CausalTensor::new(data, vec![N, N]).unwrap()
}

fn tg_u(x: f64, y: f64) -> f64 {
    -(x.cos() * y.sin())
}
fn tg_v(x: f64, y: f64) -> f64 {
    x.sin() * y.cos()
}

#[test]
fn kinetic_energy_matches_dense() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let uf = field(dx, tg_u);
    let vf = field(dx, tg_v);
    let u = quantize_2d(&uf, &trunc).unwrap();
    let v = quantize_2d(&vf, &trunc).unwrap();

    // Dense reference: ½ Σ (u² + v²) over the grid coefficients (Frobenius/L2 energy).
    let dense: f64 = uf
        .as_slice()
        .iter()
        .zip(vf.as_slice())
        .map(|(a, b)| a * a + b * b)
        .sum::<f64>()
        * 0.5;

    let ke = kinetic_energy(&u, &v).unwrap();
    assert!((ke - dense).abs() <= 1e-9, "ke {ke} vs dense {dense}");
}

#[test]
fn divergence_residual_is_tt_native() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let u = quantize_2d(&field(dx, tg_u), &trunc).unwrap();
    let v = quantize_2d(&field(dx, tg_v), &trunc).unwrap();
    let projector = QttProjector2d::new(L, L, dx, dx, trunc).unwrap();

    // The Taylor–Green vortex is divergence-free, so the residual norm is ~ 0.
    let res = divergence_residual(&projector, &u, &v).unwrap();
    assert!(res <= 1e-9, "divergence residual {res} too large");

    // sin(x) along x alone: the centered difference gives cos(x)·sin(Δx)/Δx, whose squares sum to
    // ½N²·(sin(Δx)/Δx)² over the grid.
    let (s, zero) = (field(dx, |x, _| x.sin()), field(dx, |_, _| 0.0));
    let (s, zero) = (
        quantize_2d(&s, &trunc).unwrap(),
        quantize_2d(&zero, &trunc).unwrap(),
    );
    let res = divergence_residual(&projector, &s, &zero).unwrap();
    let want = N as f64 / 2.0f64.sqrt() * dx.sin() / dx;
    assert!((res - want).abs() < 1e-9, "{res} vs {want}");
}

#[test]
fn max_bond_matches_cores() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let u = quantize_2d(&field(dx, tg_u), &trunc).unwrap();
    let v = quantize_2d(&field(dx, tg_v), &trunc).unwrap();

    // sin and cos have quantized rank two, and a product f(x)·g(y) keeps the larger of its factors'.
    assert_eq!(max_bond(&u, &v), 2);
}

#[test]
fn max_speed_matches_dense() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let uf = field(dx, tg_u);
    let vf = field(dx, tg_v);
    let u = quantize_2d(&uf, &trunc).unwrap();
    let v = quantize_2d(&vf, &trunc).unwrap();

    let dense = uf
        .as_slice()
        .iter()
        .zip(vf.as_slice())
        .map(|(a, b)| (a * a + b * b).sqrt())
        .fold(0.0f64, f64::max);

    let ms = max_speed(&u, &v, L, L).unwrap();
    assert!(
        (ms - dense).abs() <= 1e-9,
        "max_speed {ms} vs dense {dense}"
    );
}

#[test]
fn drag_lift_matches_the_dense_penalization_integral() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let (cx, cy, r) = (TAU * 0.5, TAU * 0.5, TAU * 0.18);
    let eta = 0.02;
    let mask = body_mask_2d::<f64>(L, L, dx, dx, cx, cy, r, 2.0 * dx, &trunc).unwrap();

    // A decelerated free-stream: u = 1 outside, braked inside (any field — we cross-check the integral).
    let uf = field(dx, |x, y| 1.0 - (x.cos() * y.sin()) * 0.3);
    let vf = field(dx, |x, y| (x.sin() * y.cos()) * 0.2);
    let u = quantize_2d(&uf, &trunc).unwrap();
    let v = quantize_2d(&vf, &trunc).unwrap();

    let (u_ref, d_ref) = (1.0, 2.0 * r);
    let (cd, cl) = drag_lift(&mask, &u, &v, 0.0, 0.0, eta, dx, dx, u_ref, d_ref).unwrap();

    // Dense reference: F = (1/η) Σ mask·(vel − u_body) dV, nondimensionalized.
    let md = dequantize_2d(&mask, L, L).unwrap();
    let (ms, us, vs) = (md.as_slice(), uf.as_slice(), vf.as_slice());
    let dv = dx * dx;
    let fx: f64 = ms.iter().zip(us).map(|(m, a)| m * a).sum::<f64>() * dv / eta;
    let fy: f64 = ms.iter().zip(vs).map(|(m, a)| m * a).sum::<f64>() * dv / eta;
    let denom = 0.5 * u_ref * u_ref * d_ref;
    assert!(
        (cd - fx / denom).abs() <= 1e-9,
        "C_d {cd} vs dense {}",
        fx / denom
    );
    assert!(
        (cl - fy / denom).abs() <= 1e-9,
        "C_l {cl} vs dense {}",
        fy / denom
    );
}

#[test]
fn penalization_heat_integral_responds_to_a_hot_wall() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let (cx, cy, r) = (TAU * 0.5, TAU * 0.5, TAU * 0.18);
    let eta = 0.02;
    let mask = body_mask_2d::<f64>(L, L, dx, dx, cx, cy, r, 2.0 * dx, &trunc).unwrap();

    // Cold flow (T = 0), hot wall (T_w = 1): heat flows into the fluid → Q > 0.
    let temp = quantize_2d(&field(dx, |_, _| 0.0), &trunc).unwrap();
    let q_hot = penalization_heat_integral(&mask, &temp, 1.0, eta, dx, dx).unwrap();
    assert!(q_hot > 0.0, "hot wall should source heat, got {q_hot}");

    // Matched temperature (T_w = 0) → no flux.
    let q_none = penalization_heat_integral(&mask, &temp, 0.0, eta, dx, dx).unwrap();
    assert!(
        q_none.abs() <= 1e-12,
        "no temperature gap should give ~0 flux, got {q_none}"
    );

    // Dense reference for the hot wall.
    let md = dequantize_2d(&mask, L, L).unwrap();
    let dense: f64 = md.as_slice().iter().map(|m| m * (1.0 - 0.0)).sum::<f64>() * dx * dx / eta;
    assert!((q_hot - dense).abs() <= 1e-9, "Q {q_hot} vs dense {dense}");
}

#[test]
fn strip_pressure_force_matches_the_dense_integral_on_a_uniform_field() {
    // A uniform conserved state has a uniform pressure p0, so the strip contraction must equal
    // p0 · Σχ · dV — computable densely to round-off.
    let gamma = 1.4;
    let dx = 1.0 / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-10).unwrap();
    let (rho0, u0, p0) = (1.0, 2.0, 0.75);
    let e0 = p0 / (gamma - 1.0) + 0.5 * rho0 * u0 * u0;
    let enc = |v: f64| quantize_2d(&field(dx, |_, _| v), &trunc).unwrap();
    let state = [enc(rho0), enc(rho0 * u0), enc(0.0), enc(e0)];

    // A forebody-strip mask: a thin vertical band (uniform field → the sharp indicator is exact).
    let strip = deep_causality_cfd::mask_from_fn::<f64, _>(
        L,
        L,
        dx,
        dx,
        |x, _| if (x - 0.6).abs() < 0.06 { 1.0 } else { 0.0 },
        &trunc,
    )
    .unwrap();

    let force =
        deep_causality_cfd::strip_pressure_force(&strip, &state, gamma, L, L, dx, dx, &trunc)
            .unwrap();
    let sd = dequantize_2d(&strip, L, L).unwrap();
    let dense: f64 = sd.as_slice().iter().sum::<f64>() * p0 * dx * dx;
    assert!(
        (force - dense).abs() < 1e-9,
        "contracted {force} vs dense {dense}"
    );
}

#[test]
fn strip_pressure_force_rejects_a_nonpositive_density() {
    let gamma = 1.4;
    let dx = 1.0 / N as f64;
    let trunc = Truncation::<f64>::by_tol(1e-10).unwrap();
    // One cell of exactly zero density breaks the positive cone.
    let rho = quantize_2d(
        &field(dx, |x, y| if x == 0.0 && y == 0.0 { 0.0 } else { 1.0 }),
        &trunc,
    )
    .unwrap();
    let zero = quantize_2d(&field(dx, |_, _| 0.0), &trunc).unwrap();
    let e = quantize_2d(&field(dx, |_, _| 2.5), &trunc).unwrap();
    let strip = quantize_2d(&field(dx, |_, _| 1.0), &trunc).unwrap();
    let state = [rho, zero.clone(), zero, e];
    assert!(
        deep_causality_cfd::strip_pressure_force(&strip, &state, gamma, L, L, dx, dx, &trunc)
            .is_err()
    );
}

#[test]
fn preserved_drag_fraction_is_a_guarded_ratio() {
    // The powered/unpowered ratio, with the baseline guarded: an unpowered run's own fraction is
    // one, and a vanishing or non-finite baseline is a singularity, not a quiet infinity.
    let f: f64 = deep_causality_cfd::preserved_drag_fraction(0.3_f64, 1.2).unwrap();
    assert!((f - 0.25).abs() < 1e-15);
    let unity: f64 = deep_causality_cfd::preserved_drag_fraction(1.2_f64, 1.2).unwrap();
    assert!((unity - 1.0).abs() < 1e-15);
    assert!(deep_causality_cfd::preserved_drag_fraction(0.3, 0.0).is_err());
    assert!(deep_causality_cfd::preserved_drag_fraction(0.3, f64::NAN).is_err());
}

/// A uniform field on the 4 × 8 grid.
fn uni(v: f64) -> deep_causality_tensor::CausalTensorTrain<f64> {
    let t = Truncation::<f64>::by_bond(64).unwrap();
    quantize_2d(&CausalTensor::new(vec![v; 32], vec![4, 8]).unwrap(), &t).unwrap()
}

#[test]
fn penalization_observables_match_the_closed_form_for_a_solid_box() {
    // χ = 1 on the 2.0 × 2.4 box: ∫χ dV = 4.8, so with η = 0.5 the integral is 9.6·(a − a_b).
    // Drag: 9.6·(1.0 − 0.4)/(½·3²·0.5) = 2.56. Lift: 9.6·(0.2 + 0.1)/2.25 = 1.28.
    // Heat: 9.6·(T_w − T) = 9.6·(7 − 4) = 28.8.
    let (dx, dy, eta) = (0.5, 0.3, 0.5);
    let chi = uni(1.0);
    let (cd, cl) = drag_lift(&chi, &uni(1.0), &uni(0.2), 0.4, -0.1, eta, dx, dy, 3.0, 0.5).unwrap();
    assert!((cd - 2.56).abs() < 1e-12, "C_d = {cd}");
    assert!((cl - 1.28).abs() < 1e-12, "C_l = {cl}");
    let q = penalization_heat_integral(&chi, &uni(4.0), 7.0, eta, dx, dy).unwrap();
    assert!((q - 28.8).abs() < 1e-11, "Q = {q}");
}

#[test]
fn penalization_observables_reject_degenerate_scales() {
    let a = uni(1.0);
    let drag = |p: [f64; 5]| drag_lift(&a, &a, &a, 0.0, 0.0, p[0], p[1], p[2], p[3], p[4]).is_ok();
    assert!(drag([1.0; 5]));
    assert!(
        drag([1.0, 1.0, 1.0, -1.0, 1.0]),
        "the reference speed enters squared"
    );
    for bad in [0.0, f64::NAN, f64::INFINITY] {
        for k in 0..5 {
            let mut p = [1.0; 5];
            p[k] = bad;
            assert!(!drag(p), "drag_lift {p:?}");
            if k < 3 {
                let q = penalization_heat_integral(&a, &a, 0.0, p[0], p[1], p[2]);
                assert!(q.is_err(), "heat {p:?}");
            }
        }
    }
    assert!(
        !drag([1.0, 1.0, 1.0, 1.0, -1.0]),
        "negative reference length"
    );
}

#[test]
fn strip_pressure_integrates_a_varying_state_with_both_momenta() {
    // p = 1 + k in cell k, on dx != dy, with ρ, u and v all varying: ∫p dA = dx·dy·Σ(1 + k) = 0.15·528.
    let (gamma, t) = (1.4, Truncation::<f64>::by_bond(64).unwrap());
    let mut c = [vec![], vec![], vec![], vec![]];
    for k in 0..32 {
        let x = k as f64;
        let (rho, u, v, p) = (1.0 + 0.1 * x, x.sin(), x.cos(), 1.0 + x);
        c[0].push(rho);
        c[1].push(rho * u);
        c[2].push(rho * v);
        c[3].push(p / (gamma - 1.0) + 0.5 * rho * (u * u + v * v));
    }
    let q =
        |d: &Vec<f64>| quantize_2d(&CausalTensor::new(d.clone(), vec![4, 8]).unwrap(), &t).unwrap();
    let mut state = [q(&c[0]), q(&c[1]), q(&c[2]), q(&c[3])];
    let force =
        |s: &_| deep_causality_cfd::strip_pressure_force(&uni(1.0), s, gamma, 2, 3, 0.5, 0.3, &t);
    let got = force(&state).unwrap();
    assert!((got - 79.2).abs() < 1e-9, "{got}");

    // One cell with E = 0 has a negative pressure.
    c[3][5] = 0.0;
    state[3] = q(&c[3]);
    assert!(force(&state).is_err());
}

#[test]
fn max_speed_rejects_a_non_finite_velocity() {
    // A NaN compares false with every maximum, so it must not read as a field at rest.
    let nan = quantize_2d(
        &CausalTensor::new(vec![0.0; 32], vec![4, 8]).unwrap(),
        &Truncation::<f64>::by_bond(64).unwrap(),
    )
    .unwrap()
    .scale(f64::NAN);
    assert!(max_speed(&nan, &uni(0.0), 2, 3).is_err());
    assert!(max_speed(&uni(1.0), &nan, 2, 3).is_err());
    assert!((max_speed(&uni(-3.0), &uni(4.0), 2, 3).unwrap() - 5.0).abs() < 1e-12);
}

#[test]
fn preserved_drag_fraction_rejects_a_non_finite_powered_force() {
    assert!(deep_causality_cfd::preserved_drag_fraction(f64::NAN, 1.0).is_err());
    assert!(deep_causality_cfd::preserved_drag_fraction(f64::INFINITY, 1.0).is_err());
}

#[test]
fn no_observable_returns_a_non_finite_value() {
    let t = Truncation::<f64>::by_bond(64).unwrap();
    let one = uni(1.0);
    let nan = one.scale(f64::NAN);
    let drag = |b: f64, eta: f64, u_ref: f64, d_ref: f64| {
        drag_lift(&one, &one, &one, b, 0.0, eta, 1.0, 1.0, u_ref, d_ref).is_ok()
    };
    assert!(drag(0.5, 1.0, 1.0, 1.0));
    // ½U²D overflows (C_d would read 0) or vanishes (C_d would be infinite).
    assert!(!drag(0.5, 1.0, 1e200, 1.0));
    assert!(!drag(0.5, 1.0, 1e-200, 1.0));
    // The integral 32/η, or its quotient by ½U²D, overflows.
    assert!(!drag(0.0, 1e-308, 1.0, 1.0));
    assert!(!drag(0.0, 1e-200, 1e-100, 1.0));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!drag(bad, 1.0, 1.0, 1.0), "u_body = {bad}");
        assert!(
            penalization_heat_integral(&one, &one, bad, 1.0, 1.0, 1.0).is_err(),
            "t_wall = {bad}"
        );
    }
    assert!(penalization_heat_integral(&one, &nan, 1.0, 1.0, 1.0, 1.0).is_err());

    let state = [uni(1.0), uni(0.0), uni(0.0), uni(2.5)];
    let strip = |gamma: f64, dx: f64, dy: f64| {
        deep_causality_cfd::strip_pressure_force(&one, &state, gamma, 2, 3, dx, dy, &t)
    };
    // p = 0.4·2.5 = 1 on 32 cells of area 0.15.
    assert!((strip(1.4, 0.5, 0.3).unwrap() - 4.8).abs() < 1e-12);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(strip(1.4, bad, 0.3).is_err(), "dx = {bad}");
        assert!(strip(1.4, 0.5, bad).is_err(), "dy = {bad}");
        assert!(strip(bad, 0.5, 0.3).is_err(), "gamma = {bad}");
    }
    assert!(strip(1.4, 1e200, 1e200).is_err(), "the area overflows");

    assert!(deep_causality_cfd::preserved_drag_fraction(1e200, 1e-200).is_err());
    assert!(kinetic_energy(&nan, &one).is_err());
    assert!(kinetic_energy(&one, &nan).is_err());
    let projector = QttProjector2d::new(2, 3, 1.0, 1.0, t).unwrap();
    assert!(divergence_residual(&projector, &one, &one).is_ok());
    assert!(divergence_residual(&projector, &nan, &one).is_err());
}
