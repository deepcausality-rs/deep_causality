/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{ConjugateScalar, Real, RealField};
use deep_causality_num::{Float106, FromPrimitive, Zero};
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

fn sorted_reals(vals: &[f64]) -> Vec<f64> {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

#[test]
fn test_eigen_hermitian_diagonal() {
    let a = CausalTensor::new(vec![3.0, 0.0, 0.0, -1.0], vec![2, 2]).unwrap();
    let (vals, _v) = a.eigen_hermitian().unwrap();
    let s = sorted_reals(&vals);
    assert!((s[0] + 1.0).abs() < 1e-12);
    assert!((s[1] - 3.0).abs() < 1e-12);
}

#[test]
fn test_eigen_hermitian_pauli_x() {
    // σx has eigenvalues ±1.
    let a = CausalTensor::new(vec![0.0, 1.0, 1.0, 0.0], vec![2, 2]).unwrap();
    let (vals, v) = a.eigen_hermitian().unwrap();
    let s = sorted_reals(&vals);
    assert!((s[0] + 1.0).abs() < 1e-12);
    assert!((s[1] - 1.0).abs() < 1e-12);

    // Reconstruction: A = V diag(λ) Vᴴ.
    let n = 2;
    let vt = v.dagger().unwrap();
    let mut lam = vec![0.0; n * n];
    for i in 0..n {
        lam[i * n + i] = vals[i];
    }
    let lam = CausalTensor::new(lam, vec![n, n]).unwrap();
    let recon = v.matmul(&lam).unwrap().matmul(&vt).unwrap();
    for (r, e) in recon.as_slice().iter().zip(a.as_slice()) {
        assert!((r - e).abs() < 1e-10, "reconstruction mismatch");
    }
}

#[test]
fn test_eigen_hermitian_complex() {
    // [[2, i], [-i, 2]] has eigenvalues 1 and 3.
    let a = CausalTensor::new(
        vec![
            Complex::new(2.0, 0.0),
            Complex::new(0.0, 1.0),
            Complex::new(0.0, -1.0),
            Complex::new(2.0, 0.0),
        ],
        vec![2, 2],
    )
    .unwrap();
    let (vals, v) = a.eigen_hermitian().unwrap();
    let mut re: Vec<f64> = vals.iter().map(|c| c.re).collect();
    re.sort_by(|x, y| x.partial_cmp(y).unwrap());
    assert!((re[0] - 1.0).abs() < 1e-12);
    assert!((re[1] - 3.0).abs() < 1e-12);
    // Eigenvalues of a Hermitian matrix are real.
    for c in &vals {
        assert!(c.im.abs() < 1e-12);
    }

    // Reconstruction A = V diag(λ) Vᴴ.
    let n = 2;
    let vt = v.dagger().unwrap();
    let mut lam = vec![Complex::new(0.0, 0.0); n * n];
    for i in 0..n {
        lam[i * n + i] = vals[i];
    }
    let lam = CausalTensor::new(lam, vec![n, n]).unwrap();
    let recon = v.matmul(&lam).unwrap().matmul(&vt).unwrap();
    for (r, e) in recon.as_slice().iter().zip(a.as_slice()) {
        assert!((r.re - e.re).abs() < 1e-10 && (r.im - e.im).abs() < 1e-10);
    }
}

#[test]
fn test_eigen_hermitian_psd_has_nonnegative_spectrum() {
    // The Gram matrix G = MᵀM is PSD, with trace ‖M‖² and determinant
    // Σ (2×2 minors of M)² by Cauchy-Binet.
    let m = CausalTensor::new(vec![1.0, 2.0, 0.5, -1.0, 3.0, 0.25], vec![3, 2]).unwrap();
    let g = m.dagger().unwrap().matmul(&m).unwrap();
    let (vals, _) = g.eigen_hermitian().unwrap();
    for v in &vals {
        assert!(*v > 0.0, "PSD eigenvalue went negative: {}", v);
    }
    let m = m.as_slice();
    let trace: f64 = m.iter().map(|x| x * x).sum();
    let minor = |i: usize, j: usize| m[2 * i] * m[2 * j + 1] - m[2 * i + 1] * m[2 * j];
    let determinant = [minor(0, 1), minor(0, 2), minor(1, 2)]
        .iter()
        .map(|d| d * d)
        .sum::<f64>();
    assert!((vals[0] + vals[1] - trace).abs() < 1e-13);
    assert!((vals[0] * vals[1] - determinant).abs() < 1e-12);
}

#[test]
fn test_eigen_hermitian_rejects_bad_shapes() {
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    assert_eq!(
        a.eigen_hermitian().unwrap_err(),
        CausalTensorError::DimensionMismatch
    );

    let b = CausalTensor::new(vec![1.0; 6], vec![2, 3]).unwrap();
    assert_eq!(
        b.eigen_hermitian().unwrap_err(),
        CausalTensorError::ShapeMismatch
    );
}

#[test]
fn test_eigen_hermitian_large_finite_norm_still_diagonalizes() {
    // A = x·[[1,1],[1,1]] with x = 1e154: ‖A‖²_F = 4·(1e154)² overflows f64 to
    // +inf, yet A is finite Hermitian with eigenvalues {0, 2x}. The convergence
    // threshold must not become ∞ and break before any rotation — that would
    // return the input diagonal {x, x} unchanged as the "eigenvalues".
    let x = 1e154_f64;
    let a = CausalTensor::new(vec![x, x, x, x], vec![2, 2]).unwrap();
    let (vals, _v) = a.eigen_hermitian().unwrap();
    let s = sorted_reals(&vals);
    // Absolute tolerance ~ε·2x so the near-zero eigenvalue and 2x both check out.
    let atol = 1e140;
    assert!(
        s[0].abs() < atol,
        "smallest eigenvalue should be ~0, got {}",
        s[0]
    );
    assert!(
        (s[1] - 2.0 * x).abs() < atol,
        "largest eigenvalue should be 2e154, got {}",
        s[1]
    );
}

#[test]
fn test_eigen_hermitian_rejects_a_dimension_of_zero_as_empty() {
    // A shape with a zero extent is refused as empty before squareness is considered, so 0x0 --
    // which is square -- is refused too. There is no spectrum to return: the decomposition would
    // have to produce an empty eigenvalue list and an empty basis, which no caller can use.
    let square: CausalTensor<f64> = CausalTensor::new(vec![], vec![0, 0]).unwrap();
    assert_eq!(
        square.eigen_hermitian().unwrap_err(),
        CausalTensorError::EmptyTensor
    );

    // A zero extent outranks non-squareness: 0x3 reports EmptyTensor, not ShapeMismatch.
    let no_rows: CausalTensor<f64> = CausalTensor::new(vec![], vec![0, 3]).unwrap();
    assert_eq!(
        no_rows.eigen_hermitian().unwrap_err(),
        CausalTensorError::EmptyTensor
    );

    let no_cols: CausalTensor<f64> = CausalTensor::new(vec![], vec![3, 0]).unwrap();
    assert_eq!(
        no_cols.eigen_hermitian().unwrap_err(),
        CausalTensorError::EmptyTensor
    );
}

/// Checks `A V = V diag(λ)` and `VᴴV = I` for a Hermitian `a`, relative to the largest modulus among
/// the eigenvalues. Together they state `A = V diag(λ) Vᴴ`.
fn assert_eigenpairs<T: ConjugateScalar>(a: &CausalTensor<T>) -> Vec<T::Real> {
    let n = a.shape()[0];
    let (vals, v) = a.eigen_hermitian().unwrap();
    assert_eq!(vals.len(), n);
    assert_eq!(v.shape(), &[n, n]);

    let bound = T::Real::epsilon()
        * <T::Real as FromPrimitive>::from_f64(64.0).expect("64 is representable");
    let mut top = T::Real::zero();
    for l in &vals {
        if l.modulus() > top {
            top = l.modulus();
        }
    }
    for l in &vals {
        let imaginary = (*l - T::from_real(l.real_part())).modulus();
        assert!(imaginary <= bound * top, "an eigenvalue is not real");
    }

    let v = v.as_slice();
    for i in 0..n {
        for j in 0..n {
            let mut av = T::zero();
            let mut gram = if i == j { -T::one() } else { T::zero() };
            for k in 0..n {
                av += *a.get(&[i, k]).expect("index inside the shape") * v[k * n + j];
                gram += v[k * n + i].conjugate() * v[k * n + j];
            }
            let residual = (av - v[i * n + j] * vals[j]).modulus();
            assert!(residual <= bound * top, "A V ≠ V Λ at [{i}, {j}]");
            assert!(gram.modulus() <= bound, "V is not unitary at [{i}, {j}]");
        }
    }
    vals.iter().map(|l| l.real_part()).collect()
}

/// The path-graph matrix `tridiag(-1, 2, -1)` of order `n` has the eigenvalues
/// `2 − 2 cos(kπ / (n + 1))`, `k = 1..n`.
#[test]
fn test_eigen_hermitian_second_difference_spectrum() {
    fn check<T: ConjugateScalar<Real = T> + RealField + FromPrimitive>(scale: f64) {
        let n = 6;
        let of = |x: f64| <T as FromPrimitive>::from_f64(x).expect("value is representable");
        let scale = of(scale);
        let a = CausalTensor::from_shape_fn(&[n, n], |x| match x[0].abs_diff(x[1]) {
            0 => of(2.0) * scale,
            1 => -scale,
            _ => T::zero(),
        });
        let mut vals = assert_eigenpairs(&a);
        vals.sort_by(|x, y| x.partial_cmp(y).expect("eigenvalues are ordered"));
        for (k, l) in vals.iter().enumerate() {
            let angle = T::pi() * of((k + 1) as f64) / of((n + 1) as f64);
            let expected = of(2.0) - of(2.0) * angle.cos();
            assert!((*l / scale - expected).abs() <= T::epsilon() * of(64.0));
        }
    }
    for scale in [1e-150, 1.0, 1e150] {
        check::<f64>(scale);
        check::<Float106>(scale);
    }
    for scale in [1e-30, 1.0, 1e30] {
        check::<f32>(scale);
    }
}

/// A Hermitian 5×5 matrix whose off-diagonal entries all have both parts, contiguous and as the
/// transposed view, which is the entrywise conjugate and has the same spectrum.
#[test]
fn test_eigen_hermitian_dense_complex_and_its_transposed_view() {
    let a = CausalTensor::from_shape_fn(&[5, 5], |x| {
        let (lo, hi) = (x[0].min(x[1]), x[0].max(x[1]));
        let k = (lo * 5 + hi) as f64;
        let im = if lo == hi { 0.0 } else { 0.4 + (1.7 * k).sin() };
        Complex::new((2.3 * k).cos(), if x[0] < x[1] { im } else { -im })
    });
    let sorted = |vals: Vec<f64>| sorted_reals(&vals);
    let spectrum = sorted(assert_eigenpairs(&a));
    let conjugate = sorted(assert_eigenpairs(&a.permute_axes(&[1, 0]).unwrap()));

    // The first two power sums of the spectrum are the trace and the squared Frobenius norm.
    let trace: f64 = (0..5).map(|i| a.as_slice()[6 * i].re).sum();
    let frobenius: f64 = a.as_slice().iter().map(|z| z.re * z.re + z.im * z.im).sum();
    assert!((spectrum.iter().sum::<f64>() - trace).abs() < 1e-13);
    assert!((spectrum.iter().map(|l| l * l).sum::<f64>() - frobenius).abs() < 1e-12);
    for (x, y) in spectrum.iter().zip(&conjugate) {
        assert!((x - y).abs() < 1e-13);
    }
}
