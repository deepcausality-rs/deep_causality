/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{ConjugateScalar, RealField};
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor, Truncation};

fn v<T: FromPrimitive>(x: f64) -> T {
    T::from_f64(x).unwrap()
}

fn tensor<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    data: &[f64],
    shape: &[usize],
) -> CausalTensor<T> {
    let d: Vec<T> = data.iter().map(|&x| v::<T>(x)).collect();
    CausalTensor::new(d, shape.to_vec()).unwrap()
}

/// Rounding tolerance for matrices of order-one entries: `64 ε`.
fn tol<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() -> T {
    T::epsilon() * v::<T>(64.0)
}

fn approx<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(a: T, b: T) {
    assert!(
        (a - b).abs() <= tol::<T>(),
        "values differ beyond tolerance"
    );
}

/// Reconstructs `U · diag(S) · Vt` (sign/order independent).
fn reconstruct<T: RealField>(
    u: &CausalTensor<T>,
    s: &CausalTensor<T>,
    vt: &CausalTensor<T>,
) -> Vec<T> {
    let m = u.shape()[0];
    let k = u.shape()[1];
    let n = vt.shape()[1];
    let (u, s, vt) = (u.as_slice(), s.as_slice(), vt.as_slice());
    let mut out = vec![T::zero(); m * n];
    for row in 0..m {
        for col in 0..n {
            let mut acc = T::zero();
            for t in 0..k {
                acc += u[row * k + t] * s[t] * vt[t * n + col];
            }
            out[row * n + col] = acc;
        }
    }
    out
}

/// Asserts the columns of an `r × c` matrix are orthonormal (`MᵀM ≈ I`).
fn assert_orthonormal_cols<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    m: &CausalTensor<T>,
) {
    let rows = m.shape()[0];
    let cols = m.shape()[1];
    let data = m.as_slice();
    for a in 0..cols {
        for b in 0..cols {
            let mut dot = T::zero();
            for i in 0..rows {
                dot += data[i * cols + a] * data[i * cols + b];
            }
            let expected = if a == b { v::<T>(1.0) } else { v::<T>(0.0) };
            approx::<T>(dot, expected);
        }
    }
}

/// Asserts the rows of an `r × c` matrix are orthonormal (`MMᵀ ≈ I`).
fn assert_orthonormal_rows<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    m: &CausalTensor<T>,
) {
    let rows = m.shape()[0];
    let cols = m.shape()[1];
    let data = m.as_slice();
    for a in 0..rows {
        for b in 0..rows {
            let mut dot = T::zero();
            for i in 0..cols {
                dot += data[a * cols + i] * data[b * cols + i];
            }
            let expected = if a == b { v::<T>(1.0) } else { v::<T>(0.0) };
            approx::<T>(dot, expected);
        }
    }
}

fn check_svd<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let full = Truncation::<T>::by_bond(1024).unwrap();

    // (1) Diagonal matrix: singular values are |diagonal|, descending.
    let a = tensor::<T>(&[4.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 2.0], &[3, 3]);
    let (u, s, vt) = a.svd_truncated(&full).unwrap();
    assert_eq!(s.shape(), &[3]);
    approx::<T>(s.as_slice()[0], v::<T>(4.0));
    approx::<T>(s.as_slice()[1], v::<T>(3.0));
    approx::<T>(s.as_slice()[2], v::<T>(2.0));
    let recon = reconstruct(&u, &s, &vt);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }
    assert_orthonormal_cols(&u);
    assert_orthonormal_rows(&vt);

    // (2) Known 2×2 with golden-ratio singular values: [[1,1],[0,1]] → φ, 1/φ.
    let a = tensor::<T>(&[1.0, 1.0, 0.0, 1.0], &[2, 2]);
    let (u, s, vt) = a.svd_truncated(&full).unwrap();
    let phi = (v::<T>(1.0) + v::<T>(5.0).sqrt()) / v::<T>(2.0);
    approx::<T>(s.as_slice()[0], phi);
    approx::<T>(s.as_slice()[1], phi - v::<T>(1.0));
    let recon = reconstruct(&u, &s, &vt);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }
    assert_orthonormal_cols(&u);

    // (3) Rectangular tall matrix reconstructs.
    let a = tensor::<T>(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[3, 2]);
    let (u, s, vt) = a.svd_truncated(&full).unwrap();
    assert_eq!(u.shape(), &[3, 2]);
    assert_eq!(vt.shape(), &[2, 2]);
    let recon = reconstruct(&u, &s, &vt);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }
    assert_orthonormal_cols(&u);

    // (4) Rectangular wide matrix (m < n) exercises the transpose path.
    let a = tensor::<T>(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[2, 3]);
    let (u, s, vt) = a.svd_truncated(&full).unwrap();
    assert_eq!(u.shape(), &[2, 2]);
    assert_eq!(vt.shape(), &[2, 3]);
    let recon = reconstruct(&u, &s, &vt);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }
    assert_orthonormal_rows(&vt);

    // (5) Truncation by bond keeps exactly k and tracks the discarded tail.
    let a = tensor::<T>(&[4.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 2.0], &[3, 3]);
    let trunc = Truncation::<T>::by_bond(2).unwrap();
    let (u, s, vt) = a.svd_truncated(&trunc).unwrap();
    assert_eq!(s.shape(), &[2]);
    assert_eq!(u.shape(), &[3, 2]);
    assert_eq!(vt.shape(), &[2, 3]);
    // The reconstruction error equals the dropped singular value (2.0) in Frobenius norm.
    let recon = reconstruct(&u, &s, &vt);
    let mut err_sq = T::zero();
    for (g, e) in recon.iter().zip(a.as_slice()) {
        let d = *g - *e;
        err_sq += d * d;
    }
    approx::<T>(err_sq.sqrt(), v::<T>(2.0));

    // (6) Truncation by tolerance drops the small value.
    let trunc = Truncation::<T>::by_tol(v::<T>(0.5)).unwrap();
    let (_u, s, _vt) = a.svd_truncated(&trunc).unwrap();
    // σ = [4,3,2]; rel gate 0.5·4 = 2.0 keeps all three (2 ≥ 2).
    assert_eq!(s.shape(), &[3]);
    let trunc = Truncation::<T>::by_tol(v::<T>(0.6)).unwrap();
    let (_u, s, _vt) = a.svd_truncated(&trunc).unwrap();
    // rel gate 0.6·4 = 2.4 drops the 2.0.
    assert_eq!(s.shape(), &[2]);
}

#[test]
fn test_svd_truncated_f32() {
    check_svd::<f32>();
}

#[test]
fn test_svd_truncated_f64() {
    check_svd::<f64>();
}

#[test]
fn test_svd_truncated_float106() {
    check_svd::<Float106>();
}

#[test]
fn test_svd_truncated_errors() {
    let trunc = Truncation::<f64>::by_bond(4).unwrap();

    // Not 2-dimensional.
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    assert!(matches!(
        a.svd_truncated(&trunc),
        Err(CausalTensorError::DimensionMismatch)
    ));

    // Either dimension empty, under both strategies.
    for shape in [[0, 3], [3, 0]] {
        let a = CausalTensor::<f64>::new(vec![], shape.to_vec()).unwrap();
        for trunc in [trunc, trunc.randomized(2, 1)] {
            assert!(matches!(
                a.svd_truncated(&trunc),
                Err(CausalTensorError::EmptyTensor)
            ));
        }
    }
}

/// An `m × n` matrix with entries in `[-1, 1]` and no symmetry, times `scale`.
fn sample<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    m: usize,
    n: usize,
    scale: f64,
) -> CausalTensor<T> {
    CausalTensor::from_shape_fn(&[m, n], |x| {
        let k = (x[0] * n + x[1] + 1) as f64;
        v::<T>((k * k * 0.7 + 1.3 * k).sin()) * v::<T>(scale)
    })
}

fn frobenius<T: RealField>(x: impl Iterator<Item = T>) -> T {
    x.fold(T::zero(), |acc, e| acc + e * e).sqrt()
}

/// Truncating at any rank `k` keeps the leading part of the full decomposition, and the error it
/// makes is exactly the discarded weight: `‖A − A_k‖²_F = Σ_{i ≥ k} σᵢ²`.
///
/// G. H. Golub and C. F. Van Loan, *Matrix Computations*, 4th ed. (2013), §2.4.2.
#[test]
fn test_truncation_error_is_the_discarded_weight() {
    fn check<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
        m: usize,
        n: usize,
        scale: f64,
    ) {
        let a = sample::<T>(m, n, scale);
        let unit = v::<T>(scale);
        let r = m.min(n);
        let full = Truncation::<T>::by_bond(r).unwrap();
        let (u, s, vt) = a.svd_truncated(&full).unwrap();
        assert_eq!(s.shape(), &[r]);
        assert_orthonormal_cols(&u);
        assert_orthonormal_rows(&vt);
        assert!(s.as_slice().windows(2).all(|w| w[0] >= w[1]));

        for k in 1..=r {
            let (uk, sk, vk) = a
                .svd_truncated(&Truncation::<T>::by_bond(k).unwrap())
                .unwrap();
            assert_eq!(uk.shape(), &[m, k]);
            assert_eq!(vk.shape(), &[k, n]);
            assert!(sk.as_slice() == &s.as_slice()[..k], "not a prefix");

            let recon = reconstruct(&uk, &sk, &vk);
            let error = frobenius(
                recon
                    .iter()
                    .zip(a.as_slice())
                    .map(|(x, y)| (*x - *y) / unit),
            );
            let discarded = frobenius(s.as_slice()[k..].iter().map(|x| *x / unit));
            approx(error, discarded);
        }
    }
    for (m, n) in [(6, 4), (4, 6), (5, 5)] {
        for scale in [1e-150, 1.0, 1e150] {
            check::<f64>(m, n, scale);
            check::<Float106>(m, n, scale);
        }
        for scale in [1e-30, 1.0, 1e30] {
            check::<f32>(m, n, scale);
        }
    }
}

/// Each gate keeps a value equal to its threshold and drops it when the threshold is one unit in
/// the last place higher. The spectrum is 8, 4, 2, 1, so every threshold is exact.
#[test]
fn test_truncation_gates_at_their_thresholds() {
    let sigma = [2.0, 8.0, 1.0, 4.0];
    let a = CausalTensor::from_shape_fn(&[4, 4], |x| if x[0] == x[1] { sigma[x[0]] } else { 0.0 });
    let above = |x: f64| x * (1.0 + f64::EPSILON);
    let rank = |max_bond: usize, rel: f64, abs: f64| {
        let trunc = Truncation::new(max_bond, rel, abs).unwrap();
        let (_, s, _) = a.svd_truncated(&trunc).unwrap();
        assert_eq!(s.as_slice(), &[8.0, 4.0, 2.0, 1.0][..s.len()]);
        s.len()
    };

    // σᵢ ≥ rel · 8.
    assert_eq!(rank(9, 0.25, 0.0), 3);
    assert_eq!(rank(9, above(0.25), 0.0), 2);
    assert_eq!(rank(9, 1.0, 0.0), 1);
    // σᵢ ≥ abs.
    assert_eq!(rank(9, 0.0, 1.0), 4);
    assert_eq!(rank(9, 0.0, above(1.0)), 3);
    // The strictest gate decides.
    assert_eq!(rank(1, 0.25, 1.0), 1);
    assert_eq!(rank(9, 0.25, 4.0), 2);
    assert_eq!(rank(9, 0.5, 1.0), 2);
    // A bond never collapses to zero.
    assert_eq!(rank(9, 0.0, 100.0), 1);
    assert_eq!(rank(9, 2.0, 0.0), 1);
}

/// Under both strategies a strided view decomposes as the matrix it presents.
#[test]
fn test_svd_truncated_of_a_strided_view() {
    let a = sample::<f64>(3, 6, 1.0);
    let view = a.permute_axes(&[1, 0]).unwrap();
    let det = Truncation::<f64>::by_bond(9).unwrap();
    for trunc in [det, det.randomized(2, 0x51DE)] {
        let (u, s, vt) = view.svd_truncated(&trunc).unwrap();
        let recon = CausalTensor::new(reconstruct(&u, &s, &vt), vec![6, 3]).unwrap();
        for i in 0..6 {
            for j in 0..3 {
                approx(*recon.get(&[i, j]).unwrap(), *a.get(&[j, i]).unwrap());
            }
        }
    }
}
