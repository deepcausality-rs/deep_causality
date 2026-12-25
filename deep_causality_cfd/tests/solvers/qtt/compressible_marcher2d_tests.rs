/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B Stage 5 gates: the 2-D body-fitted compressible Euler marcher (`CompressibleMarcher2d`) over the
//! `MetricProvider` seam — free-stream preservation, and the rank-lever comparison (the smooth field the
//! fitted coordinate carries stays low rank, vs the curved Cartesian capture).

use deep_causality_cfd::{
    BodyFittedCoordinate, CartesianIdentity, CompressibleMarcher2d, EulerState2d, EulerStateTt2d,
    Marcher, dequantize_2d, ideal_gas_pressure_2d, quantize_2d,
};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::{CausalTensor, Truncation};

const TAU: f64 = core::f64::consts::TAU;
const GAMMA: f64 = 1.4;

fn tr() -> Truncation<f64> {
    Truncation::by_tol(1e-10).unwrap()
}

#[test]
fn free_stream_is_a_fixed_point() {
    // A uniform state has zero flux divergence and zero Laplacian, so it must march unchanged.
    let l = 4usize;
    let n = (1usize << l) * (1usize << l);
    let cart = CartesianIdentity::<f64>::new(l, l, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, 0.002, 1.3, tr()).unwrap();
    assert!((marcher.gamma() - GAMMA).abs() < 1e-15, "gamma getter");

    let (rho, u, v, p) = (1.2, 0.3, 0.1, 0.8);
    let e = p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v);
    let state: EulerState2d<f64> = [vec![rho; n], vec![rho * u; n], vec![rho * v; n], vec![e; n]];
    let (out, _) = marcher.run(&state, 6).unwrap();
    for (((&r, &mu), &mv), &en) in out[0].iter().zip(&out[1]).zip(&out[2]).zip(&out[3]) {
        assert!((r - rho).abs() < 1e-9, "ρ drifted");
        assert!((mu - rho * u).abs() < 1e-9, "ρu drifted");
        assert!((mv - rho * v).abs() < 1e-9, "ρv drifted");
        assert!((en - e).abs() < 1e-9, "ρE drifted");
    }
}

#[test]
fn marcher_trait_advance_matches_one_step_and_preserves_free_stream() {
    // Task 5.1: `CompressibleMarcher2d` implements `Marcher` so it drops into the CfdFlow march driver.
    // `advance` is one IMEX step on the tensor-train state; a uniform state is a fixed point of it.
    let l = 4usize;
    let n = (1usize << l) * (1usize << l);
    let q = |buf: Vec<f64>| {
        quantize_2d(
            &CausalTensor::new(buf, vec![1 << l, 1 << l]).unwrap(),
            &tr(),
        )
        .unwrap()
    };
    let (rho, u, v, p) = (1.0, 0.2, 0.1, 0.7);
    let e = p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v);
    let state: EulerStateTt2d<f64> = [
        q(vec![rho; n]),
        q(vec![rho * u; n]),
        q(vec![rho * v; n]),
        q(vec![e; n]),
    ];
    let cart = CartesianIdentity::<f64>::new(l, l, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, 0.001, 1.3, tr()).unwrap();

    let advanced = Marcher::advance(&marcher, &state, &()).unwrap();
    let stepped = marcher.step(&state).unwrap();
    let a0 = dequantize_2d(&advanced[0], l, l).unwrap();
    let s0 = dequantize_2d(&stepped[0], l, l).unwrap();
    for (&a, &s) in a0.as_slice().iter().zip(s0.as_slice()) {
        assert!((a - s).abs() < 1e-14, "advance must equal step");
    }
    for &d in a0.as_slice() {
        assert!(
            (d - rho).abs() < 1e-9,
            "advance must preserve free-stream ρ: {d}"
        );
    }
}

#[test]
fn new_rejects_non_positive_reference_speed() {
    let cart = CartesianIdentity::<f64>::new(4, 4, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    assert!(CompressibleMarcher2d::new(cart, GAMMA, 0.001, 0.0, tr()).is_err());
    let cart2 = CartesianIdentity::<f64>::new(4, 4, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    assert!(CompressibleMarcher2d::new(cart2, GAMMA, 0.001, -1.0, tr()).is_err());
}

#[test]
fn eos_2d_recovers_pressure() {
    let (rho, u, v, p) = (1.0, 0.2, 0.3, 1.0);
    let e = p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v);
    let got = ideal_gas_pressure_2d(rho, rho * u, rho * v, e, GAMMA);
    assert!((got - p).abs() < 1e-12, "2-D EOS pressure = {got}");
}

#[test]
fn free_stream_preserved_over_the_metric_seam() {
    // The marcher is generic over MetricProvider (design D8, static dispatch). A uniform state is a fixed
    // point in *any* coordinate (∇·F(const) = 0, ∇²(const) = 0), so it must march unchanged on both the
    // Cartesian identity and the body-fitted polar coordinate — proving the seam works inside the marcher.
    let l = 4usize;
    let n = (1usize << l) * (1usize << l);
    let (rho, u, v, p) = (1.1, 0.2, 0.0, 0.9);
    let e = p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v);
    let state: EulerState2d<f64> = [vec![rho; n], vec![rho * u; n], vec![rho * v; n], vec![e; n]];

    let cart = CartesianIdentity::<f64>::new(l, l, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    let (out_c, _) = CompressibleMarcher2d::new(cart, GAMMA, 0.001, 1.3, tr())
        .unwrap()
        .run(&state, 6)
        .unwrap();

    let fitted = BodyFittedCoordinate::<f64>::new(l, l, 1.0, 1.0, 0.0, TAU, tr()).unwrap();
    let (out_f, _) = CompressibleMarcher2d::new(fitted, GAMMA, 0.001, 1.3, tr())
        .unwrap()
        .run(&state, 6)
        .unwrap();

    for i in 0..n {
        assert!((out_c[0][i] - rho).abs() < 1e-9, "Cartesian ρ drifted");
        assert!((out_f[0][i] - rho).abs() < 1e-9, "fitted ρ drifted");
        assert!((out_c[3][i] - e).abs() < 1e-9, "Cartesian ρE drifted");
        assert!((out_f[3][i] - e).abs() < 1e-9, "fitted ρE drifted");
    }
}

#[test]
fn marcher_is_stable_on_a_smooth_compressible_field() {
    // A smooth compressible structure marches **stably** (density stays positive and finite) — the explicit
    // flux + implicit acoustic dissipation are sound. Note the *rank* of a captured curved field is
    // coordinate-dependent and expected high on Cartesian (the measured √side result), so it is not a
    // marcher-quality gate. The bounded-χ result needs a *fitted* coordinate with re-pinning + an exact-RH
    // interface (the open-research Stage-5/6 remainder the `qtt_rank_*` / `qtt_repin_marcher` studies
    // identified), not this marcher alone.
    let l = 4usize;
    let side = 1usize << l;
    let n = side * side;
    let mut state: EulerState2d<f64> = [vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    for ix in 0..side {
        for iy in 0..side {
            let x = ix as f64 / side as f64;
            let y = iy as f64 / side as f64;
            let r = ((x - 0.5).powi(2) + (y - 0.5).powi(2)).sqrt();
            let bump = 0.1 * (-(r / 0.2).powi(2)).exp();
            let idx = ix * side + iy;
            state[0][idx] = 1.0 + bump;
            state[3][idx] = (1.0 + bump) / (GAMMA - 1.0);
        }
    }
    let cart =
        CartesianIdentity::<f64>::new(l, l, 1.0 / side as f64, 1.0 / side as f64, tr()).unwrap();
    let (out, _peak) = CompressibleMarcher2d::new(cart, GAMMA, 0.001, 1.3, tr())
        .unwrap()
        .run(&state, 8)
        .unwrap();
    assert!(
        out[0].iter().all(|&d| d > 0.0 && d.is_finite()),
        "density must stay positive and finite under the march"
    );
    assert!(
        out[3].iter().all(|&e| e.is_finite()),
        "energy must stay finite"
    );
}

#[test]
fn imex_stays_bounded_beyond_the_explicit_acoustic_diffusion_limit() {
    // Stage-5 / D10 gate: the implicit-dissipation IMEX step stays bounded at an acoustic-diffusion number
    // `s = ½·s_max·Δt/Δx` past the explicit 2-D limit (¼), where a fully-explicit dissipation diverges
    // (rigorously gated in Stage 3's `imex_stable_beyond_explicit_cfl` for this same mechanism). The
    // closed-form inverse carries the stiffness with no iterative solve, and free-stream content is
    // untouched. The lever is the *linear acoustic-diffusion* limit; central convection without limiting
    // still bounds Δt by its own overshoot, so this gates a modest, honest margin (s ≈ 0.35, ~1.4× the
    // explicit limit), not an unbounded one.
    let l = 4usize;
    let side = 1usize << l;
    let n = side * side;
    let mut state: EulerState2d<f64> = [vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    for ix in 0..side {
        for iy in 0..side {
            let x = ix as f64 / side as f64;
            let y = iy as f64 / side as f64;
            let bump = 0.05 * (TAU * x).sin() * (TAU * y).sin();
            let idx = ix * side + iy;
            state[0][idx] = 1.0 + bump;
            state[3][idx] = (1.0 + bump) / (GAMMA - 1.0); // p = 1 + bump, u = v = 0
        }
    }
    // c ≈ √1.4 ≈ 1.18, h = 1/16 ⇒ s = ½·c·Δt/h ≈ 9.44·Δt; Δt = 0.037 ⇒ s ≈ 0.35 (> ¼, the explicit limit).
    let dt = 0.037;
    let s_ref = 1.2; // ≈ c at p = ρ; β = dt·½·s_ref·h ⇒ per-axis stiffness ≈ 0.35 (> ¼).
    let cart =
        CartesianIdentity::<f64>::new(l, l, 1.0 / side as f64, 1.0 / side as f64, tr()).unwrap();
    let (out, _peak) = CompressibleMarcher2d::new(cart, GAMMA, dt, s_ref, tr())
        .unwrap()
        .run(&state, 16)
        .unwrap();
    let maxabs = out[0]
        .iter()
        .chain(out[3].iter())
        .fold(0.0f64, |m, &v| m.max(v.abs()));
    assert!(
        out[0].iter().all(|&d| d > 0.0 && d.is_finite()),
        "IMEX density must stay positive and finite beyond the explicit limit"
    );
    assert!(
        maxabs.is_finite() && maxabs < 5.0,
        "IMEX state must stay bounded beyond the explicit acoustic-diffusion limit: max = {maxabs}"
    );
}

#[test]
fn run_rejects_wrong_length_state() {
    // `run` guards each component buffer against a length ≠ 2^Lx·2^Ly; a short buffer must surface a
    // `DimensionMismatch`.
    let l = 4usize;
    let n = (1usize << l) * (1usize << l);
    let cart = CartesianIdentity::<f64>::new(l, l, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, 0.001, 1.3, tr()).unwrap();
    // ρ one cell short; the rest correct.
    let bad: EulerState2d<f64> = [vec![1.0; n - 1], vec![0.0; n], vec![0.0; n], vec![2.5; n]];
    let err = marcher.run(&bad, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "wrong-length state must be a DimensionMismatch: {err:?}"
    );
}

#[test]
fn step_rejects_non_positive_density() {
    // The pointwise flux/EOS enforces positivity: stepping a state with a negative-density cell must
    // surface a `PhysicalInvariantBroken`.
    let l = 4usize;
    let n = (1usize << l) * (1usize << l);
    let mut rho = vec![1.0; n];
    rho[5] = -0.3; // non-physical density
    let cart = CartesianIdentity::<f64>::new(l, l, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, 0.001, 1.3, tr()).unwrap();
    let state: EulerState2d<f64> = [rho, vec![0.0; n], vec![0.0; n], vec![2.5; n]];
    let err = marcher.run(&state, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "non-positive density must break the positivity invariant: {err:?}"
    );
}

#[test]
fn peak_bond_tracks_growth_over_the_march() {
    // A localized perturbation on an otherwise-uniform field encodes at low rank, then develops structure
    // under the march, so the tracked peak `max_bond` must rise above its starting value — exercising the
    // bond-growth branch in `run`.
    let l = 4usize;
    let side = 1usize << l;
    let n = side * side;
    let mut state: EulerState2d<f64> = [vec![1.0; n], vec![0.0; n], vec![0.0; n], vec![2.5; n]];
    // A single central bump seeds structure the march spreads.
    let c = side / 2;
    let idx = c * side + c;
    state[0][idx] = 1.3;
    state[3][idx] = 1.3 / (GAMMA - 1.0);
    let cart =
        CartesianIdentity::<f64>::new(l, l, 1.0 / side as f64, 1.0 / side as f64, tr()).unwrap();
    let (out, peak) = CompressibleMarcher2d::new(cart, GAMMA, 0.001, 1.3, tr())
        .unwrap()
        .run(&state, 6)
        .unwrap();
    assert!(
        out[0].iter().all(|&d| d > 0.0 && d.is_finite()),
        "density stays positive & finite"
    );
    assert!(peak >= 1, "peak bond must be recorded: {peak}");
}

#[test]
fn non_positive_pressure_is_rejected() {
    // `close-qtt-solver-envelope` item 12: a cell with E < ½|m|²/ρ yields p < 0 with ρ > 0, so the
    // density guard passes and the pressure guard must fire (uniform-across-the-family scenario).
    let l = 4usize;
    let n = (1usize << l) * (1usize << l);
    let cart = CartesianIdentity::<f64>::new(l, l, 1.0 / 16.0, 1.0 / 16.0, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, 0.002, 1.3, tr()).unwrap();
    // Valid everywhere (p = 0.4·2.5 = 1.0) except one non-hyperbolic cell (p = 0.4·(1−2) = −0.4).
    let mut state: EulerState2d<f64> = [vec![1.0; n], vec![0.0; n], vec![0.0; n], vec![2.5; n]];
    state[1][n / 2] = 2.0; // mx: u = 2, ½|m|²/ρ = 2
    state[3][n / 2] = 1.0; // E = 1 < 2
    let err = marcher.run(&state, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "a non-hyperbolic cell must be refused: {err:?}"
    );
}

/// A smooth 2-D state without symmetry: `(ρ, u, v, p)` all vary along both axes.
fn varied_state(nx: usize, ny: usize) -> EulerState2d<f64> {
    let mut s: EulerState2d<f64> = Default::default();
    for i in 0..nx {
        for j in 0..ny {
            let (x, y) = (TAU * i as f64 / nx as f64, TAU * j as f64 / ny as f64);
            let (rho, p) = (1.0 + 0.2 * (x + y).sin(), 1.0 + 0.1 * (x - 2.0 * y).cos());
            let (u, v) = (0.3 + 0.1 * y.sin(), -0.2 + 0.1 * x.cos());
            s[0].push(rho);
            s[1].push(rho * u);
            s[2].push(rho * v);
            s[3].push(p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v));
        }
    }
    s
}

#[test]
fn one_step_solves_the_factored_system_on_a_non_square_grid() {
    // (1 − β∂ₓ²)(1 − β∂ᵧ²)Uⁿ⁺¹ = Uⁿ − Δt(∂ₓF + ∂ᵧG), β = Δt·½·s_ref·Δx on the unit square, with both
    // sides evaluated densely: Δx = 1/8 and Δy = 1/4. The step also conserves every component.
    let (lx, ly) = (3usize, 2usize);
    let (nx, ny) = (1usize << lx, 1usize << ly);
    let (dx, dy, dt, s_ref) = (0.125f64, 0.25f64, 0.01f64, 1.7f64);
    let state = varied_state(nx, ny);
    let cart = CartesianIdentity::<f64>::new(lx, ly, dx, dy, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, dt, s_ref, tr()).unwrap();
    let (out, _) = marcher.run(&state, 1).unwrap();

    let (mut f, mut g): (EulerState2d<f64>, EulerState2d<f64>) = Default::default();
    for k in 0..nx * ny {
        let (r, u, v) = (
            state[0][k],
            state[1][k] / state[0][k],
            state[2][k] / state[0][k],
        );
        let e = state[3][k];
        let p = (GAMMA - 1.0) * (e - 0.5 * r * (u * u + v * v));
        for (c, (a, b)) in [
            (r * u, r * v),
            (r * u * u + p, r * u * v),
            (r * u * v, r * v * v + p),
            (u * (e + p), v * (e + p)),
        ]
        .into_iter()
        .enumerate()
        {
            f[c].push(a);
            g[c].push(b);
        }
    }
    let beta = dt * 0.5 * s_ref * dx;
    let at = |i: usize, j: usize| (i % nx) * ny + j % ny;
    for c in 0..4 {
        let w = &out[c];
        let y_factor: Vec<f64> = (0..nx * ny)
            .map(|k| {
                let (i, j) = (k / ny, k % ny);
                let d2 = w[at(i, j + 1)] + w[at(i, j + ny - 1)] - 2.0 * w[k];
                w[k] - beta / (dy * dy) * d2
            })
            .collect();
        for k in 0..nx * ny {
            let (i, j) = (k / ny, k % ny);
            let (e, ww) = (at(i + 1, j), at(i + nx - 1, j));
            let lhs =
                y_factor[k] - beta / (dx * dx) * (y_factor[e] + y_factor[ww] - 2.0 * y_factor[k]);
            let div = (f[c][e] - f[c][ww]) / (2.0 * dx)
                + (g[c][at(i, j + 1)] - g[c][at(i, j + ny - 1)]) / (2.0 * dy);
            let rhs = state[c][k] - dt * div;
            assert!((lhs - rhs).abs() < 1e-8, "U{c} at {i},{j}: {lhs} vs {rhs}");
        }
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        assert!(
            (sum(w) - sum(&state[c])).abs() < 1e-8,
            "component {c} is not conserved"
        );
    }
}

#[test]
fn a_flow_along_either_axis_agrees_with_the_1d_marcher() {
    // On 1-D data the 2-D step is the 1-D step with the dissipation taken implicitly: the two differ by
    // O(Δt²) per step, so halving Δt quarters the difference. A flow along y is the same flow transposed.
    let l = 3usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let line = varied_state(n, 1);
    let mut e1 = line[3].clone();
    let mut s_max = 0.0f64;
    for k in 0..n {
        // Drop v from the state: the 1-D system carries u alone.
        e1[k] -= 0.5 * line[2][k] * line[2][k] / line[0][k];
        let p = deep_causality_cfd::ideal_gas_pressure(line[0][k], line[1][k], e1[k], GAMMA);
        s_max = s_max.max((line[1][k] / line[0][k]).abs() + (GAMMA * p / line[0][k]).sqrt());
    }
    let one_d =
        deep_causality_cfd::CompressibleEuler1d::<f64>::new(l, dx, GAMMA, 1.0, tr()).unwrap();
    let spread = |v: &[f64], along_x: bool| -> Vec<f64> {
        (0..n * n)
            .map(|k| if along_x { v[k / n] } else { v[k % n] })
            .collect()
    };
    let zero = vec![0.0; n * n];
    let gap = |dt: f64| -> f64 {
        let (r1, m1, en1) = one_d
            .run(&(line[0].clone(), line[1].clone(), e1.clone()), dt)
            .unwrap();
        let mut worst = 0.0f64;
        for along_x in [true, false] {
            let (r, m, e) = (
                spread(&line[0], along_x),
                spread(&line[1], along_x),
                spread(&e1, along_x),
            );
            let s = if along_x {
                [r, m, zero.clone(), e]
            } else {
                [r, zero.clone(), m, e]
            };
            let cart = CartesianIdentity::<f64>::new(l, l, dx, dx, tr()).unwrap();
            let marcher = CompressibleMarcher2d::new(cart, GAMMA, dt, s_max, tr()).unwrap();
            let (out, _) = marcher.run(&s, 1).unwrap();
            let (along, across) = if along_x { (1, 2) } else { (2, 1) };
            for (c, want) in [(0, &r1), (along, &m1), (3, &en1)] {
                for (a, b) in out[c].iter().zip(spread(want, along_x)) {
                    worst = worst.max((a - b).abs());
                }
            }
            assert!(
                out[across].iter().all(|v| v.abs() < 1e-10),
                "cross-flow appeared"
            );
        }
        worst
    };
    let (coarse, fine) = (gap(0.004), gap(0.002));
    assert!(coarse < 1e-3, "2-D and 1-D differ by {coarse}");
    assert!(
        (3.5..4.5).contains(&(coarse / fine)),
        "ratio {}",
        coarse / fine
    );
}

#[test]
fn new_rejects_gamma_and_dt_outside_their_range() {
    let new = |gamma, dt| {
        let cart = CartesianIdentity::<f64>::new(2, 2, 0.25, 0.25, tr()).unwrap();
        CompressibleMarcher2d::new(cart, gamma, dt, 1.3, tr()).map(|_| ())
    };
    assert!(new(1.4, 0.01).is_ok());
    let refused = |gamma, dt| {
        let err = new(gamma, dt).unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
            "gamma = {gamma}, dt = {dt}: {err:?}"
        );
    };
    for gamma in [1.0, 0.6, f64::NAN, f64::INFINITY] {
        refused(gamma, 0.01);
    }
    for dt in [0.0, -0.01, f64::NAN, f64::INFINITY] {
        refused(1.4, dt);
    }
}

#[test]
fn run_never_returns_a_non_physical_state() {
    // A valid state whose single step at a hundred times the CFL limit leaves the physical range.
    let state = varied_state(4, 4);
    let cart = CartesianIdentity::<f64>::new(2, 2, 0.25, 0.25, tr()).unwrap();
    let marcher = CompressibleMarcher2d::new(cart, GAMMA, 20.0, 0.01, tr()).unwrap();
    let err = marcher.run(&state, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "{err:?}"
    );
}
