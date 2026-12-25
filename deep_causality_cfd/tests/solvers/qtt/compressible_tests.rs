/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B Stage 2: the 1-D compressible Euler QTT marcher — conservation, free-stream preservation,
//! the ideal-gas EOS, and the Sod shock tube against the exact Riemann solution.

use deep_causality_cfd::{CompressibleEuler1d, ideal_gas_pressure};
use deep_causality_num::{BFloat16, FromPrimitive};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::Truncation;

const TAU: f64 = core::f64::consts::TAU;

fn trunc() -> Truncation<f64> {
    Truncation::by_tol(1e-10).unwrap()
}

#[test]
fn eos_recovers_pressure() {
    // p = (γ−1)(E − ½ m²/ρ). For ρ=1, u=0.1 (m=0.1), p=1: E = p/(γ−1) + ½ρu² = 2.5 + 0.005.
    let gamma = 1.4f64;
    let (rho, u, p) = (1.0f64, 0.1f64, 1.0f64);
    let m = rho * u;
    let e = p / (gamma - 1.0) + 0.5 * rho * u * u;
    let recovered = ideal_gas_pressure(rho, m, e, gamma);
    assert!((recovered - p).abs() < 1e-12, "EOS pressure = {recovered}");
}

#[test]
fn free_stream_preserved() {
    // A uniform state is a fixed point: ∂ₓF(const) = 0 and ∂²ₓ(const) = 0.
    let l = 6usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.4, trunc()).unwrap();
    let (rho, u, p) = (1.2, 0.3, 0.8);
    let m = rho * u;
    let e = p / (1.4 - 1.0) + 0.5 * rho * u * u;
    let state0 = (vec![rho; n], vec![m; n], vec![e; n]);
    let (rf, mf, ef) = solver.run(&state0, 0.1).unwrap();
    for i in 0..n {
        assert!((rf[i] - rho).abs() < 1e-9, "ρ drifted at {i}: {}", rf[i]);
        assert!((mf[i] - m).abs() < 1e-9, "ρu drifted at {i}: {}", mf[i]);
        assert!((ef[i] - e).abs() < 1e-9, "ρE drifted at {i}: {}", ef[i]);
    }
}

#[test]
fn conserves_mass_momentum_energy() {
    // On a periodic domain with no sources, ∫ρ, ∫ρu, ∫ρE are conserved to the rounding floor (the
    // conservative central flux difference and the Rusanov dissipation both sum to zero periodically).
    let l = 7usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.4, trunc()).unwrap();
    let mut rho0 = vec![0.0; n];
    let mut m0 = vec![0.0; n];
    let mut e0 = vec![0.0; n];
    for i in 0..n {
        let x = (i as f64 + 0.5) * dx;
        let rho = 1.0 + 0.2 * (TAU * x).sin();
        let u = 0.1;
        let p = 1.0 + 0.1 * (TAU * x).cos();
        rho0[i] = rho;
        m0[i] = rho * u;
        e0[i] = p / (1.4 - 1.0) + 0.5 * rho * u * u;
    }
    let sum = |v: &[f64]| v.iter().sum::<f64>();
    let (s_rho, s_m, s_e) = (sum(&rho0), sum(&m0), sum(&e0));
    let (rf, mf, ef) = solver.run(&(rho0, m0, e0), 0.05).unwrap();
    assert!(
        (sum(&rf) - s_rho).abs() / s_rho < 1e-9,
        "mass not conserved"
    );
    assert!(
        (sum(&mf) - s_m).abs() / s_m.abs() < 1e-8,
        "momentum not conserved"
    );
    assert!((sum(&ef) - s_e).abs() / s_e < 1e-9, "energy not conserved");
}

#[test]
fn gamma_getter_returns_ratio_of_specific_heats() {
    // The `gamma()` accessor returns the ratio passed to `new`.
    let l = 4usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.4, trunc()).unwrap();
    assert!((solver.gamma() - 1.4).abs() < 1e-15, "gamma getter");
}

#[test]
fn run_rejects_wrong_length_state() {
    // `run` guards each of the three component buffers against a length ≠ 2^L; a short ρ buffer must
    // surface a `DimensionMismatch`.
    let l = 4usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.4, trunc()).unwrap();
    // ρ is one cell short of 2^L; ρu and ρE are the right length.
    let state0 = (vec![1.0; n - 1], vec![0.1; n], vec![2.5; n]);
    let err = solver.run(&state0, 0.05).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "wrong-length state must be a DimensionMismatch: {err:?}"
    );
}

#[test]
fn run_rejects_non_positive_density() {
    // The flux/EOS enforces the positivity invariant: a negative-density cell in the initial state must
    // surface a `PhysicalInvariantBroken` on the first flux evaluation.
    let l = 4usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.4, trunc()).unwrap();
    let mut rho = vec![1.0; n];
    rho[3] = -0.5; // non-physical density
    let state0 = (rho, vec![0.0; n], vec![2.5; n]);
    let err = solver.run(&state0, 0.05).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "non-positive density must break the positivity invariant: {err:?}"
    );
}

#[test]
fn run_rejects_non_finite_momentum() {
    // A positive finite density with a non-finite momentum (NaN) gives a NaN pressure
    // `p = (γ−1)(E − ½m²/ρ)`. Since `close-qtt-solver-envelope`, the pressure guard inside
    // `flux_and_speed` catches this at the **root cause** — a non-finite pressure at a named cell —
    // rather than three steps downstream at the aggregate `s_max` wave-speed check, which this input
    // used to reach. The state is still rejected; the diagnostic is now more specific.
    //
    // The `s_max <= 0 || !finite` guard in `run` is retained as defence in depth (a future flux
    // variant could produce a degenerate wave speed with valid pressure), but with every returned
    // cell now guaranteed `p > 0`, `s_max = max(|u|+c) ≥ c > 0`, so it is no longer the first line
    // for this input.
    let l = 4usize;
    let n = 1usize << l;
    let dx = 1.0 / n as f64;
    let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.4, trunc()).unwrap();
    let state0 = (vec![1.0; n], vec![f64::NAN; n], vec![2.5; n]);
    let err = solver.run(&state0, 0.05).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "a NaN momentum yields a NaN pressure, refused at the pressure guard: {err:?}"
    );
}

// --- Pressure positivity guard (close-qtt-solver-envelope, items 12 / 12b) ------------------------
//
// The ideal-gas EOS is hyperbolic only for p > 0. A state with E < ½m²/ρ yields p < 0 while ρ stays
// positive, so the density guard passes and the pressure guard must fire. Before this change the
// flux carried the unfloored p while only the wave speed was floored — and that floor,
// `from_f64(1e-300)`, was exactly 0.0 at f32 (an infallible lossy cast returns Some(0.0)), so it
// vanished in a supported precision. The fix rejects instead of flooring, which is a comparison and
// therefore identical at every precision.

use deep_causality_tensor::Truncation as Trunc;

/// Build a one-cell-bad 1-D Euler state at precision `R` and report whether one march step rejects
/// it. `ρ = 1, m = 2 (u = 2), E = 1` ⇒ `p = (γ−1)(E − ½m²/ρ) = 0.4·(1 − 2) = −0.4 < 0`.
fn euler_rejects_non_hyperbolic<R>() -> bool
where
    R: deep_causality_cfd::CfdScalar + deep_causality_algebra::ConjugateScalar<Real = R>,
{
    let l = 4usize;
    let n = 1usize << l;
    let f = |x: f64| R::from_f64(x).unwrap();
    let dx = f(1.0 / n as f64);
    let tr = Trunc::<R>::by_tol(f(1e-6)).unwrap();
    let solver = CompressibleEuler1d::<R>::new(l, dx, f(1.4), f(0.4), tr).unwrap();

    let mut rho = vec![f(1.0); n];
    let mut mom = vec![f(2.0); n];
    let mut energy = vec![f(1.0); n];
    // Keep every other cell hyperbolic so only the seeded cell is non-hyperbolic.
    for i in 0..n {
        if i != n / 2 {
            rho[i] = f(1.0);
            mom[i] = f(0.0);
            energy[i] = f(2.5); // p = 0.4·2.5 = 1.0 > 0
        }
    }
    solver.run(&(rho, mom, energy), f(0.05)).is_err()
}

#[test]
fn a_non_hyperbolic_state_is_rejected() {
    assert!(
        euler_rejects_non_hyperbolic::<f64>(),
        "a cell with p < 0 must be refused, not floored into the flux"
    );
}

#[test]
fn the_pressure_guard_trips_identically_at_f32_and_f64() {
    // The precision-parity scenario: the same non-hyperbolic state must be judged the same way at
    // both precisions. This is the regression test for the `1e-300`-becomes-0.0-at-f32 trap.
    let at_f64 = euler_rejects_non_hyperbolic::<f64>();
    let at_f32 = euler_rejects_non_hyperbolic::<f32>();
    assert_eq!(
        at_f64, at_f32,
        "the guard must trip identically at f32 and f64 (f64={at_f64}, f32={at_f32})"
    );
    assert!(
        at_f32,
        "and it must actually trip, not agree by both passing"
    );
}

// --- Numerical-envelope validation (reconcile-cfd-docs-and-traceability, item 13.9) --------------

#[test]
fn a_cfl_outside_the_unit_interval_is_refused_and_names_it() {
    let dx = TAU / 64.0;
    for bad in [0.0, -0.5, 1.5, f64::NAN, f64::INFINITY] {
        let Err(err) = CompressibleEuler1d::new(6, dx, 1.4, bad, trunc()) else {
            panic!("CFL {bad} is outside (0, 1] and must be refused");
        };
        let msg = format!("{err:?}");
        assert!(
            matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)) && msg.contains("CFL"),
            "the diagnostic must name the CFL number: {msg}"
        );
    }
}

#[test]
fn a_gamma_at_or_below_one_is_refused_and_names_it() {
    let dx = TAU / 64.0;
    for bad in [1.0, 0.5, -1.4, f64::NAN] {
        let Err(err) = CompressibleEuler1d::new(6, dx, bad, 0.4, trunc()) else {
            panic!("gamma {bad} is not > 1 and must be refused");
        };
        assert!(
            format!("{err:?}").contains("gamma"),
            "the diagnostic must name gamma: {err:?}"
        );
    }
}

#[test]
fn a_non_positive_spacing_is_refused_and_names_it() {
    for bad in [0.0, -0.1, f64::NAN] {
        let Err(err) = CompressibleEuler1d::new(6, bad, 1.4, 0.4, trunc()) else {
            panic!("dx {bad} is not finite and positive and must be refused");
        };
        assert!(
            format!("{err:?}").contains("dx"),
            "the diagnostic must name dx: {err:?}"
        );
    }
}

#[test]
fn the_shipped_configuration_is_still_accepted() {
    // The envelope check must not refuse what the qtt_sod harness runs.
    assert!(CompressibleEuler1d::new(9, TAU / 512.0, 1.4, 0.4, trunc()).is_ok());
}

// --- One step against the flux form, and Sod against the exact Riemann solution ------------------

#[test]
fn one_step_is_the_lax_friedrichs_flux_update() {
    // Reference: the conservative form Uⁿ⁺¹ = Uⁿ − (Δt/Δx)(F̂ᵢ₊½ − F̂ᵢ₋½) with the interface flux
    // F̂ᵢ₊½ = ½(Fᵢ + Fᵢ₊₁) − ½·s·(Uᵢ₊₁ − Uᵢ), evaluated densely. t_final below the CFL step gives one step.
    let (l, dx, dt, gamma) = (4usize, 0.25f64, 0.01f64, 1.4f64);
    let n = 1usize << l;
    let (mut w, mut s_max) = (Vec::new(), 0.0f64);
    for k in 0..n {
        let x = k as f64;
        let (rho, u, p) = (
            1.0 + 0.3 * x.sin(),
            0.4 * (2.0 * x).cos(),
            1.0 + 0.2 * (3.0 * x).sin(),
        );
        s_max = s_max.max(u.abs() + (gamma * p / rho).sqrt());
        let e = p / (gamma - 1.0) + 0.5 * rho * u * u;
        w.push(([rho, rho * u, e], [rho * u, rho * u * u + p, (e + p) * u]));
    }
    let col = |c: usize| w.iter().map(|s| s.0[c]).collect::<Vec<_>>();
    let solver = CompressibleEuler1d::<f64>::new(l, dx, gamma, 0.9, trunc()).unwrap();
    let (r, m, e) = solver.run(&(col(0), col(1), col(2)), dt).unwrap();
    let face = |i: usize, c: usize| {
        let (a, b) = (&w[i % n], &w[(i + 1) % n]);
        0.5 * (a.1[c] + b.1[c]) - 0.5 * s_max * (b.0[c] - a.0[c])
    };
    for (c, got) in [r, m, e].iter().enumerate() {
        for i in 0..n {
            let want = w[i].0[c] - dt / dx * (face(i, c) - face(i + n - 1, c));
            assert!(
                (got[i] - want).abs() < 1e-9,
                "U{c}[{i}]: {} vs {want}",
                got[i]
            );
        }
    }
}

/// Exact density of Sod's problem, (1, 0, 1) | (0.125, 0, 0.1) at γ = 1.4, at the similarity
/// coordinate `s = x/t`, and the star pressure. The star pressure is where the velocity behind the left
/// rarefaction equals the velocity behind the right shock (Toro, "Riemann Solvers and Numerical Methods
/// for Fluid Dynamics"), found by bisection.
fn sod_exact(s: f64) -> (f64, f64, f64) {
    let (g, cl) = (1.4f64, 1.4f64.sqrt());
    let u_fan = |p: f64| 2.0 * cl / (g - 1.0) * (1.0 - p.powf((g - 1.0) / (2.0 * g)));
    let u_shock = |p: f64| (p - 0.1) * (2.0 / (0.125 * ((g + 1.0) * p + (g - 1.0) * 0.1))).sqrt();
    let (mut lo, mut hi) = (0.1f64, 1.0f64);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if u_fan(mid) > u_shock(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (p, u) = (lo, u_fan(lo));
    // Mass conservation across the shock: ρ*(S − u) = ρ_R·S, with ρ_R·S·u = p − p_R.
    let shock = (p - 0.1) / (0.125 * u);
    let rho = if s < -cl {
        1.0
    } else if s < u - cl * p.powf(1.0 / 7.0) {
        ((2.0 - (g - 1.0) * s / cl) / (g + 1.0)).powf(2.0 / (g - 1.0))
    } else if s < u {
        p.powf(1.0 / g)
    } else if s < shock {
        0.125 * shock / (shock - u)
    } else {
        0.125
    };
    (rho, p, u)
}

#[test]
fn sod_converges_to_the_exact_riemann_solution() {
    let t = 0.2;
    let (_, p_star, u_star) = sod_exact(0.0);
    let error = |l: usize| -> f64 {
        let n = 1usize << l;
        let dx = 2.0 / n as f64;
        let x = |i: usize| -1.0 + (i as f64 + 0.5) * dx;
        let init = |a: f64, b: f64| (0..n).map(|i| if x(i) < 0.0 { a } else { b }).collect();
        let tr = Truncation::by_tol(1e-8).unwrap();
        let solver = CompressibleEuler1d::<f64>::new(l, dx, 1.4, 0.8, tr).unwrap();
        let (r, m, e) = solver
            .run(&(init(1.0, 0.125), vec![0.0; n], init(2.5, 0.25)), t)
            .unwrap();
        if l == 8 {
            // The star state between the rarefaction and the contact, at x/t = 0.5.
            let k = (0..n).find(|&k| x(k) > 0.5 * t).unwrap();
            let p = ideal_gas_pressure(r[k], m[k], e[k], 1.4);
            assert!((p - p_star).abs() < 0.03, "p* {p} vs {p_star}");
            assert!(
                (m[k] / r[k] - u_star).abs() < 0.08,
                "u* {} vs {u_star}",
                m[k] / r[k]
            );
        }
        (0..n)
            .filter(|&i| x(i).abs() < 0.5)
            .map(|i| (r[i] - sod_exact(x(i) / t).0).abs() * dx)
            .sum()
    };
    let e: Vec<f64> = [6, 7, 8].into_iter().map(error).collect();
    // The waves are only a few smeared cells apart on these grids, so the observed L1 order is below its
    // limit and rises with resolution; a dense run of the same scheme passes one half from 512 cells on.
    let order = |k: usize| (e[k] / e[k + 1]).log2();
    assert!(order(0) > 0.3 && order(1) > order(0), "errors {e:?}");
    assert!(order(1) < 1.2, "errors {e:?}");
    assert!(e[2] < 0.025, "L1 density error {e:?}");
}

#[test]
fn run_rejects_an_end_time_that_is_not_finite_and_non_negative() {
    let solver = CompressibleEuler1d::<f64>::new(2, 0.25, 1.4, 0.4, trunc()).unwrap();
    let state = (vec![1.0; 4], vec![0.0; 4], vec![2.5; 4]);
    assert_eq!(solver.run(&state, 0.0).unwrap().0.len(), 4);
    for t in [f64::NAN, f64::INFINITY, -0.1] {
        let err = solver.run(&state, t).unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
            "{t}: {err:?}"
        );
    }
}

#[test]
fn run_reports_a_step_that_no_longer_advances_the_time() {
    // BFloat16 keeps eight significant bits. The CFL step is about 0.3 here, so the time stops advancing
    // once half its last place exceeds the step, long before t_final = 1000.
    let tr = Truncation::<BFloat16>::by_bond(4).unwrap();
    let f = |x: f64| BFloat16::from_f64(x).unwrap();
    let solver = CompressibleEuler1d::<BFloat16>::new(1, f(1.0), f(1.4), f(0.4), tr).unwrap();
    let state = (vec![f(1.0); 2], vec![f(0.0); 2], vec![f(2.5); 2]);
    let err = solver.run(&state, f(1000.0)).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)),
        "{err:?}"
    );
}

#[test]
fn run_never_returns_a_non_physical_state() {
    // Zero steps: the returned state is the initial one, here with p < 0 or ρ < 0 in one cell.
    let solver = CompressibleEuler1d::<f64>::new(2, 0.25, 1.4, 0.4, trunc()).unwrap();
    let (rho, e) = (vec![1.0; 4], vec![2.5; 4]);
    let mut bad = e.clone();
    bad[1] = -1.0;
    assert!(
        solver
            .run(&(rho.clone(), vec![0.0; 4], bad.clone()), 0.0)
            .is_err()
    );
    assert!(solver.run(&(bad, vec![0.0; 4], e), 0.0).is_err());
}
