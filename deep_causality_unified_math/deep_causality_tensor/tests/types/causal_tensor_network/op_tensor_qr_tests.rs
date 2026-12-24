/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{ConjugateScalar, RealField};
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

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

/// `Q (m×k) · R (k×n)` reconstruction.
fn matmul<T: RealField>(q: &CausalTensor<T>, r: &CausalTensor<T>) -> Vec<T> {
    let m = q.shape()[0];
    let k = q.shape()[1];
    let n = r.shape()[1];
    let (q, r) = (q.as_slice(), r.as_slice());
    let mut out = vec![T::zero(); m * n];
    for row in 0..m {
        for col in 0..n {
            let mut acc = T::zero();
            for t in 0..k {
                acc += q[row * k + t] * r[t * n + col];
            }
            out[row * n + col] = acc;
        }
    }
    out
}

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

/// Asserts the strictly-lower triangle of a `k × n` matrix is exactly zero.
fn assert_upper_triangular<T: RealField>(r: &CausalTensor<T>) {
    let k = r.shape()[0];
    let n = r.shape()[1];
    let data = r.as_slice();
    for i in 0..k {
        for col in 0..n {
            if col < i {
                assert!(data[i * n + col] == T::zero(), "R is not upper-triangular");
            }
        }
    }
}

fn check_qr<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    // Tall matrix.
    let a = tensor::<T>(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[3, 2]);
    let (q, r) = a.qr().unwrap();
    assert_eq!(q.shape(), &[3, 2]);
    assert_eq!(r.shape(), &[2, 2]);
    assert_orthonormal_cols(&q);
    assert_upper_triangular(&r);
    let recon = matmul(&q, &r);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }

    // Square matrix.
    let a = tensor::<T>(&[2.0, -1.0, 0.0, 1.0, 3.0, 1.0, 0.0, 2.0, 4.0], &[3, 3]);
    let (q, r) = a.qr().unwrap();
    assert_eq!(q.shape(), &[3, 3]);
    assert_orthonormal_cols(&q);
    assert_upper_triangular(&r);
    let recon = matmul(&q, &r);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }

    // Wide matrix (k = min(m, n) = m).
    let a = tensor::<T>(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[2, 3]);
    let (q, r) = a.qr().unwrap();
    assert_eq!(q.shape(), &[2, 2]);
    assert_eq!(r.shape(), &[2, 3]);
    assert_orthonormal_cols(&q);
    assert_upper_triangular(&r);
    let recon = matmul(&q, &r);
    for (g, e) in recon.iter().zip(a.as_slice()) {
        approx::<T>(*g, *e);
    }
}

#[test]
fn test_qr_f32() {
    check_qr::<f32>();
}

#[test]
fn test_qr_f64() {
    check_qr::<f64>();
}

#[test]
fn test_qr_float106() {
    check_qr::<Float106>();
}

#[test]
fn test_qr_errors() {
    // Not 2-dimensional.
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    assert!(matches!(a.qr(), Err(CausalTensorError::DimensionMismatch)));

    // Either dimension empty.
    for shape in [[0, 3], [3, 0]] {
        let a = CausalTensor::<f64>::new(vec![], shape.to_vec()).unwrap();
        assert!(matches!(a.qr(), Err(CausalTensorError::EmptyTensor)));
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

/// The whole contract of the thin QR, with the reconstruction measured against the largest entry.
fn assert_qr<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(a: &CausalTensor<T>) {
    let (m, n) = (a.shape()[0], a.shape()[1]);
    let k = m.min(n);
    let (q, r) = a.qr().unwrap();
    assert_eq!(q.shape(), &[m, k]);
    assert_eq!(r.shape(), &[k, n]);
    assert_orthonormal_cols(&q);
    assert_upper_triangular(&r);

    let top = a
        .as_slice()
        .iter()
        .fold(T::zero(), |t, x| if x.abs() > t { x.abs() } else { t });
    let recon = CausalTensor::new(matmul(&q, &r), vec![m, n]).unwrap();
    for i in 0..m {
        for j in 0..n {
            let (got, want) = (recon.get(&[i, j]).unwrap(), a.get(&[i, j]).unwrap());
            assert!(
                (*got - *want).abs() <= tol::<T>() * top,
                "QR ≠ A at [{i}, {j}] of {m}x{n}"
            );
        }
    }
}

#[test]
fn test_qr_contract_over_shapes_and_scales() {
    for (m, n) in [(1, 1), (1, 4), (4, 1), (6, 3), (3, 6), (5, 5)] {
        for scale in [1e-150, 1.0, 1e150] {
            assert_qr(&sample::<f64>(m, n, scale));
            assert_qr(&sample::<Float106>(m, n, scale));
        }
        for scale in [1e-30, 1.0, 1e30] {
            assert_qr(&sample::<f32>(m, n, scale));
        }
    }
}

/// `Q` keeps orthonormal columns where `A` has dependent, repeated or zero ones.
#[test]
fn test_qr_rank_deficient() {
    // Column 2 = column 0 + column 1, column 3 = 0.
    let a = CausalTensor::from_shape_fn(&[5, 4], |x| {
        let col = |j: usize| ((x[0] * 3 + j * 7 + 1) as f64).sin();
        match x[1] {
            2 => col(0) + col(1),
            3 => 0.0,
            j => col(j),
        }
    });
    assert_qr(&a);
    assert_qr(&CausalTensor::<f64>::zeros(&[4, 2]));
}

/// A strided view factors as the matrix it presents, not as the buffer behind it.
#[test]
fn test_qr_of_a_strided_view() {
    assert_qr(&sample::<f64>(3, 6, 1.0).permute_axes(&[1, 0]).unwrap());
    assert_qr(&sample::<f64>(6, 3, 1.0).permute_axes(&[1, 0]).unwrap());
}
