/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Resolution-6 / D10 gates for the closed-form constant-coefficient acoustic-core inverse
//! (`AcousticCoreInverse`): the inverse satisfies `A₀·A₀⁻¹ = I` to round-off at bounded, resolution-stable
//! bond, with no iterative solve, and is **free-stream-exact** (`A₀⁻¹·const = const`) — the property an
//! AMEn-per-step solve loses to its residual tolerance.

use deep_causality_algebra::ConjugateScalar;
use deep_causality_cfd::{
    AcousticCoreInverse, AcousticCoreInverse2d, AcousticCoreInverse3d, CfdScalar, dequantize,
    dequantize_2d, dequantize_3d, laplacian_2d, laplacian_3d, quantize, quantize_2d, quantize_3d,
    shift_minus, shift_plus,
};
use deep_causality_num::Float106;
use deep_causality_tensor::{
    CausalTensor, CausalTensorTrain, CausalTensorTrainOperator, TensorTrainOperator, Truncation,
};

const TAU: f64 = core::f64::consts::TAU;
/// Acoustic stiffness `s = β/Δx²` (the study's value; `> 1` ⇒ past the explicit acoustic CFL).
const S: f64 = 8.0;

fn tr() -> Truncation<f64> {
    Truncation::by_tol(1e-12).unwrap()
}

/// `A₀ = (1+2s)·I − s·(S₊ + S₋)`, the constant-coefficient acoustic core as an MPO.
fn build_a0(l: usize, s: f64) -> CausalTensorTrainOperator<f64> {
    let id = CausalTensorTrainOperator::<f64>::identity(&vec![2usize; l]);
    let off = shift_plus::<f64>(l)
        .unwrap()
        .add(&shift_minus::<f64>(l).unwrap())
        .unwrap()
        .scale(-s);
    id.scale(1.0 + 2.0 * s).add(&off).unwrap()
}

/// Solve `A₀ x = b` for a smooth `b` via the closed-form inverse; return `(‖A₀x − b‖/‖b‖, x.max_bond)`.
fn inverse_residual(l: usize, s: f64) -> (f64, usize) {
    let n = 1usize << l;
    let b_dense: Vec<f64> = (0..n)
        .map(|i| {
            let x = i as f64 / n as f64;
            (TAU * x).sin() + 0.5 * (2.0 * TAU * x).cos()
        })
        .collect();
    let b = quantize(&CausalTensor::new(b_dense.clone(), vec![n]).unwrap(), &tr()).unwrap();

    let inv = AcousticCoreInverse::new_1d(l, s, tr()).unwrap();
    let x = inv.apply(&b).unwrap();

    let ax = build_a0(l, s).apply(&x, &tr()).unwrap();
    let ax_dense = dequantize(&ax).unwrap();
    let num: f64 = ax_dense
        .as_slice()
        .iter()
        .zip(&b_dense)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        .sqrt();
    let den: f64 = b_dense.iter().map(|v| v * v).sum::<f64>().sqrt();
    (num / (den + 1e-300), x.max_bond())
}

#[test]
fn closed_form_inverse_solves_to_roundoff_and_is_resolution_stable() {
    // Gate 1: A₀ A₀⁻¹ = I to round-off, at bounded bond, flat across resolution (L=8 vs L=10) — the
    // standard constant-coefficient QTT-inverse result, here built in closed form (no AMEn).
    let (res8, bond8) = inverse_residual(8, S);
    let (res10, bond10) = inverse_residual(10, S);
    assert!(res8 < 1e-9, "L=8 residual {res8:.2e} not at round-off");
    assert!(res10 < 1e-9, "L=10 residual {res10:.2e} not at round-off");
    assert!(bond8 <= 16, "L=8 inverse bond {bond8} not low-rank");
    assert!(bond10 <= 16, "L=10 inverse bond {bond10} not low-rank");
    assert!(
        bond10 <= bond8 + 4,
        "inverse bond not resolution-stable (L8={bond8}, L10={bond10})"
    );
}

#[test]
fn inverse_is_free_stream_exact() {
    // A₀·const = const (the off-diagonal −s·(S₊+S₋) cancels the +2s on the diagonal), so A₀⁻¹·const = const
    // to round-off. This is the property the AMEn-per-step swap broke (lost to the solve tolerance).
    let l = 7usize;
    let n = 1usize << l;
    let c = 2.75;
    let b = quantize(&CausalTensor::new(vec![c; n], vec![n]).unwrap(), &tr()).unwrap();
    let inv = AcousticCoreInverse::new_1d(l, S, tr()).unwrap();
    let x = dequantize(&inv.apply(&b).unwrap()).unwrap();
    for &v in x.as_slice() {
        assert!((v - c).abs() < 1e-10, "free-stream drifted: {v} vs {c}");
    }
}

#[test]
fn rho_matches_the_analytic_contracting_root() {
    // The contracting root of 8ρ² − 17ρ + 8 = 0 (s = 8) is (17 − √33)/16 ≈ 0.7034.
    let inv = AcousticCoreInverse::new_1d(6, S, tr()).unwrap();
    let expected = (17.0 - 33.0f64.sqrt()) / 16.0;
    assert!((inv.rho() - expected).abs() < 1e-12, "rho = {}", inv.rho());
    assert!(inv.rho() > 0.0 && inv.rho() < 1.0, "rho out of (0,1)");
}

#[test]
fn inverse_works_at_small_stiffness() {
    // As s → 0, A₀ → I and the inverse → I (ρ → 0); the solve must still hit round-off.
    let (res, _bond) = inverse_residual(6, 0.05);
    assert!(res < 1e-9, "small-stiffness residual {res:.2e}");
}

#[test]
fn new_1d_rejects_zero_modes() {
    assert!(AcousticCoreInverse::<f64>::new_1d(0, S, tr()).is_err());
}

#[test]
fn rejects_non_positive_or_non_finite_stiffness() {
    assert!(AcousticCoreInverse::<f64>::new_1d(5, 0.0, tr()).is_err());
    assert!(AcousticCoreInverse::<f64>::new_1d(5, -1.0, tr()).is_err());
    assert!(AcousticCoreInverse::<f64>::new_1d(5, f64::NAN, tr()).is_err());
}

/// `A₀ = I − β·∇²` on a `2^lx × 2^ly` grid (cells `dx = dy = h`), as an MPO.
fn build_a0_2d(lx: usize, ly: usize, h: f64, beta: f64) -> CausalTensorTrainOperator<f64> {
    let id = CausalTensorTrainOperator::<f64>::identity(&vec![2usize; lx + ly]);
    let lap = laplacian_2d::<f64>(lx, ly, h, h, &tr()).unwrap();
    id.add(&lap.scale(-beta)).unwrap()
}

#[test]
fn adi_inverse_is_free_stream_exact() {
    // The ADI split (I−β∂ₓ²)⁻¹(I−β∂ᵧ²)⁻¹ maps a uniform field to itself exactly (each 1-D factor does),
    // independent of the O(β²) cross-term splitting error — the property the marcher relies on.
    let (lx, ly) = (4usize, 4usize);
    let n = (1usize << lx) * (1usize << ly);
    let h = 1.0 / (1usize << lx) as f64;
    let c = 1.7;
    let b = quantize_2d(
        &CausalTensor::new(vec![c; n], vec![1 << lx, 1 << ly]).unwrap(),
        &tr(),
    )
    .unwrap();
    let inv = AcousticCoreInverse2d::new(lx, ly, h, h, 0.5 * h * h, tr()).unwrap();
    let x = dequantize_2d(&inv.apply(&b).unwrap(), lx, ly).unwrap();
    for &v in x.as_slice() {
        // Roundoff-exact: the drift is pure floating-point accumulation through the 2·(lx+ly) rounding
        // steps of the ADI composition, not a tolerance-bearing solver residual.
        assert!((v - c).abs() < 1e-8, "2-D free-stream drifted: {v} vs {c}");
    }
}

#[test]
fn adi_inverse_approximates_the_2d_solve() {
    // For a smooth field at a modest per-axis stiffness, the ADI inverse is an accurate approximate
    // solve: ‖A₀·(A₀⁻¹b) − b‖/‖b‖ is at the O(β²) splitting error, and the inverse stays low-rank.
    let (lx, ly) = (5usize, 5usize);
    let (nx, ny) = (1usize << lx, 1usize << ly);
    let h = 1.0 / nx as f64;
    let beta = 0.5 * h * h; // per-axis stiffness s = 0.5
    let mut b_dense = vec![0.0f64; nx * ny];
    for ix in 0..nx {
        for iy in 0..ny {
            let x = ix as f64 / nx as f64;
            let y = iy as f64 / ny as f64;
            b_dense[ix * ny + iy] = (TAU * x).sin() * (TAU * y).cos() + 0.3;
        }
    }
    let b = quantize_2d(
        &CausalTensor::new(b_dense.clone(), vec![nx, ny]).unwrap(),
        &tr(),
    )
    .unwrap();
    let inv = AcousticCoreInverse2d::new(lx, ly, h, h, beta, tr()).unwrap();
    let x: CausalTensorTrain<f64> = inv.apply(&b).unwrap();
    let ax = build_a0_2d(lx, ly, h, beta).apply(&x, &tr()).unwrap();
    let ax_dense = dequantize_2d(&ax, lx, ly).unwrap();
    let num: f64 = ax_dense
        .as_slice()
        .iter()
        .zip(&b_dense)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        .sqrt();
    let den: f64 = b_dense.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(num / den < 1e-2, "ADI residual {:.2e} too large", num / den);
    assert!(
        x.max_bond() <= 24,
        "2-D inverse bond {} not low-rank",
        x.max_bond()
    );
}

#[test]
fn adi_inverse_rejects_zero_modes() {
    assert!(AcousticCoreInverse2d::<f64>::new(0, 3, 0.1, 0.1, 0.01, tr()).is_err());
    assert!(AcousticCoreInverse2d::<f64>::new(3, 0, 0.1, 0.1, 0.01, tr()).is_err());
}

#[test]
fn adi_3d_inverse_is_free_stream_exact() {
    // The 3-D ADI split maps a uniform field to itself (each 1-D factor does), to round-off.
    let (lx, ly, lz) = (3usize, 3usize, 3usize);
    let (nx, ny, nz) = (1 << lx, 1 << ly, 1 << lz);
    let h = 1.0 / nx as f64;
    let c = 0.9;
    let b = quantize_3d(
        &CausalTensor::new(vec![c; nx * ny * nz], vec![nx, ny, nz]).unwrap(),
        &tr(),
    )
    .unwrap();
    let inv = AcousticCoreInverse3d::new((lx, ly, lz), (h, h, h), 0.5 * h * h, tr()).unwrap();
    let x = dequantize_3d(&inv.apply(&b).unwrap(), lx, ly, lz).unwrap();
    for &v in x.as_slice() {
        assert!((v - c).abs() < 1e-8, "3-D free-stream drifted: {v} vs {c}");
    }
}

#[test]
fn adi_3d_inverse_approximates_the_solve() {
    // A smooth 3-D field at modest stiffness: ‖A₀·(A₀⁻¹b) − b‖/‖b‖ at the O(β²) splitting error, low-rank.
    let (lx, ly, lz) = (4usize, 4usize, 4usize);
    let (nx, ny, nz) = (1 << lx, 1 << ly, 1 << lz);
    let h = 1.0 / nx as f64;
    let beta = 0.5 * h * h;
    let mut b_dense = vec![0.0f64; nx * ny * nz];
    for ix in 0..nx {
        for iy in 0..ny {
            for iz in 0..nz {
                let x = ix as f64 / nx as f64;
                let y = iy as f64 / ny as f64;
                let z = iz as f64 / nz as f64;
                b_dense[(ix * ny + iy) * nz + iz] =
                    (TAU * x).sin() * (TAU * y).cos() * (TAU * z).cos() + 0.4;
            }
        }
    }
    let b = quantize_3d(
        &CausalTensor::new(b_dense.clone(), vec![nx, ny, nz]).unwrap(),
        &tr(),
    )
    .unwrap();
    let inv = AcousticCoreInverse3d::new((lx, ly, lz), (h, h, h), beta, tr()).unwrap();
    let x = inv.apply(&b).unwrap();
    let id = CausalTensorTrainOperator::<f64>::identity(&vec![2usize; lx + ly + lz]);
    let lap = laplacian_3d::<f64>(lx, ly, lz, h, h, h, &tr()).unwrap();
    let a0 = id.add(&lap.scale(-beta)).unwrap();
    let ax = dequantize_3d(&a0.apply(&x, &tr()).unwrap(), lx, ly, lz).unwrap();
    let num: f64 = ax
        .as_slice()
        .iter()
        .zip(&b_dense)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        .sqrt();
    let den: f64 = b_dense.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(
        num / den < 2e-2,
        "3-D ADI residual {:.2e} too large",
        num / den
    );
    assert!(
        x.max_bond() <= 32,
        "3-D inverse bond {} not low-rank",
        x.max_bond()
    );
}

#[test]
fn adi_3d_inverse_rejects_zero_modes() {
    assert!(AcousticCoreInverse3d::<f64>::new((0, 2, 2), (0.1, 0.1, 0.1), 0.01, tr()).is_err());
    assert!(AcousticCoreInverse3d::<f64>::new((2, 0, 2), (0.1, 0.1, 0.1), 0.01, tr()).is_err());
    assert!(AcousticCoreInverse3d::<f64>::new((2, 2, 0), (0.1, 0.1, 0.1), 0.01, tr()).is_err());
}

#[test]
fn from_shift_pows_rejects_non_positive_or_non_finite_stiffness() {
    // The `from_shift_pows` entry point has its own s-validation guard (independent of `new_1d`).
    let sp = vec![shift_plus::<f64>(4).unwrap()];
    let sm = vec![shift_minus::<f64>(4).unwrap()];
    assert!(
        AcousticCoreInverse::from_shift_pows(0.0, sp.clone(), sm.clone(), tr()).is_err(),
        "zero stiffness must be rejected"
    );
    assert!(
        AcousticCoreInverse::from_shift_pows(-2.0, sp.clone(), sm.clone(), tr()).is_err(),
        "negative stiffness must be rejected"
    );
    assert!(
        AcousticCoreInverse::from_shift_pows(f64::INFINITY, sp, sm, tr()).is_err(),
        "non-finite stiffness must be rejected"
    );
}

#[test]
fn from_shift_pows_rejects_empty_or_mismatched() {
    let sp = vec![shift_plus::<f64>(4).unwrap()];
    let empty: Vec<CausalTensorTrainOperator<f64>> = vec![];
    assert!(AcousticCoreInverse::from_shift_pows(S, empty.clone(), empty, tr()).is_err());
    let sm = vec![
        shift_minus::<f64>(4).unwrap(),
        shift_minus::<f64>(4).unwrap(),
    ];
    assert!(AcousticCoreInverse::from_shift_pows(S, sp, sm, tr()).is_err());
}

/// On a periodic grid the core `A₀ = I − s·δ²` has the eigenvectors `cos(2πmk/N)` with the eigenvalues
/// `1 + 4s·sin²(πm/N)`, so the inverse divides each of them by its eigenvalue. Checks that on a sum of
/// all of them, over stiffness from far below to far above one and from the two-point grid up.
fn inverse_divides_by_the_fourier_eigenvalue<R>(stiffness: &[f64], tol_factor: f64)
where
    R: CfdScalar + ConjugateScalar<Real = R>,
{
    let f = |x: f64| R::from_f64(x).unwrap();
    let full = Truncation::<R>::by_bond(4096).unwrap();
    for l in [1usize, 2, 5] {
        let n = 1usize << l;
        for &s in stiffness {
            let sum = |eig: &dyn Fn(f64) -> f64| -> Vec<R> {
                (0..n)
                    .map(|k| {
                        f((0..=n / 2)
                            .map(|m| {
                                let w = 1.0 / (1.0 + m as f64);
                                w * (TAU * (m * k) as f64 / n as f64).cos()
                                    / eig(TAU * m as f64 / (2.0 * n as f64))
                            })
                            .sum())
                    })
                    .collect()
            };
            let b = CausalTensor::new(sum(&|_| 1.0), vec![n]).unwrap();
            let want = sum(&|h| 1.0 + 4.0 * s * h.sin().powi(2));
            let inv = AcousticCoreInverse::<R>::new_1d(l, f(s), full).unwrap();
            let x = dequantize(&inv.apply(&quantize(&b, &full).unwrap()).unwrap()).unwrap();
            for (k, (&got, &w)) in x.as_slice().iter().zip(&want).enumerate() {
                assert!(
                    (got - w).abs() <= f(tol_factor) * R::epsilon(),
                    "l={l} s={s} k={k}: {got} vs {w}"
                );
            }
        }
    }
}

#[test]
fn inverse_divides_by_the_fourier_eigenvalue_at_every_stiffness() {
    // At s = 1e-10 (f64) and s = 1e-5 (f32) the textbook root (1 + 2s − √(1+4s))/(2s) cancels.
    inverse_divides_by_the_fourier_eigenvalue::<f64>(&[1e-10, 1e-4, 0.3, 8.0, 1e4], 2000.0);
    inverse_divides_by_the_fourier_eigenvalue::<f32>(&[1e-5, 1e-2, 0.3, 8.0, 1e3], 2000.0);
    // The reference is evaluated in f64, so the tolerance is the f64 round-off in units of ε(Float106).
    let f64_roundoff = 1e-13 / f64::from(Float106::EPSILON);
    inverse_divides_by_the_fourier_eigenvalue::<Float106>(&[1e-10, 0.3, 8.0], f64_roundoff);
}

#[test]
fn an_overflowing_stiffness_is_rejected() {
    assert!(AcousticCoreInverse::<f64>::new_1d(3, 1e308, tr()).is_err());
}

#[test]
fn adi_inverses_divide_by_the_product_of_the_axis_eigenvalues() {
    // On cos(ax)·cos(by)·cos(cz) each 1-D factor divides by its own 1 + 4(β/Δ²)·sin²(θ/2). All extents,
    // all spacings and all wavenumbers differ, so a swapped axis, extent or spacing shows.
    let (lx, ly, lz) = (2usize, 4usize, 3usize);
    let (nx, ny, nz) = (1usize << lx, 1usize << ly, 1usize << lz);
    let (dx, dy, dz, beta) = (0.5f64, 0.2, 0.3, 0.1);
    let mode = |m: usize, i: usize, n: usize| (TAU * (m * i) as f64 / n as f64).cos();
    let eig = |m: usize, n: usize, d: f64| {
        1.0 + 4.0 * beta / (d * d) * (TAU * m as f64 / (2.0 * n as f64)).sin().powi(2)
    };

    let mut b2 = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            b2.push(mode(1, i, nx) * mode(3, j, ny));
        }
    }
    let inv = AcousticCoreInverse2d::new(lx, ly, dx, dy, beta, tr()).unwrap();
    let q = quantize_2d(&CausalTensor::new(b2.clone(), vec![nx, ny]).unwrap(), &tr()).unwrap();
    let x = dequantize_2d(&inv.apply(&q).unwrap(), lx, ly).unwrap();
    let gain = eig(1, nx, dx) * eig(3, ny, dy);
    for (got, b) in x.as_slice().iter().zip(&b2) {
        assert!((got - b / gain).abs() < 1e-10, "2-D: {got} vs {}", b / gain);
    }

    let mut b3 = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                b3.push(mode(1, i, nx) * mode(3, j, ny) * mode(2, k, nz));
            }
        }
    }
    let inv = AcousticCoreInverse3d::new((lx, ly, lz), (dx, dy, dz), beta, tr()).unwrap();
    let q = quantize_3d(
        &CausalTensor::new(b3.clone(), vec![nx, ny, nz]).unwrap(),
        &tr(),
    )
    .unwrap();
    let x = dequantize_3d(&inv.apply(&q).unwrap(), lx, ly, lz).unwrap();
    let gain = gain * eig(2, nz, dz);
    for (got, b) in x.as_slice().iter().zip(&b3) {
        assert!((got - b / gain).abs() < 1e-10, "3-D: {got} vs {}", b / gain);
    }
}

#[test]
fn adi_inverses_reject_a_negative_or_non_finite_cell_size() {
    // β/Δ² is positive for Δ < 0, so the sign has to be refused before it is squared away.
    for bad in [-0.1, 0.0, f64::NAN, f64::INFINITY] {
        for axis in 0..3 {
            let mut c = [0.1; 3];
            c[axis] = bad;
            let cells = (c[0], c[1], c[2]);
            assert!(
                AcousticCoreInverse3d::<f64>::new((2, 2, 2), cells, 0.01, tr()).is_err(),
                "3-D {c:?}"
            );
            if axis < 2 {
                assert!(
                    AcousticCoreInverse2d::<f64>::new(2, 2, c[0], c[1], 0.01, tr()).is_err(),
                    "2-D {c:?}"
                );
            }
        }
    }
}

#[test]
fn a_stiffness_whose_contracting_root_rounds_to_one_is_rejected() {
    // 1 − ρ ≈ 1/√s: it is 1e-15 at s = 1e30, and below half the f64 spacing at 1 for s = 1e34.
    let inv = AcousticCoreInverse::<f64>::new_1d(3, 1e30, tr()).unwrap();
    assert!(inv.rho() < 1.0);
    for s in [1e34, 1e300] {
        assert!(
            AcousticCoreInverse::<f64>::new_1d(3, s, tr()).is_err(),
            "s = {s}"
        );
    }
    assert!(AcousticCoreInverse2d::<f64>::new(2, 2, 1.0, 1.0, 1e34, tr()).is_err());
    assert!(AcousticCoreInverse3d::<f64>::new((2, 2, 2), (1.0, 1.0, 1.0), 1e34, tr()).is_err());
}
