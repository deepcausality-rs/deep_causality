/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B Stage 6 gates: the 3-D compressible Euler marcher (`CompressibleMarcher3d`) — free-stream
//! preservation, the `Marcher` seam, and boundedness beyond the explicit acoustic-diffusion limit. Grids
//! are kept small (`l = 3`, 8³) because the 3-D ADI inverse is the heaviest per-step operator.

use deep_causality_cfd::{
    BodyFittedCoordinate3d, CartesianIdentity, CartesianIdentity3d, CompressibleEuler1d,
    CompressibleMarcher2d, CompressibleMarcher3d, CompressibleMarcher3dFitted, EulerState3d,
    EulerStateTt3d, Marcher, dequantize_3d, quantize_3d,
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
    // A uniform state has zero flux divergence and a free-stream-exact implicit step, so it marches
    // unchanged in 3-D.
    let l = 3usize;
    let n = 1usize << (3 * l);
    let dx = 1.0 / (1usize << l) as f64;
    let (rho, u, v, w, p) = (1.2, 0.3, 0.1, 0.05, 0.8);
    let e = p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v + w * w);
    let state: EulerState3d<f64> = [
        vec![rho; n],
        vec![rho * u; n],
        vec![rho * v; n],
        vec![rho * w; n],
        vec![e; n],
    ];
    let marcher =
        CompressibleMarcher3d::<f64>::new((l, l, l), dx, GAMMA, 0.002, 1.3, tr()).unwrap();
    assert!((marcher.gamma() - GAMMA).abs() < 1e-15, "gamma getter");
    let (out, _) = marcher.run(&state, 4).unwrap();
    for &d in &out[0] {
        assert!((d - rho).abs() < 1e-9, "ρ drifted: {d}");
    }
    for &en in &out[4] {
        assert!((en - e).abs() < 1e-9, "ρE drifted: {en}");
    }
}

#[test]
fn marcher_trait_advance_matches_one_step_and_preserves_free_stream() {
    // Stage-6 / 5.1 analogue: `CompressibleMarcher3d` implements `Marcher`; `advance` is one IMEX step on
    // the tensor-train state, and a uniform state is a fixed point of it.
    let l = 3usize;
    let n = 1usize << (3 * l);
    let dx = 1.0 / (1usize << l) as f64;
    let q = |buf: Vec<f64>| {
        quantize_3d(
            &CausalTensor::new(buf, vec![1 << l, 1 << l, 1 << l]).unwrap(),
            &tr(),
        )
        .unwrap()
    };
    let (rho, u, v, w, p) = (1.0, 0.2, 0.1, 0.05, 0.7);
    let e = p / (GAMMA - 1.0) + 0.5 * rho * (u * u + v * v + w * w);
    let state: EulerStateTt3d<f64> = [
        q(vec![rho; n]),
        q(vec![rho * u; n]),
        q(vec![rho * v; n]),
        q(vec![rho * w; n]),
        q(vec![e; n]),
    ];
    let marcher =
        CompressibleMarcher3d::<f64>::new((l, l, l), dx, GAMMA, 0.001, 1.3, tr()).unwrap();
    let advanced = Marcher::advance(&marcher, &state, &()).unwrap();
    let stepped = marcher.step(&state).unwrap();
    let a0 = dequantize_3d(&advanced[0], l, l, l).unwrap();
    let s0 = dequantize_3d(&stepped[0], l, l, l).unwrap();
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
fn imex_marches_a_smooth_field_stably_in_3d() {
    // A smooth 3-D structure marches stably (density positive and finite) past the explicit acoustic-
    // diffusion limit — the implicit dissipation via the closed-form 3-D inverse carries the stiffness.
    let l = 3usize;
    let side = 1usize << l;
    let n = side * side * side;
    let dx = 1.0 / side as f64;
    let mut state: EulerState3d<f64> = [
        vec![0.0; n],
        vec![0.0; n],
        vec![0.0; n],
        vec![0.0; n],
        vec![0.0; n],
    ];
    for ix in 0..side {
        for iy in 0..side {
            for iz in 0..side {
                let x = ix as f64 / side as f64;
                let y = iy as f64 / side as f64;
                let z = iz as f64 / side as f64;
                let bump = 0.08 * (TAU * x).sin() * (TAU * y).sin() * (TAU * z).sin();
                let idx = (ix * side + iy) * side + iz;
                state[0][idx] = 1.0 + bump;
                state[4][idx] = (1.0 + bump) / (GAMMA - 1.0); // p = 1 + bump, u = v = w = 0
            }
        }
    }
    // s = ½·c·Δt/Δx ≈ ½·1.18·Δt·8 ≈ 4.7·Δt; Δt = 0.06 ⇒ s ≈ 0.28 (> the explicit 3-D limit).
    let marcher = CompressibleMarcher3d::<f64>::new((l, l, l), dx, GAMMA, 0.06, 1.2, tr()).unwrap();
    let (out, _peak) = marcher.run(&state, 10).unwrap();
    assert!(
        out[0].iter().all(|&d| d > 0.0 && d.is_finite()),
        "density must stay positive and finite under the 3-D march"
    );
    assert!(
        out[4].iter().all(|&en| en.is_finite()),
        "energy must stay finite"
    );
}

#[test]
fn new_rejects_non_positive_reference_speed() {
    let dx = 1.0 / 8.0;
    assert!(CompressibleMarcher3d::<f64>::new((3, 3, 3), dx, GAMMA, 0.001, 0.0, tr()).is_err());
    assert!(CompressibleMarcher3d::<f64>::new((3, 3, 3), dx, GAMMA, 0.001, -1.0, tr()).is_err());
}

#[test]
fn run_rejects_wrong_length_state() {
    let dx = 1.0 / 8.0;
    let marcher =
        CompressibleMarcher3d::<f64>::new((3, 3, 3), dx, GAMMA, 0.001, 1.3, tr()).unwrap();
    let bad: EulerState3d<f64> = [
        vec![1.0; 7],
        vec![0.0; 7],
        vec![0.0; 7],
        vec![0.0; 7],
        vec![1.0; 7],
    ];
    assert!(marcher.run(&bad, 1).is_err());
}

#[test]
fn run_rejects_non_positive_density() {
    // The pointwise 3-D flux/EOS enforces positivity: a negative-density cell must surface a
    // `PhysicalInvariantBroken` on the first flux evaluation.
    let l = 3usize;
    let n = 1usize << (3 * l);
    let dx = 1.0 / (1usize << l) as f64;
    let marcher =
        CompressibleMarcher3d::<f64>::new((l, l, l), dx, GAMMA, 0.001, 1.3, tr()).unwrap();
    let mut rho = vec![1.0; n];
    rho[9] = -0.4; // non-physical density
    let state: EulerState3d<f64> = [rho, vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![2.5; n]];
    let err = marcher.run(&state, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "non-positive density must break the positivity invariant: {err:?}"
    );
}

#[test]
fn non_positive_pressure_is_rejected() {
    // Item 12, 3-D: a cell with E < ½|m|²/ρ is refused at the shared pressure guard.
    let l = 3usize;
    let n = 1usize << (3 * l);
    let dx = 1.0 / (1usize << l) as f64;
    let marcher =
        CompressibleMarcher3d::<f64>::new((l, l, l), dx, GAMMA, 0.002, 1.3, tr()).unwrap();
    let mut state: EulerState3d<f64> = [
        vec![1.0; n],
        vec![0.0; n],
        vec![0.0; n],
        vec![0.0; n],
        vec![2.5; n],
    ];
    state[1][n / 2] = 2.0;
    state[4][n / 2] = 1.0;
    let err = marcher.run(&state, 1).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "a non-hyperbolic cell must be refused in 3-D: {err:?}"
    );
}

#[test]
fn one_step_solves_the_factored_system_on_an_unequal_lattice() {
    // (1 − β∂ₓ²)(1 − β∂ᵧ²)(1 − β∂_z²)Uⁿ⁺¹ = Uⁿ − Δt(∂ₓF + ∂ᵧG + ∂_zH), β = Δt·½·s_ref·Δx, with both sides
    // evaluated densely on 4 × 8 × 2 cells. The fitted marcher over the identity chart takes the same
    // step, and every component is conserved.
    let (lx, ly, lz) = (2usize, 3usize, 1usize);
    let dims = [4usize, 8, 2];
    let n = 64;
    let (dx, dt, s_ref) = (0.2f64, 0.01f64, 1.7f64);
    let mut state: EulerState3d<f64> = Default::default();
    let mut flux: [EulerState3d<f64>; 3] = Default::default();
    for idx in 0..n {
        let x = TAU * (idx / 16) as f64 / 4.0;
        let y = TAU * ((idx / 2) % 8) as f64 / 8.0;
        let z = (idx % 2) as f64;
        let rho = 1.0 + 0.2 * (x + y).sin() + 0.1 * z;
        let vel = [0.3 + 0.1 * y.sin(), -0.2 + 0.1 * x.cos(), 0.15 * z - 0.05];
        let p = 1.0 + 0.1 * (x - y).cos() - 0.05 * z;
        let e = p / (GAMMA - 1.0) + 0.5 * rho * vel.iter().map(|v| v * v).sum::<f64>();
        for (c, v) in [rho, rho * vel[0], rho * vel[1], rho * vel[2], e]
            .into_iter()
            .enumerate()
        {
            state[c].push(v);
        }
        for a in 0..3 {
            flux[a][0].push(rho * vel[a]);
            for b in 0..3 {
                flux[a][b + 1].push(rho * vel[a] * vel[b] + if a == b { p } else { 0.0 });
            }
            flux[a][4].push((e + p) * vel[a]);
        }
    }
    let marcher =
        CompressibleMarcher3d::<f64>::new((lx, ly, lz), dx, GAMMA, dt, s_ref, tr()).unwrap();
    let (out, _) = marcher.run(&state, 1).unwrap();
    let chart = CartesianIdentity3d::<f64>::new(lx, ly, lz, dx, dx, dx, tr()).unwrap();
    let fitted = CompressibleMarcher3dFitted::new(chart, dx, GAMMA, dt, s_ref, tr()).unwrap();
    let (out_fit, _) = fitted.run(&state, 1).unwrap();

    // The neighbours of a cell along one axis.
    let near = |idx: usize, axis: usize| {
        let stride = [16usize, 2, 1][axis];
        let here = (idx / stride) % dims[axis];
        let to = |k: usize| idx - here * stride + (k % dims[axis]) * stride;
        (to(here + 1), to(here + dims[axis] - 1))
    };
    let s = dt * 0.5 * s_ref / dx;
    for (name, got) in [("Cartesian", &out), ("fitted", &out_fit)] {
        for c in 0..5 {
            let mut lhs = got[c].clone();
            for axis in 0..3 {
                lhs = (0..n)
                    .map(|k| {
                        let (up, down) = near(k, axis);
                        lhs[k] - s * (lhs[up] + lhs[down] - 2.0 * lhs[k])
                    })
                    .collect();
            }
            for k in 0..n {
                let div: f64 = (0..3)
                    .map(|a| {
                        let (up, down) = near(k, a);
                        (flux[a][c][up] - flux[a][c][down]) / (2.0 * dx)
                    })
                    .sum();
                let rhs = state[c][k] - dt * div;
                assert!(
                    (lhs[k] - rhs).abs() < 1e-8,
                    "{name} U{c}[{k}]: {} vs {rhs}",
                    lhs[k]
                );
            }
            let sum = |v: &[f64]| v.iter().sum::<f64>();
            assert!(
                (sum(&got[c]) - sum(&state[c])).abs() < 1e-8,
                "{name} loses component {c}"
            );
        }
    }
}

#[test]
fn a_flow_along_any_axis_agrees_with_the_2d_marcher() {
    // The same 1-D flow along x, y or z of the cube and along x of the square: the axes the flow does not
    // vary along contribute nothing, so the marchers agree to round-off.
    let l = 2usize;
    let n = 1usize << l;
    let dx = 0.25;
    let (dt, s_ref) = (0.01, 1.6);
    let line: Vec<[f64; 3]> = (0..n)
        .map(|k| {
            let x = TAU * k as f64 / n as f64;
            let (rho, u, p) = (
                1.0 + 0.2 * x.sin(),
                0.3 + 0.1 * x.cos(),
                1.0 - 0.1 * x.sin(),
            );
            [rho, rho * u, p / (GAMMA - 1.0) + 0.5 * rho * u * u]
        })
        .collect();
    let chart = CartesianIdentity::<f64>::new(l, l, dx, dx, tr()).unwrap();
    let flat = CompressibleMarcher2d::new(chart, GAMMA, dt, s_ref, tr()).unwrap();
    let square = |c: usize| (0..n * n).map(|k| line[k / n][c]).collect::<Vec<_>>();
    let s2 = [square(0), square(1), vec![0.0; n * n], square(2)];
    let (o2, _) = flat.run(&s2, 3).unwrap();

    let cube = CompressibleMarcher3d::<f64>::new((l, l, l), dx, GAMMA, dt, s_ref, tr()).unwrap();
    for axis in 0..3 {
        let pos = |idx: usize| [idx / (n * n), (idx / n) % n, idx % n][axis];
        let fill = |c: usize| (0..n * n * n).map(|i| line[pos(i)][c]).collect::<Vec<_>>();
        let mut s3: EulerState3d<f64> = std::array::from_fn(|_| vec![0.0; n * n * n]);
        s3[0] = fill(0);
        s3[1 + axis] = fill(1);
        s3[4] = fill(2);
        let (o3, _) = cube.run(&s3, 3).unwrap();
        for i in 0..n * n * n {
            for (c3, c2) in [(0, 0), (1 + axis, 1), (4, 3)] {
                let (a, b) = (o3[c3][i], o2[c2][pos(i) * n]);
                assert!((a - b).abs() < 1e-9, "axis {axis} U{c3}[{i}]: {a} vs {b}");
            }
        }
    }
}

#[test]
fn both_3d_constructors_reject_gamma_and_dt_outside_their_range() {
    let new = |gamma, dt| {
        let chart = CartesianIdentity3d::<f64>::new(1, 1, 1, 0.5, 0.5, 0.5, tr()).unwrap();
        let a = CompressibleMarcher3d::<f64>::new((1, 1, 1), 0.5, gamma, dt, 1.3, tr());
        let b = CompressibleMarcher3dFitted::new(chart, 0.5, gamma, dt, 1.3, tr());
        assert_eq!(
            a.is_ok(),
            b.is_ok(),
            "the two marchers disagree on gamma = {gamma}, dt = {dt}"
        );
        a.map(|_| ()).and(b.map(|_| ()))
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
fn neither_3d_marcher_returns_a_non_physical_state() {
    // Zero steps: the returned state is the initial one, with p < 0 in one cell.
    let mut state: EulerState3d<f64> = std::array::from_fn(|_| vec![0.0; 8]);
    state[0] = vec![1.0; 8];
    state[4] = vec![2.5; 8];
    state[4][3] = -1.0;
    let chart = CartesianIdentity3d::<f64>::new(1, 1, 1, 0.5, 0.5, 0.5, tr()).unwrap();
    let cube = CompressibleMarcher3d::<f64>::new((1, 1, 1), 0.5, GAMMA, 0.01, 1.3, tr()).unwrap();
    let fitted = CompressibleMarcher3dFitted::new(chart, 0.5, GAMMA, 0.01, 1.3, tr()).unwrap();
    assert!(cube.run(&state, 0).is_err());
    assert!(fitted.run(&state, 0).is_err());
}

#[test]
fn every_marcher_refuses_a_state_whose_wave_speed_or_flux_overflows() {
    // Every state has a finite positive density and pressure p = (γ−1)(E − ½m²/ρ).
    let zero_steps = |gamma: f64, rho: f64, mom: f64, e: f64| -> [bool; 5] {
        let c = |v: f64| vec![v; 8];
        let one = CompressibleEuler1d::<f64>::new(3, 0.5, gamma, 0.5, tr()).unwrap();
        let flat = CartesianIdentity::<f64>::new(1, 2, 0.5, 0.5, tr()).unwrap();
        let two = CompressibleMarcher2d::new(flat, gamma, 0.01, 1.3, tr()).unwrap();
        let cube =
            CompressibleMarcher3d::<f64>::new((1, 1, 1), 0.5, gamma, 0.01, 1.3, tr()).unwrap();
        let chart = CartesianIdentity3d::<f64>::new(1, 1, 1, 0.5, 0.5, 0.5, tr()).unwrap();
        let fitted = CompressibleMarcher3dFitted::new(chart, 0.5, gamma, 0.01, 1.3, tr()).unwrap();
        let shell = BodyFittedCoordinate3d::<f64>::new(1, 1, 1, 2.0, 1.0, 0.4, 1.5, 0.0, 6.0, tr())
            .unwrap();
        let repin = CompressibleMarcher3dFitted::new(shell, 0.5, gamma, 0.01, 1.3, tr()).unwrap();
        let s3 = [c(rho), c(0.0), c(0.0), c(mom), c(e)];
        [
            one.run(&(c(rho), c(mom), c(e)), 0.0).is_ok(),
            two.run(&[c(rho), c(0.0), c(mom), c(e)], 0).is_ok(),
            cube.run(&s3, 0).is_ok(),
            fitted.run(&s3, 0).is_ok(),
            repin.run_repinned(&s3, 0, 0).is_ok(),
        ]
    };
    // u = 1e132, c = 7.5e132 and (E + p)·(u + c) = 1.2e278 are all finite.
    assert_eq!(zero_steps(1.4, 1e-120, 1e12, 1e145), [true; 5]);
    // c² = γ(γ−1)E/ρ = 1e312 overflows.
    assert_eq!(zero_steps(1e6, 1e-150, 0.0, 1e150), [false; 5]);
    // c = 3e151 is finite, the energy flux scale (E + p)·c = 1e158·3e151 is not.
    assert_eq!(zero_steps(1e5, 1e-140, 0.0, 1e153), [false; 5]);
}
