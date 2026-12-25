/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_cfd::{QttProjector2d, dequantize_2d, quantize_2d};
use deep_causality_tensor::{CausalTensor, CausalTensorTrain, Truncation};

const TAU: f64 = core::f64::consts::TAU;
const N: usize = 16;
const L: usize = 4;

fn full() -> Truncation<f64> {
    Truncation::by_bond(4096).unwrap()
}

fn vel(f: impl Fn(f64, f64) -> f64) -> CausalTensorTrain<f64> {
    let dx = TAU / N as f64;
    let mut data = vec![0.0; N * N];
    for i in 0..N {
        for j in 0..N {
            data[i * N + j] = f(i as f64 * dx, j as f64 * dx);
        }
    }
    quantize_2d(&CausalTensor::new(data, vec![N, N]).unwrap(), &full()).unwrap()
}

fn proj() -> QttProjector2d<f64> {
    let dx = TAU / N as f64;
    QttProjector2d::new(L, L, dx, dx, full()).unwrap()
}

fn max_abs_div(
    p: &QttProjector2d<f64>,
    u: &CausalTensorTrain<f64>,
    v: &CausalTensorTrain<f64>,
) -> f64 {
    let d = p.divergence(u, v).unwrap();
    dequantize_2d(&d, L, L)
        .unwrap()
        .as_slice()
        .iter()
        .map(|x| x.abs())
        .fold(0.0, f64::max)
}

#[test]
fn projection_removes_divergence() {
    let p = proj();
    // An arbitrary (non-solenoidal) smooth field, frequencies well below Nyquist.
    let u = vel(|x, y| x.sin() * (2.0 * y).cos());
    let v = vel(|x, y| (3.0 * x).cos() * y.sin());
    let div0 = max_abs_div(&p, &u, &v);
    let (un, vn) = p.project(&u, &v).unwrap();
    let div1 = max_abs_div(&p, &un, &vn);
    assert!(div1 <= 1e-8, "divergence not removed: {div0} -> {div1}");
    assert!(div1 < div0, "projection did nothing: {div0} -> {div1}");
}

#[test]
fn projection_is_idempotent() {
    let p = proj();
    let u = vel(|x, y| x.sin() + y.cos());
    let v = vel(|x, _y| (2.0 * x).cos());
    let (u1, v1) = p.project(&u, &v).unwrap();
    let (u2, v2) = p.project(&u1, &v1).unwrap();
    let cmp = |a: &CausalTensorTrain<f64>, b: &CausalTensorTrain<f64>| {
        let (da, db) = (
            dequantize_2d(a, L, L).unwrap(),
            dequantize_2d(b, L, L).unwrap(),
        );
        for (x, y) in da.as_slice().iter().zip(db.as_slice()) {
            assert!(
                (x - y).abs() <= 1e-8,
                "projection not idempotent: {x} vs {y}"
            );
        }
    };
    cmp(&u1, &u2);
    cmp(&v1, &v2);
}

#[test]
fn new_rejects_zero_modes() {
    // The projector assembles gradient operators; a zero-mode axis propagates the shift-build guard.
    let dx = TAU / N as f64;
    assert!(QttProjector2d::<f64>::new(0, L, dx, dx, full()).is_err());
    assert!(QttProjector2d::<f64>::new(L, 0, dx, dx, full()).is_err());
}

#[test]
fn solve_poisson_zeroes_the_mean_of_the_solution() {
    // The spectral solve pins the null (k=0) mode to zero, so the returned pressure has zero mean.
    let p = proj();
    let rhs = vel(|x, y| x.sin() * y.cos()); // a mean-zero smooth RHS
    let sol = p.solve_poisson(&rhs).unwrap();
    let dense = dequantize_2d(&sol, L, L).unwrap();
    let mean: f64 = dense.as_slice().iter().sum::<f64>() / (N * N) as f64;
    assert!(mean.abs() <= 1e-8, "solution mean not zeroed: {mean}");
    for v in dense.as_slice() {
        assert!(v.is_finite(), "non-finite pressure");
    }
}

/// Samples `f(θx, θy)` on the grid `2^lx × 2^ly`, with `θ` the grid phase `2πi/N` of each axis.
fn phase_field(lx: usize, ly: usize, f: impl Fn(f64, f64) -> f64) -> CausalTensorTrain<f64> {
    let (nx, ny) = (1usize << lx, 1usize << ly);
    let mut data = Vec::with_capacity(nx * ny);
    for i in 0..nx {
        for j in 0..ny {
            data.push(f(TAU * i as f64 / nx as f64, TAU * j as f64 / ny as f64));
        }
    }
    quantize_2d(&CausalTensor::new(data, vec![nx, ny]).unwrap(), &full()).unwrap()
}

fn assert_trains_equal(
    got: &CausalTensorTrain<f64>,
    want: &CausalTensorTrain<f64>,
    l: (usize, usize),
) {
    let (g, w) = (
        dequantize_2d(got, l.0, l.1).unwrap(),
        dequantize_2d(want, l.0, l.1).unwrap(),
    );
    for (k, (a, b)) in g.as_slice().iter().zip(w.as_slice()).enumerate() {
        assert!((a - b).abs() < 1e-10, "cell {k}: {a} vs {b}");
    }
}

#[test]
fn projection_matches_the_fourier_leray_projector_on_an_unequal_grid() {
    // The centered difference turns the wavenumber m into κ = sin(2πm/N)/Δ, and the Leray projector on a
    // single mode is û − κ(κ·û)/|κ|². For the modes (1, 2) on u and (1, −2) on v:
    //   u = sin(x+2y)·κy²/|κ|² + cos(x−2y)·κxκy/|κ|²,  v = −sin(x+2y)·κxκy/|κ|² + cos(x−2y)·κx²/|κ|².
    let (lx, ly, dx, dy) = (3usize, 4usize, 0.5f64, 0.2f64);
    let p = QttProjector2d::new(lx, ly, dx, dy, full()).unwrap();
    let u = phase_field(lx, ly, |x, y| (x + 2.0 * y).sin());
    let v = phase_field(lx, ly, |x, y| (x - 2.0 * y).cos());
    let (kx, ky) = ((TAU / 8.0).sin() / dx, (2.0 * TAU / 16.0).sin() / dy);
    let k2 = kx * kx + ky * ky;
    let want_u = phase_field(lx, ly, |x, y| {
        ((x + 2.0 * y).sin() * ky * ky + (x - 2.0 * y).cos() * kx * ky) / k2
    });
    let want_v = phase_field(lx, ly, |x, y| {
        ((x - 2.0 * y).cos() * kx * kx - (x + 2.0 * y).sin() * kx * ky) / k2
    });
    let (un, vn) = p.project(&u, &v).unwrap();
    assert_trains_equal(&un, &want_u, (lx, ly));
    assert_trains_equal(&vn, &want_v, (lx, ly));

    // The Poisson solve divides by −|κ|², and the divergence is κ·û with the phase of the derivative.
    let sol = p.solve_poisson(&u).unwrap();
    assert_trains_equal(
        &sol,
        &phase_field(lx, ly, |x, y| -(x + 2.0 * y).sin() / k2),
        (lx, ly),
    );
    let div = p.divergence(&u, &v).unwrap();
    let want = phase_field(lx, ly, |x, y| {
        kx * (x + 2.0 * y).cos() + ky * (x - 2.0 * y).sin()
    });
    assert_trains_equal(&div, &want, (lx, ly));
}

#[test]
fn the_four_singular_modes_get_no_pressure_and_pass_through_unchanged() {
    // sin(2πm/N) vanishes at m = 0 and m = N/2, so the mean and the checkerboards are invisible to the
    // divergence. cos(4x) alternates in sign on the 8-point axis, cos(8y) on the 16-point axis.
    let (lx, ly) = (3usize, 4usize);
    let p = QttProjector2d::new(lx, ly, 0.5, 0.2, full()).unwrap();
    let zero = phase_field(lx, ly, |_, _| 0.0);
    for (mx, my) in [(0.0, 0.0), (4.0, 0.0), (0.0, 8.0), (4.0, 8.0)] {
        let mode = phase_field(lx, ly, |x, y| (mx * x).cos() * (my * y).cos());
        assert_trains_equal(&p.solve_poisson(&mode).unwrap(), &zero, (lx, ly));
        let (u, v) = p.project(&mode, &mode).unwrap();
        assert_trains_equal(&u, &mode, (lx, ly));
        assert_trains_equal(&v, &mode, (lx, ly));
    }
}

#[test]
fn new_rejects_a_non_positive_spacing() {
    for bad in [0.0, -0.1, f64::NAN] {
        assert!(QttProjector2d::<f64>::new(3, 3, bad, 0.1, full()).is_err());
        assert!(QttProjector2d::<f64>::new(3, 3, 0.1, bad, full()).is_err());
    }
}

#[test]
fn new_rejects_a_spacing_whose_square_is_out_of_range() {
    // The gradient 1/(2·dx) is representable, the Poisson eigenvalue 1/dx² is not.
    for bad in [1e155, 1e-163] {
        assert!(QttProjector2d::<f64>::new(2, 2, bad, 1.0, full()).is_err());
        assert!(QttProjector2d::<f64>::new(2, 2, 1.0, bad, full()).is_err());
    }
}
