/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Stage-4 complex kernels: the conjugate-aware SVD and QR over `Complex<f64>` — the genuine
//! Hermitian SVD (unitary `U`/`V`, real singular values, `U·diag(S)·Vᴴ = A`) and the complex
//! Householder QR (unitary `Q`, `Q·R = A`).

use deep_causality_algebra::ConjugateScalar;
use deep_causality_num::Zero;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{CausalTensor, Truncation};

type C = Complex<f64>;

fn c(re: f64, im: f64) -> C {
    Complex::new(re, im)
}

/// Modulus of a complex number.
fn cabs(z: C) -> f64 {
    z.modulus()
}

/// Rounding tolerance for order-one entries.
const TOL: f64 = 1e-13;

#[test]
fn test_complex_svd_reconstruction_unitarity_real_singular_values() {
    let (m, n) = (4usize, 3usize);
    let data: Vec<C> = (0..m * n)
        .map(|i| c((i as f64 * 0.7).sin() + 0.3, (i as f64 * 0.4).cos() - 0.2))
        .collect();
    let a = CausalTensor::new(data.clone(), vec![m, n]).unwrap();

    let trunc = Truncation::<f64>::by_bond(64).unwrap();
    let (u, s, vt) = a.svd_truncated(&trunc).unwrap();
    let k = s.shape()[0];
    let (ud, sv, vd) = (u.as_slice(), s.as_slice(), vt.as_slice());

    // Singular values are real, non-negative, and non-increasing.
    for w in sv.windows(2) {
        assert!(w[0] >= w[1] - 1e-12, "singular values not sorted");
    }
    for &x in sv {
        assert!(x >= -1e-12, "negative singular value");
    }

    // Reconstruction: U · diag(S) · Vᴴ ≈ A (S real, U/Vt complex).
    for row in 0..m {
        for col in 0..n {
            let mut acc = C::zero();
            for t in 0..k {
                acc += ud[row * k + t] * c(sv[t], 0.0) * vd[t * n + col];
            }
            assert!(cabs(acc - data[row * n + col]) <= TOL, "reconstruction off");
        }
    }

    // U has orthonormal columns under the Hermitian inner product: Uᴴ U = I.
    let uk = u.shape()[1];
    for a_ in 0..uk {
        for b_ in 0..uk {
            let mut acc = C::zero();
            for i in 0..m {
                acc += ud[i * uk + a_].conjugate() * ud[i * uk + b_];
            }
            let expect = if a_ == b_ { 1.0 } else { 0.0 };
            assert!(cabs(acc - c(expect, 0.0)) <= TOL, "U not unitary");
        }
    }
}

#[test]
fn test_complex_qr_unitary_and_reconstruction() {
    let (m, n) = (4usize, 3usize);
    let data: Vec<C> = (0..m * n)
        .map(|i| c((i as f64 * 0.5).cos() + 0.4, (i as f64 * 0.9).sin() - 0.3))
        .collect();
    let a = CausalTensor::new(data.clone(), vec![m, n]).unwrap();

    let (q, r) = a.qr().unwrap();
    let k = q.shape()[1];
    let (qd, rd) = (q.as_slice(), r.as_slice());

    // Q has orthonormal columns: Qᴴ Q = I.
    for a_ in 0..k {
        for b_ in 0..k {
            let mut acc = C::zero();
            for i in 0..m {
                acc += qd[i * k + a_].conjugate() * qd[i * k + b_];
            }
            let expect = if a_ == b_ { 1.0 } else { 0.0 };
            assert!(cabs(acc - c(expect, 0.0)) <= TOL, "Q not unitary");
        }
    }

    // Q · R ≈ A.
    for row in 0..m {
        for col in 0..n {
            let mut acc = C::zero();
            for t in 0..k {
                acc += qd[row * k + t] * rd[t * n + col];
            }
            assert!(
                cabs(acc - data[row * n + col]) <= TOL,
                "QR reconstruction off"
            );
        }
    }

    // R is upper-triangular.
    for i in 0..k {
        for j in 0..i.min(n) {
            assert!(cabs(rd[i * n + j]) <= 1e-12, "R not upper-triangular");
        }
    }
}

#[test]
fn test_complex_svd_wide_matrix() {
    // The wide path (m < n) uses the conjugate transpose internally.
    let (m, n) = (2usize, 5usize);
    let data: Vec<C> = (0..m * n)
        .map(|i| c((i as f64 * 1.1).sin(), (i as f64 * 0.6).cos()))
        .collect();
    let a = CausalTensor::new(data.clone(), vec![m, n]).unwrap();
    let trunc = Truncation::<f64>::by_bond(64).unwrap();
    let (u, s, vt) = a.svd_truncated(&trunc).unwrap();
    let k = s.shape()[0];
    let (ud, sv, vd) = (u.as_slice(), s.as_slice(), vt.as_slice());
    for row in 0..m {
        for col in 0..n {
            let mut acc = C::zero();
            for t in 0..k {
                acc += ud[row * k + t] * c(sv[t], 0.0) * vd[t * n + col];
            }
            assert!(
                cabs(acc - data[row * n + col]) <= TOL,
                "wide reconstruction off"
            );
        }
    }
}

/// `[[1, i], [0, 1]]` is `D [[1, 1], [0, 1]] D̄` with `D = diag(1, −i)` unitary, so its singular
/// values are those of the shear: the golden ratio and its inverse. The square of `i` is `-1`, so
/// a decomposition that omits a conjugation finds a different spectrum.
#[test]
fn test_complex_svd_of_a_phased_shear() {
    let a = CausalTensor::new(
        vec![c(1.0, 0.0), c(0.0, 1.0), c(0.0, 0.0), c(1.0, 0.0)],
        vec![2, 2],
    )
    .unwrap();
    let (_, s, _) = a
        .svd_truncated(&Truncation::<f64>::by_bond(2).unwrap())
        .unwrap();
    let phi = std::f64::consts::GOLDEN_RATIO;
    assert!((s.as_slice()[0] - phi).abs() < 1e-15);
    assert!((s.as_slice()[1] - 1.0 / phi).abs() < 1e-15);
}

/// The rows of `Vᴴ` are orthonormal, the truncation error is the discarded weight, and both hold
/// for tall and wide matrices at both ends of the exponent range, under either strategy.
#[test]
fn test_complex_truncation_error_is_the_discarded_weight() {
    for (m, n) in [(6usize, 4usize), (4, 6)] {
        for scale in [1e-150, 1.0, 1e150] {
            let a = CausalTensor::from_shape_fn(&[m, n], |x| {
                let k = (x[0] * n + x[1] + 1) as f64;
                c((k * k * 0.7).sin() * scale, (k * k * 1.9).cos() * scale)
            });
            let full = Truncation::<f64>::by_bond(4).unwrap();
            let (_, s, _) = a.svd_truncated(&full).unwrap();

            for k in 1..=4 {
                let det = Truncation::<f64>::by_bond(k).unwrap();
                for trunc in [det, det.randomized(2, 0x0DD5)] {
                    let (u, sk, vt) = a.svd_truncated(&trunc).unwrap();
                    let (ud, vd) = (u.as_slice(), vt.as_slice());
                    assert_eq!(sk.len(), k);
                    for i in 0..k {
                        for j in 0..k {
                            let gram = (0..n).fold(C::zero(), |acc, t| {
                                acc + vd[i * n + t] * vd[j * n + t].conjugate()
                            });
                            let expect = if i == j { 1.0 } else { 0.0 };
                            assert!(cabs(gram - c(expect, 0.0)) <= TOL, "V not unitary");
                        }
                    }
                    let mut error_sq = 0.0;
                    for row in 0..m {
                        for col in 0..n {
                            let entry = (0..k).fold(C::zero(), |acc, t| {
                                acc + ud[row * k + t] * c(sk.as_slice()[t], 0.0) * vd[t * n + col]
                            });
                            let d = cabs(entry - a.as_slice()[row * n + col]) / scale;
                            error_sq += d * d;
                        }
                    }
                    let discarded: f64 = s.as_slice()[k..]
                        .iter()
                        .map(|x| (x / scale) * (x / scale))
                        .sum();
                    assert!(
                        (error_sq.sqrt() - discarded.sqrt()).abs() <= TOL,
                        "{m}x{n} at rank {k}, scale {scale:e}"
                    );
                }
            }
        }
    }
}
