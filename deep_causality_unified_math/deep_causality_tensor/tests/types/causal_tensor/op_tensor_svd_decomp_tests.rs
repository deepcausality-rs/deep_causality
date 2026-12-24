/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::RealField;
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};
use std::fmt::Debug;
use std::iter::Sum;

// Reconstructs A from U (m x k), S (k), Vt (k x n) and compares to expected,
// without relying on a particular sign/ordering convention of the factors.
fn reconstruct(u: &CausalTensor<f64>, s: &CausalTensor<f64>, vt: &CausalTensor<f64>) -> Vec<f64> {
    let m = u.shape()[0];
    let k = u.shape()[1];
    let n = vt.shape()[1];
    let u = u.as_slice();
    let s = s.as_slice();
    let vt = vt.as_slice();

    let mut out = vec![0.0; m * n];
    for (row, out_row) in out.chunks_mut(n).enumerate() {
        for (col, cell) in out_row.iter_mut().enumerate() {
            let mut acc = 0.0;
            for t in 0..k {
                acc += u[row * k + t] * s[t] * vt[t * n + col];
            }
            *cell = acc;
        }
    }
    out
}

fn assert_slice_approx(a: &[f64], b: &[f64], eps: f64) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        assert!((x - y).abs() < eps, "{x} !~ {y}");
    }
}

#[test]
fn test_svd_diagonal_matrix() {
    // A diagonal matrix has its diagonal entries as singular values.
    let a = CausalTensor::new(vec![3.0_f64, 0.0, 0.0, 2.0], vec![2, 2]).unwrap();
    let (u, s, vt) = a.svd().unwrap();

    assert_eq!(u.shape(), &[2, 2]);
    assert_eq!(s.shape(), &[2]);
    assert_eq!(vt.shape(), &[2, 2]);

    assert_slice_approx(s.as_slice(), &[3.0, 2.0], 1e-15);

    let recon = reconstruct(&u, &s, &vt);
    assert_slice_approx(&recon, a.as_slice(), 1e-14);
}

#[test]
fn test_svd_square_reconstruction() {
    let a = CausalTensor::new(vec![4.0_f64, 0.0, 3.0, -5.0], vec![2, 2]).unwrap();
    let (u, s, vt) = a.svd().unwrap();
    // The eigenvalues of AAᵀ = [[16, 12], [12, 34]] are 40 and 10.
    assert_slice_approx(s.as_slice(), &[40.0_f64.sqrt(), 10.0_f64.sqrt()], 1e-14);
    let recon = reconstruct(&u, &s, &vt);
    assert_slice_approx(&recon, a.as_slice(), 1e-14);
}

#[test]
fn test_svd_tall_matrix() {
    // m > n: U is m x k, Vt is k x n with k = n.
    let a = CausalTensor::new(vec![1.0_f64, 0.0, 0.0, 1.0, 1.0, 1.0], vec![3, 2]).unwrap();
    let (u, s, vt) = a.svd().unwrap();
    assert_eq!(u.shape(), &[3, 2]);
    assert_eq!(s.shape(), &[2]);
    assert_eq!(vt.shape(), &[2, 2]);

    let recon = reconstruct(&u, &s, &vt);
    assert_slice_approx(&recon, a.as_slice(), 1e-14);
}

#[test]
fn test_svd_wide_matrix() {
    // m < n: k = m.
    let a = CausalTensor::new(vec![1.0_f64, 2.0, 3.0, 0.0, 1.0, 0.0], vec![2, 3]).unwrap();
    let (u, s, vt) = a.svd().unwrap();
    assert_eq!(u.shape(), &[2, 2]);
    assert_eq!(s.shape(), &[2]);
    assert_eq!(vt.shape(), &[2, 3]);

    let recon = reconstruct(&u, &s, &vt);
    assert_slice_approx(&recon, a.as_slice(), 1e-14);
}

#[test]
fn test_svd_zero_matrix() {
    // The spectrum is exactly zero and the factors are orthonormal all the same.
    let a = CausalTensor::new(vec![0.0_f64; 6], vec![3, 2]).unwrap();
    assert_svd(&a);
    assert_eq!(a.svd().unwrap().1.as_slice(), &[0.0, 0.0]);
}

#[test]
fn test_svd_non_2d_error() {
    let a = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![3]).unwrap();
    let err = a.svd().unwrap_err();
    assert_eq!(err, CausalTensorError::DimensionMismatch);
}

#[test]
fn test_svd_3d_error() {
    let a = CausalTensor::new(vec![1.0_f64; 8], vec![2, 2, 2]).unwrap();
    let err = a.svd().unwrap_err();
    assert_eq!(err, CausalTensorError::DimensionMismatch);
}

/// An `m × n` matrix with entries in `[-1, 1]` and no symmetry, times `scale`.
fn sample<T: RealField + FromPrimitive>(m: usize, n: usize, scale: f64) -> CausalTensor<T> {
    let scale = T::from_f64(scale).expect("scale is representable");
    CausalTensor::from_shape_fn(&[m, n], |x| {
        let k = (x[0] * n + x[1] + 1) as f64;
        T::from_f64((k * k * 0.7 + 1.3 * k).sin()).expect("entry is representable") * scale
    })
}

/// The largest entry of `|MᵀM − I|`.
fn gram_defect<T: RealField>(m: &CausalTensor<T>) -> T {
    let (rows, cols) = (m.shape()[0], m.shape()[1]);
    let d = m.as_slice();
    let mut worst = T::zero();
    for a in 0..cols {
        for b in 0..cols {
            let mut dot = if a == b { -T::one() } else { T::zero() };
            for i in 0..rows {
                dot += d[i * cols + a] * d[i * cols + b];
            }
            if dot.abs() > worst {
                worst = dot.abs();
            }
        }
    }
    worst
}

fn transposed<T: RealField>(m: &CausalTensor<T>) -> CausalTensor<T> {
    CausalTensor::from_shape_fn(&[m.shape()[1], m.shape()[0]], |x| {
        *m.get(&[x[1], x[0]]).expect("index inside the shape")
    })
}

/// Checks the whole contract of the thin SVD: shapes, orthonormal factors, a sorted non-negative
/// spectrum, and the reconstruction. Errors are measured in units of `ε`, relative to `σ₀` for the
/// reconstruction. The largest entry error of a backward stable SVD of these sizes is a few dozen.
fn assert_svd<T: RealField + FromPrimitive + Sum + Debug>(a: &CausalTensor<T>) {
    let (m, n) = (a.shape()[0], a.shape()[1]);
    let k = m.min(n);
    let bound = T::epsilon() * T::from_f64(64.0).expect("64 is representable");

    let (u, s, vt) = a.svd().unwrap();
    assert_eq!(u.shape(), &[m, k]);
    assert_eq!(s.shape(), &[k]);
    assert_eq!(vt.shape(), &[k, n]);
    assert!(gram_defect(&u) <= bound, "U is not orthonormal");
    assert!(
        gram_defect(&transposed(&vt)) <= bound,
        "V is not orthonormal"
    );

    let s = s.as_slice();
    assert!(s.windows(2).all(|w| w[0] >= w[1]), "unsorted: {s:?}");
    assert!(s[k - 1] >= T::zero(), "negative singular value: {s:?}");

    for i in 0..m {
        for j in 0..n {
            let mut entry = T::zero();
            for (t, &sigma) in s.iter().enumerate() {
                entry += u.as_slice()[i * k + t] * sigma * vt.as_slice()[t * n + j];
            }
            let error = (entry - *a.get(&[i, j]).expect("index inside the shape")).abs();
            assert!(
                error <= bound * s[0],
                "[{i}, {j}] of {m}x{n}: off by {error:?}"
            );
        }
    }
}

#[test]
fn test_svd_contract_over_shapes_and_scales() {
    for (m, n) in [(1, 1), (1, 4), (4, 1), (5, 3), (3, 5), (6, 6)] {
        for scale in [1e-150, 1.0, 1e150] {
            assert_svd(&sample::<f64>(m, n, scale));
            assert_svd(&sample::<Float106>(m, n, scale));
        }
        for scale in [1e-30, 1.0, 1e30] {
            assert_svd(&sample::<f32>(m, n, scale));
        }
    }
}

/// A strided view decomposes as the matrix it presents, not as the buffer behind it.
#[test]
fn test_svd_of_a_strided_view() {
    let a = sample::<f64>(3, 5, 1.0);
    let view = a.permute_axes(&[1, 0]).unwrap();
    assert_svd(&view);
    // The spectrum of the transpose is the spectrum of the matrix.
    let (s, st) = (a.svd().unwrap().1, view.svd().unwrap().1);
    assert_slice_approx(s.as_slice(), st.as_slice(), 1e-14);
}

/// A rank-2 matrix of five columns has two singular values above rounding and three at it, and the
/// factors stay orthonormal over the null space.
#[test]
fn test_svd_rank_deficient() {
    let (x, y) = (sample::<f64>(6, 2, 1.0), sample::<f64>(2, 5, 3.0));
    let a = x.matmul(&y).unwrap();
    assert_svd(&a);
    let (_, s, _) = a.svd().unwrap();
    let s = s.as_slice();
    assert!(s[1] > 0.1 * s[0], "{s:?}");
    assert!(s[2] < 1e-14 * s[0], "{s:?}");
}

/// The identity: every singular value is repeated.
#[test]
fn test_svd_repeated_singular_values() {
    let a = CausalTensor::from_shape_fn(&[4, 4], |x| if x[0] == x[1] { 1.0 } else { 0.0 });
    assert_svd(&a);
    assert_slice_approx(a.svd().unwrap().1.as_slice(), &[1.0; 4], 1e-15);
}

/// With no rows or no columns there are no singular values, and the thin factors have rank 0.
#[test]
fn test_svd_of_a_zero_extent() {
    for (m, n) in [(0, 3), (3, 0), (0, 0)] {
        let a = CausalTensor::<f64>::new(vec![], vec![m, n]).unwrap();
        let (u, s, vt) = a.svd().unwrap();
        assert_eq!(u.shape(), &[m, 0]);
        assert_eq!(s.shape(), &[0]);
        assert_eq!(vt.shape(), &[0, n]);
    }
}
