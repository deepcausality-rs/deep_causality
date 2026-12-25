/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_cfd::{Marcher, QttIncompressible2d, dequantize_2d, quantize_2d};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::{CausalTensor, CausalTensorTrain, Truncation};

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

// The 2-D Taylor–Green vortex: u = −cos(x)sin(y), v = sin(x)cos(y); the velocity decays as e^{−2νt}
// (the nonlinear convection is a pure gradient, removed by the projection).
fn tg_u(x: f64, y: f64) -> f64 {
    -(x.cos() * y.sin())
}
fn tg_v(x: f64, y: f64) -> f64 {
    x.sin() * y.cos()
}

#[test]
fn taylor_green_vortex_decays() {
    let dx = TAU / N as f64;
    let (nu, dt, steps) = (0.05f64, 0.02f64, 10usize);
    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttIncompressible2d::new(L, L, dx, dx, dt, nu, trunc).unwrap();

    let (u, v) = solver
        .run(&field(dx, tg_u), &field(dx, tg_v), steps)
        .unwrap();
    let decay = (-2.0 * nu * dt * steps as f64).exp();
    let (us, vs) = (u.as_slice(), v.as_slice());
    let mut max_err = 0.0f64;
    for i in 0..N {
        for j in 0..N {
            let (x, y) = (i as f64 * dx, j as f64 * dx);
            max_err = max_err
                .max((us[i * N + j] - tg_u(x, y) * decay).abs())
                .max((vs[i * N + j] - tg_v(x, y) * decay).abs());
        }
    }
    assert!(max_err <= 2e-2, "Taylor–Green decay error {max_err}");
}

fn max_divergence(u: &CausalTensor<f64>, v: &CausalTensor<f64>, dx: f64) -> f64 {
    let (us, vs) = (u.as_slice(), v.as_slice());
    let mut m = 0.0f64;
    for i in 0..N {
        for j in 0..N {
            let dudx = (us[((i + 1) % N) * N + j] - us[((i + N - 1) % N) * N + j]) / (2.0 * dx);
            let dvdy = (vs[i * N + (j + 1) % N] - vs[i * N + (j + N - 1) % N]) / (2.0 * dx);
            m = m.max((dudx + dvdy).abs());
        }
    }
    m
}

#[test]
fn scalar_rate_is_zero_for_a_uniform_field_at_rest() {
    // rate = −(u·∇)s + κ·∇²s. With u = v = 0 (no advection) and s constant (∇²s = 0), the rate must
    // vanish identically — exercising the passive-scalar transport seam the immersed marcher rides.
    let dx = TAU / N as f64;
    let (nu, dt) = (0.05f64, 0.02f64);
    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttIncompressible2d::new(L, L, dx, dx, dt, nu, trunc).unwrap();

    let zero = quantize_2d(&field(dx, |_x, _y| 0.0), &trunc).unwrap();
    let s = quantize_2d(&field(dx, |_x, _y| 3.3), &trunc).unwrap();
    let rate = solver.scalar_rate(&s, &zero, &zero, 0.02).unwrap();
    let rd = dequantize_2d(&rate, L, L).unwrap();
    for v in rd.as_slice() {
        assert!(
            v.abs() < 1e-9,
            "scalar rate of a uniform field at rest must vanish: {v}"
        );
    }
}

#[test]
fn scalar_rate_diffuses_a_sinusoid() {
    // With u = v = 0 the rate reduces to pure diffusion κ·∇²s. For s = sin(x) the Laplacian is −sin(x),
    // so κ·∇²s ≈ −κ·s (up to O(dx²)): the rate has the opposite sign of s.
    let dx = TAU / N as f64;
    let (nu, dt, kappa) = (0.05f64, 0.02f64, 0.1f64);
    let trunc = Truncation::<f64>::by_tol(1e-10).unwrap();
    let solver = QttIncompressible2d::new(L, L, dx, dx, dt, nu, trunc).unwrap();

    let zero = quantize_2d(&field(dx, |_x, _y| 0.0), &trunc).unwrap();
    let s = quantize_2d(&field(dx, |x, _y| x.sin()), &trunc).unwrap();
    let rate = solver.scalar_rate(&s, &zero, &zero, kappa).unwrap();
    let rd = dequantize_2d(&rate, L, L).unwrap();
    let sd = dequantize_2d(&s, L, L).unwrap();
    let mut max_err = 0.0f64;
    for (r, sv) in rd.as_slice().iter().zip(sd.as_slice()) {
        max_err = max_err.max((r - (-kappa * sv)).abs());
    }
    assert!(max_err < 5e-3, "diffusion rate should be ≈ −κ·s: {max_err}");
}

#[test]
fn rate_pair_convection_matches_the_analytic_reference_with_nonzero_velocity() {
    // The shipped convection path `rate_pair` — the one the immersed-body marcher rides — carries
    // `(−(u·∇)u + ν∇²u, −(u·∇)v + ν∇²v)` with no projection, so a nonzero-velocity convection term
    // survives here. The full-solver Taylor–Green test cannot check it: there the convection is a
    // pure gradient the projection annihilates, so a sign flip in the shipped convection is invisible.
    //
    // Independent reference: u = sin(x), v = sin(y) on [0, 2π]². Then
    //   (u·∇)u = u·∂ₓu = ½sin(2x),  ∇²u = −sin(x)  ⇒  ru = −½sin(2x) − ν·sin(x);
    //   (u·∇)v = v·∂ᵧv = ½sin(2y),  ∇²v = −sin(y)  ⇒  rv = −½sin(2y) − ν·sin(y).
    // The bound covers the centered-FD truncation at 64² (dx ≈ 0.098; the sin(2·) term carries the
    // largest truncation, ≈ 0.2 % of its 0.5 amplitude). A sign flip in the shipped convection changes
    // each rate by up to 1.0, far outside the bound, so this test bites on one.
    const LC: usize = 6;
    const NC: usize = 1 << LC;
    let dx = TAU / NC as f64;
    let nu = 0.05f64;
    let trunc = Truncation::<f64>::by_tol(1e-12).unwrap();
    let solver = QttIncompressible2d::new(LC, LC, dx, dx, 0.001, nu, trunc).unwrap();

    let mk = |f: fn(f64, f64) -> f64| {
        let mut data = vec![0.0f64; NC * NC];
        for i in 0..NC {
            for j in 0..NC {
                data[i * NC + j] = f(i as f64 * dx, j as f64 * dx);
            }
        }
        quantize_2d(&CausalTensor::new(data, vec![NC, NC]).unwrap(), &trunc).unwrap()
    };
    let u = mk(|x, _y| x.sin());
    let v = mk(|_x, y| y.sin());

    let (ru, rv) = solver.rate_pair(&u, &v).unwrap();
    let rud = dequantize_2d(&ru, LC, LC).unwrap();
    let rvd = dequantize_2d(&rv, LC, LC).unwrap();

    let mut max_err = 0.0f64;
    for i in 0..NC {
        for j in 0..NC {
            let (x, y) = (i as f64 * dx, j as f64 * dx);
            let ru_ref = -0.5 * (2.0 * x).sin() - nu * x.sin();
            let rv_ref = -0.5 * (2.0 * y).sin() - nu * y.sin();
            max_err = max_err
                .max((rud.as_slice()[i * NC + j] - ru_ref).abs())
                .max((rvd.as_slice()[i * NC + j] - rv_ref).abs());
        }
    }
    assert!(
        max_err < 3e-3,
        "rate_pair convection+diffusion vs the analytic reference: {max_err}"
    );
}

#[test]
fn run_rejects_wrong_shape_fields() {
    let dx = TAU / N as f64;
    let (nu, dt) = (0.05f64, 0.02f64);
    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttIncompressible2d::new(L, L, dx, dx, dt, nu, trunc).unwrap();

    let bad = CausalTensor::new(vec![0.0f64; N * (N / 2)], vec![N, N / 2]).unwrap();
    let good = field(dx, |_x, _y| 0.0);
    let err = solver.run(&bad, &good, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "wrong-shape field must be a DimensionMismatch: {err:?}"
    );
}

#[test]
fn stays_divergence_free_and_bounded_rank() {
    let dx = TAU / N as f64;
    let (nu, dt) = (0.05f64, 0.02f64);
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    let solver = QttIncompressible2d::new(L, L, dx, dx, dt, nu, trunc).unwrap();

    let mut state: (CausalTensorTrain<f64>, CausalTensorTrain<f64>) = (
        quantize_2d(&field(dx, tg_u), &trunc).unwrap(),
        quantize_2d(&field(dx, tg_v), &trunc).unwrap(),
    );
    for _ in 0..30 {
        state = solver.advance(&state, &()).unwrap();
        let bond = state.0.cores().iter().map(|c| c.shape()[2]).max().unwrap();
        assert!(bond <= 12, "bond grew under recompression: {bond}");
        let u = dequantize_2d(&state.0, L, L).unwrap();
        let v = dequantize_2d(&state.1, L, L).unwrap();
        let div = max_divergence(&u, &v, dx);
        assert!(div <= 1e-5, "divergence grew: {div}");
    }
}

// --- Numerical-envelope validation (close-qtt-solver-envelope, item 13) ---------------------------

#[test]
fn a_negative_viscosity_is_refused() {
    let dx = TAU / N as f64;
    let trunc = Truncation::<f64>::by_bond(64).unwrap();
    assert!(
        QttIncompressible2d::new(L, L, dx, dx, 0.005, -0.1, trunc).is_err(),
        "a negative kinematic viscosity must be refused"
    );
}

#[test]
fn a_non_positive_spacing_is_refused() {
    let trunc = Truncation::<f64>::by_bond(64).unwrap();
    assert!(
        QttIncompressible2d::new(L, L, 0.0, 0.1, 0.005, 0.05, trunc).is_err(),
        "dx = 0 must be refused"
    );
}

#[test]
fn a_dt_beyond_the_diffusive_limit_is_refused_and_names_it() {
    let dx = TAU / N as f64; // 0.3927; dx²/(4·0.05) = 0.771
    let trunc = Truncation::<f64>::by_bond(64).unwrap();
    let Err(err) = QttIncompressible2d::new(L, L, dx, dx, 1.0, 0.05, trunc) else {
        panic!("dt = 1.0 exceeds the diffusive limit 0.771");
    };
    let msg = format!("{err:?}");
    assert!(
        msg.contains("diffusive") && msg.contains('1'),
        "the diagnostic must name the diffusive limit and the values: {msg}"
    );
}

#[test]
fn rates_match_the_dense_stencil_on_an_unequal_grid() {
    // lx != ly, dx != dy, and fields without symmetry: every cell of −(u·∇)a + ν∇²a against the dense
    // periodic stencil, for both velocity components and for a passive scalar.
    let (lx, ly, dx, dy) = (2usize, 3usize, 0.5f64, 0.3f64);
    let (nx, ny) = (1usize << lx, 1usize << ly);
    let (nu, kappa) = (0.05f64, 0.02f64);
    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttIncompressible2d::new(lx, ly, dx, dy, 0.01, nu, trunc).unwrap();
    let dense = |a: f64, b: f64| -> Vec<f64> {
        (0..nx * ny)
            .map(|k| (a * k as f64).sin() + (b * (k * k) as f64).cos())
            .collect()
    };
    let (u, v, s) = (dense(0.7, 0.3), dense(1.3, 0.1), dense(0.4, 0.9));
    let q = |f: &[f64]| {
        quantize_2d(
            &CausalTensor::new(f.to_vec(), vec![nx, ny]).unwrap(),
            &trunc,
        )
        .unwrap()
    };
    let (qu, qv, qs) = (q(&u), q(&v), q(&s));
    let check = |got: &CausalTensorTrain<f64>, a: &[f64], diff: f64, what: &str| {
        let got = dequantize_2d(got, lx, ly).unwrap();
        for i in 0..nx {
            for j in 0..ny {
                let at = |i: usize, j: usize| a[(i % nx) * ny + j % ny];
                let (e, w) = (at(i + 1, j), at(i + nx - 1, j));
                let (n, s) = (at(i, j + 1), at(i, j + ny - 1));
                let k = i * ny + j;
                let conv = u[k] * (e - w) / (2.0 * dx) + v[k] * (n - s) / (2.0 * dy);
                let lap = (e + w - 2.0 * a[k]) / (dx * dx) + (n + s - 2.0 * a[k]) / (dy * dy);
                let want = diff * lap - conv;
                let g = got.as_slice()[k];
                assert!((g - want).abs() < 1e-10, "{what} at {i},{j}: {g} vs {want}");
            }
        }
    };
    let (ru, rv) = solver.rate_pair(&qu, &qv).unwrap();
    check(&ru, &u, nu, "u rate");
    check(&rv, &v, nu, "v rate");
    check(
        &solver.scalar_rate(&qs, &qu, &qv, kappa).unwrap(),
        &s,
        kappa,
        "scalar rate",
    );
}

#[test]
fn taylor_green_decays_by_the_discrete_factor_on_a_non_square_grid() {
    // On the grid the convection of the Taylor–Green vortex is a function of x plus a function of y, a
    // gradient the projection removes, and the five-point Laplacian has the eigenvalue
    // −4(1 − cos Δ)/Δ². Each explicit step therefore multiplies the vortex by 1 − 4νΔt(1 − cos Δ)/Δ².
    let (lx, ly) = (3usize, 4usize);
    let d = TAU / 8.0;
    let (nu, dt, steps) = (0.05f64, 0.02f64, 10i32);
    let trunc = Truncation::<f64>::by_bond(4096).unwrap();
    let solver = QttIncompressible2d::new(lx, ly, d, d, dt, nu, trunc).unwrap();
    let mk = |f: fn(f64, f64) -> f64| {
        let data = (0..128)
            .map(|k| f((k / 16) as f64 * d, (k % 16) as f64 * d))
            .collect();
        CausalTensor::new(data, vec![8, 16]).unwrap()
    };
    let (u0, v0) = (mk(tg_u), mk(tg_v));
    let (u, v) = solver.run(&u0, &v0, steps as usize).unwrap();
    let g = (1.0 - 4.0 * nu * dt * (1.0 - d.cos()) / (d * d)).powi(steps);
    for (got, start) in [(u, u0), (v, v0)] {
        for (a, b) in got.as_slice().iter().zip(start.as_slice()) {
            assert!((a - g * b).abs() < 1e-11, "{a} vs {}", g * b);
        }
    }
}

#[test]
fn the_envelope_is_checked_per_parameter() {
    let t = Truncation::<f64>::by_bond(16).unwrap();
    let ok = |dx, dy, dt, nu| QttIncompressible2d::<f64>::new(2, 2, dx, dy, dt, nu, t).is_ok();
    // min(dx, dy)²/(4ν) = 0.25 with either axis the finer one.
    for (dx, dy) in [(0.5, 1.0), (1.0, 0.5)] {
        assert!(ok(dx, dy, 0.25, 0.25), "dt at the limit");
        assert!(!ok(dx, dy, 0.2501, 0.25), "dt beyond the limit");
        assert!(
            ok(dx, dy, 10.0, 0.0),
            "an inviscid solve has no diffusive limit"
        );
    }
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(!ok(bad, 0.5, 0.01, 0.1), "dx = {bad}");
        assert!(!ok(0.5, bad, 0.01, 0.1), "dy = {bad}");
        assert!(!ok(0.5, 0.5, bad, 0.1), "dt = {bad}");
    }
    assert!(!ok(0.5, 0.5, 0.01, f64::NAN), "nu = NaN");
}

#[test]
fn a_spacing_whose_square_is_out_of_range_is_refused() {
    // With dx² = ∞ the limit dx²/(4ν) is infinite or NaN, and neither refuses any dt.
    let t = Truncation::<f64>::by_bond(16).unwrap();
    for bad in [1e160, 1e-170] {
        for nu in [0.0, 1e308] {
            for (dx, dy) in [(bad, bad), (1.0, bad), (bad, 1.0)] {
                assert!(
                    QttIncompressible2d::<f64>::new(2, 2, dx, dy, 0.01, nu, t).is_err(),
                    "2-D: dx = {dx}, dy = {dy}, nu = {nu}"
                );
            }
            assert!(
                deep_causality_cfd::QttLinear1d::<f64>::new(2, bad, 0.01, 0.0, nu, t).is_err(),
                "1-D: dx = {bad}, nu = {nu}"
            );
        }
    }
}
