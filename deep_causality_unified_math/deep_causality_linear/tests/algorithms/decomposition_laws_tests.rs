/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The decompositions against the properties that define them.
//!
//! Every check runs over a family of shapes — square, tall, wide, rank deficient, badly scaled,
//! with a zero leading entry — at `f32`, `f64` and `Float106`, and at magnitudes whose squares are
//! outside the scalar's range. Spectra are known by construction: `H diag(s) K` with `H` and `K`
//! Householder reflectors has the singular values `|s|`, and `H diag(s) H` the eigenvalues `s`.
//!
//! Tolerances are `64·n·ε·‖A‖`, the shape of a backward-stable error bound, so one constant holds
//! at every precision and every scale.

use core::fmt::Debug;
use deep_causality_algebra::{ConjugateScalar, Real, RealField};
use deep_causality_linear::{
    DenseMatrix, DenseVector, LinearError, LinearErrorEnum, MatrixView, Truncation, cholesky,
    eigen_hermitian, qr, solve_least_squares, svd_sorted, svd_truncated,
};
use deep_causality_num::{BFloat16, Float106, FromPrimitive, Zero};
use deep_causality_num_complex::Complex;

// =============================================================================
// Fixtures
// =============================================================================

/// A real scalar the kernels are generic over.
trait Working: RealField + FromPrimitive + Debug {}
impl<T: RealField + FromPrimitive + Debug> Working for T {}

fn lift<T: Working>(x: f64) -> T {
    T::from_f64(x).expect("the fixture value is representable")
}

/// A reproducible generator of values in `[-1, 1)` (Knuth's MMIX constants).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }

    fn matrix(&mut self, len: usize) -> Vec<f64> {
        (0..len).map(|_| self.next()).collect()
    }
}

/// Row-major product of an `m × k` and a `k × n` buffer, conjugating nothing.
fn matmul<S: ConjugateScalar>(a: &[S], b: &[S], m: usize, k: usize, n: usize) -> Vec<S> {
    let mut out = vec![S::zero(); m * n];
    for i in 0..m {
        for j in 0..n {
            for t in 0..k {
                out[i * n + j] += a[i * k + t] * b[t * n + j];
            }
        }
    }
    out
}

fn adjoint<S: ConjugateScalar>(a: &[S], m: usize, n: usize) -> Vec<S> {
    (0..n * m)
        .map(|t| a[(t % m) * n + t / m].conjugate())
        .collect()
}

/// The largest entry modulus, which does not overflow where a sum of squares would.
fn max_modulus<S: ConjugateScalar>(a: &[S]) -> S::Real {
    a.iter().fold(S::Real::zero(), |acc, x| {
        let m = x.modulus();
        if m > acc { m } else { acc }
    })
}

/// `64·n·ε`, relative to the magnitude it is multiplied by.
fn slack<S: ConjugateScalar>(n: usize) -> S::Real {
    let mut acc = S::Real::zero();
    for _ in 0..64 * n {
        acc += S::Real::epsilon();
    }
    acc
}

fn assert_close<S: ConjugateScalar + Debug>(got: &[S], want: &[S], tol: S::Real, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (t, (&g, &w)) in got.iter().zip(want).enumerate() {
        assert!(
            (g - w).modulus() <= tol,
            "{what}: entry {t} is {g:?}, expected {w:?}"
        );
    }
}

fn assert_orthonormal_columns<S: ConjugateScalar + Debug>(q: &[S], m: usize, k: usize, what: &str) {
    let gram = matmul(&adjoint(q, m, k), q, k, m, k);
    let identity: Vec<S> = (0..k * k)
        .map(|t| if t / k == t % k { S::one() } else { S::zero() })
        .collect();
    assert_close(&gram, &identity, slack::<S>(m), what);
}

/// The Householder reflector `I − 2 v vᵀ / vᵀv`, orthogonal and symmetric.
fn reflector<T: Working>(v: &[f64]) -> Vec<T> {
    let n = v.len();
    let v: Vec<T> = v.iter().map(|&x| lift(x)).collect();
    let vv = v.iter().fold(T::zero(), |acc, &x| acc + x * x);
    (0..n * n)
        .map(|t| {
            let (i, j) = (t / n, t % n);
            let id = if i == j { T::one() } else { T::zero() };
            id - (v[i] + v[i]) * v[j] / vv
        })
        .collect()
}

/// Shapes and entries covering the cases that distinguish an implementation from a wrong one.
fn real_family() -> Vec<(&'static str, usize, usize, Vec<f64>)> {
    let mut rng = Lcg(0x11EA_0001);
    let mut out = Vec::new();
    for (name, m, n) in [
        ("square", 4usize, 4usize),
        ("larger square", 7, 7),
        ("tall", 7, 3),
        ("wide", 3, 7),
        ("one row", 1, 5),
        ("one column", 5, 1),
    ] {
        out.push((name, m, n, rng.matrix(m * n)));
    }

    let mut zero_lead = rng.matrix(5 * 4);
    zero_lead[0] = 0.0;
    zero_lead[5] = 0.0;
    out.push(("zero leading entries", 5, 4, zero_lead));

    for (name, m, n) in [("rank two, tall", 6, 4), ("rank two, wide", 4, 6)] {
        let (l, r) = (rng.matrix(m * 2), rng.matrix(2 * n));
        out.push((name, m, n, matmul(&l, &r, m, 2, n)));
    }

    let (l, r) = (rng.matrix(5), rng.matrix(3));
    out.push(("rank one", 5, 3, matmul(&l, &r, 5, 1, 3)));
    out.push(("zero", 4, 3, vec![0.0; 12]));
    let mut unit_column = vec![0.0; 9];
    unit_column[0] = 3.0;
    out.push(("one coordinate column", 3, 3, unit_column));

    let graded = rng.matrix(5 * 5);
    let graded = graded
        .iter()
        .enumerate()
        .map(|(t, x)| x * 10f64.powi(-2 * (t % 5) as i32))
        .collect();
    out.push(("columns graded over eight decades", 5, 5, graded));
    let hilbert = (0..36)
        .map(|t| 1.0 / ((t / 6 + t % 6 + 1) as f64))
        .collect();
    out.push(("Hilbert", 6, 6, hilbert));
    out
}

/// Powers of two whose squares are in range, overflow, and underflow; the last leaves the entries
/// subnormal.
const WIDE_SCALES: [i32; 5] = [0, 600, 1020, -600, -900];
const NARROW_SCALES: [i32; 5] = [0, 70, 120, -70, -100];

fn scaled<T: Working>(entries: &[f64], k: i32) -> Vec<T> {
    let s = lift::<T>(2f64.powi(k));
    entries.iter().map(|&x| lift::<T>(x) * s).collect()
}

fn dense<S: ConjugateScalar>(a: &[S], m: usize, n: usize) -> DenseMatrix<S> {
    DenseMatrix::from_vec(a.to_vec(), m, n).expect("the buffer matches the shape")
}

// =============================================================================
// QR
// =============================================================================

fn check_qr<S: ConjugateScalar + Debug>(what: &str, a: &[S], m: usize, n: usize) {
    let (q, r) = qr(&dense(a, m, n)).expect("QR of a dense matrix");
    let k = m.min(n);
    assert_eq!((q.shape(), r.shape()), ((m, k), (k, n)), "{what}");
    assert_orthonormal_columns(q.as_slice(), m, k, what);
    for i in 0..k {
        for j in 0..i {
            assert_eq!(r.as_slice()[i * n + j], S::zero(), "{what}: R({i}, {j})");
        }
    }
    let back = matmul(q.as_slice(), r.as_slice(), m, k, n);
    assert_close(&back, a, slack::<S>(m + n) * max_modulus(a), what);
}

fn check_qr_family<T: Working>(scales: &[i32]) {
    for (name, m, n, entries) in real_family() {
        for &k in scales {
            check_qr(&format!("{name} at 2^{k}"), &scaled::<T>(&entries, k), m, n);
        }
    }
}

#[test]
fn test_qr_laws_at_f32() {
    check_qr_family::<f32>(&NARROW_SCALES);
}

#[test]
fn test_qr_laws_at_f64() {
    check_qr_family::<f64>(&WIDE_SCALES);
}

#[test]
fn test_qr_laws_at_float106() {
    check_qr_family::<Float106>(&[0, 600, -600]);
}

// =============================================================================
// SVD
// =============================================================================

fn check_svd<S>(what: &str, a: &[S], m: usize, n: usize) -> Vec<S::Real>
where
    S: ConjugateScalar<Real: Debug> + Debug,
{
    let (u, s, vt) = svd_sorted(&dense(a, m, n)).expect("SVD of a dense matrix");
    let k = m.min(n);
    assert_eq!(
        (u.shape(), s.len(), vt.shape()),
        ((m, k), k, (k, n)),
        "{what}"
    );
    assert!(s.iter().all(|x| *x >= S::Real::zero()), "{what}: {s:?}");
    assert!(s.windows(2).all(|w| w[0] >= w[1]), "{what}: {s:?}");

    let magnitude = max_modulus(a);
    let us: Vec<S> = u
        .as_slice()
        .iter()
        .enumerate()
        .map(|(t, &x)| x * S::from_real(s[t % k]))
        .collect();
    let back = matmul(&us, vt.as_slice(), m, k, n);
    assert_close(&back, a, slack::<S>(m + n) * magnitude, what);

    // Both factors are orthonormal at every rank, the columns of vanishing singular values included.
    let v = adjoint(vt.as_slice(), k, n);
    for (factor, rows) in [(u.as_slice(), m), (v.as_slice(), n)] {
        let gram = matmul(&adjoint(factor, rows, k), factor, k, rows, k);
        for (t, &g) in gram.iter().enumerate() {
            let (i, j) = (t / k, t % k);
            let want = if i == j { S::one() } else { S::zero() };
            assert!(
                (g - want).modulus() <= slack::<S>(m + n),
                "{what}: Gram entry ({i}, {j}) is {g:?}"
            );
        }
    }
    s
}

fn check_svd_family<T: Working>(scales: &[i32]) {
    for (name, m, n, entries) in real_family() {
        for &k in scales {
            check_svd(&format!("{name} at 2^{k}"), &scaled::<T>(&entries, k), m, n);
        }
    }
}

#[test]
fn test_svd_laws_at_f32() {
    check_svd_family::<f32>(&NARROW_SCALES);
}

#[test]
fn test_svd_laws_at_f64() {
    check_svd_family::<f64>(&WIDE_SCALES);
}

#[test]
fn test_svd_laws_at_float106() {
    check_svd_family::<Float106>(&[0, 600, -600]);
}

/// `H diag(s) K` for a known `s`, including a repeated value, a sign, and an exact zero.
fn check_known_singular_values<T: Working>() {
    let h = reflector::<T>(&[1.0, 2.0, -1.0, 3.0, 0.5]);
    let k = reflector::<T>(&[2.0, -1.0, 1.0, 1.0]);
    let s = [3.0, -7.0, 0.0, 3.0];
    let mut sigma = vec![T::zero(); 5 * 4];
    for (i, &x) in s.iter().enumerate() {
        sigma[i * 4 + i] = lift(x);
    }
    let a = matmul(&matmul(&h, &sigma, 5, 5, 4), &k, 5, 4, 4);
    let want: Vec<T> = [7.0, 3.0, 3.0, 0.0].iter().map(|&x| lift(x)).collect();
    let tol = slack::<T>(9) * lift::<T>(7.0);

    assert_close(&check_svd("tall", &a, 5, 4), &want, tol, "tall spectrum");
    let wide = adjoint(&a, 5, 4);
    assert_close(&check_svd("wide", &wide, 4, 5), &want, tol, "wide spectrum");
}

#[test]
fn test_singular_values_known_by_construction() {
    check_known_singular_values::<f32>();
    check_known_singular_values::<f64>();
    check_known_singular_values::<Float106>();
}

/// Two columns of equal norm make the Jacobi `ζ` exactly zero, where the angle is 45° and any form
/// of the root that divides by `ζ` is undefined.
#[test]
fn test_columns_of_equal_norm_are_orthogonalised() {
    let s = check_svd("circulant", &[2.0, 1.0, 1.0, 2.0], 2, 2);
    assert_close(&s, &[3.0, 1.0], 1e-15 * 4.0, "circulant");
    // `J + I` of order 3 has the spectrum `4, 1, 1`.
    let s = check_svd(
        "J + I",
        &[2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0],
        3,
        3,
    );
    assert_close(&s, &[4.0, 1.0, 1.0], 1e-14, "J + I");
}

/// The Eckart–Young theorem: the rank-`k` truncation misses `A` by `sqrt(Σ_{i>k} σᵢ²)` in the
/// Frobenius norm.
#[test]
fn test_the_truncation_error_is_the_discarded_part_of_the_spectrum() {
    let mut rng = Lcg(0x11EA_0002);
    for (m, n) in [(6usize, 4usize), (4, 6)] {
        let a = rng.matrix(m * n);
        let full = check_svd("full", &a, m, n);
        for keep in 0..=4usize {
            let (u, s, vt) =
                svd_truncated(&dense(&a, m, n), &Truncation::Rank(keep)).expect("truncated SVD");
            assert_eq!(
                (u.shape(), s.len(), vt.shape()),
                ((m, keep), keep, (keep, n))
            );
            let us: Vec<f64> = u
                .as_slice()
                .iter()
                .enumerate()
                .map(|(t, x)| x * s.as_slice()[t % keep])
                .collect();
            let back = matmul(&us, vt.as_slice(), m, keep, n);
            let missed: f64 = back.iter().zip(&a).map(|(x, y)| (x - y) * (x - y)).sum();
            let discarded: f64 = full[keep..].iter().map(|x| x * x).sum();
            assert!(
                (missed.sqrt() - discarded.sqrt()).abs() < 1e-13,
                "{m}x{n} at rank {keep}: {missed} against {discarded}"
            );
        }
    }
}

/// A matrix whose largest entry is subnormal. The factor lifting it into `[1, 2)` is not a finite
/// `f64`, so the kernels stop short of it.
#[test]
fn test_subnormal_matrices_decompose() {
    // `[[1, 1], [0, 1]]` has the singular values `(√5 ± 1)/2`. One unit is `2⁻¹⁰⁷⁴`, so at
    // `x = 2⁻¹⁰⁴⁰` a value is resolved to a relative `2⁻³⁴`.
    // Formed as a product, because `powi(-1040)` goes through `1/2¹⁰⁴⁰ = 1/∞`.
    let x = 2f64.powi(-1000) * 2f64.powi(-40);
    let a = [x, x, 0.0, x];
    let (_, s, _) = svd_sorted(&dense(&a, 2, 2)).expect("SVD");
    let root5 = 5f64.sqrt();
    for (got, want) in s.iter().zip([(root5 + 1.0) / 2.0, (root5 - 1.0) / 2.0]) {
        assert!((got / x - want).abs() < 1e-9, "{s:?}");
    }

    let sym = [2.0 * x, x, x, 2.0 * x];
    let (l, _) = eigen_hermitian(&dense(&sym, 2, 2)).expect("eigen");
    let mut l = l.as_slice().to_vec();
    l.sort_by(f64::total_cmp);
    assert!((l[0] / x - 1.0).abs() < 1e-9 && (l[1] / x - 3.0).abs() < 1e-9);

    let (q, r) = qr(&dense(&sym, 2, 2)).expect("QR");
    assert_orthonormal_columns(q.as_slice(), 2, 2, "subnormal QR");
    let back = matmul(q.as_slice(), r.as_slice(), 2, 2, 2);
    for (g, w) in back.iter().zip(&sym) {
        assert!((g - w).abs() <= 1e-9 * x, "{back:?}");
    }
}

// =============================================================================
// Hermitian eigendecomposition
// =============================================================================

fn check_eigen<S: ConjugateScalar + Debug>(what: &str, a: &[S], n: usize) -> Vec<S::Real> {
    let (l, v) = eigen_hermitian(&dense(a, n, n)).expect("a square matrix");
    let tol = slack::<S>(2 * n) * max_modulus(a);
    assert_orthonormal_columns(v.as_slice(), n, n, what);
    // A V = V diag(λ), column by column.
    let av = matmul(a, v.as_slice(), n, n, n);
    let vl: Vec<S> = v
        .as_slice()
        .iter()
        .enumerate()
        .map(|(t, &x)| x * l.as_slice()[t % n])
        .collect();
    assert_close(&av, &vl, tol, what);
    let mut values: Vec<S::Real> = l
        .as_slice()
        .iter()
        .map(|x| {
            let re = x.real_part();
            assert_eq!(*x, S::from_real(re), "{what}: an eigenvalue is real");
            re
        })
        .collect();
    values.sort_by(|x, y| x.partial_cmp(y).expect("finite eigenvalues"));
    values
}

/// `H diag(s) H` with a repeated value, a zero and both signs.
fn check_known_eigenvalues<T: Working>(scales: &[i32]) {
    let h = reflector::<T>(&[1.0, 2.0, -1.0, 3.0, 0.5, 1.5]);
    let s = [4.0, -2.0, 0.0, 4.0, 9.0, 1.0];
    let mut diag = vec![T::zero(); 36];
    for (i, &x) in s.iter().enumerate() {
        diag[i * 7] = lift(x);
    }
    let a = matmul(&matmul(&h, &diag, 6, 6, 6), &h, 6, 6, 6);
    // Rounding leaves the product symmetric only to `ε`; the input has to be Hermitian exactly.
    let half = lift::<T>(0.5);
    let a: Vec<T> = (0..36)
        .map(|t| (a[t] + a[(t % 6) * 6 + t / 6]) * half)
        .collect();
    for &k in scales {
        let p = lift::<T>(2f64.powi(k));
        let at: Vec<T> = a.iter().map(|&x| x * p).collect();
        let got = check_eigen(&format!("spectrum at 2^{k}"), &at, 6);
        let want: Vec<T> = [-2.0, 0.0, 1.0, 4.0, 4.0, 9.0]
            .iter()
            .map(|&x| lift::<T>(x) * p)
            .collect();
        assert_close(&got, &want, slack::<T>(12) * lift::<T>(9.0) * p, "spectrum");
    }
}

#[test]
fn test_eigenvalues_known_by_construction() {
    check_known_eigenvalues::<f32>(&[0, 70, 120, -70, -100]);
    check_known_eigenvalues::<f64>(&[0, 600, 1019, -600, -900]);
    check_known_eigenvalues::<Float106>(&[0, 600, -600]);
}

/// `diag(5) ⊕ [[2, 1], [1, 2]]` and its mirror image. One row is reduced already, so an
/// off-diagonal sum that does not visit every row reads the matrix as converged.
#[test]
fn test_a_matrix_with_one_row_already_diagonal_is_still_reduced() {
    for a in [
        [5.0, 0.0, 0.0, 0.0, 2.0, 1.0, 0.0, 1.0, 2.0],
        [2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 5.0],
    ] {
        let got = check_eigen("block diagonal", &a, 3);
        assert_close(&got, &[1.0, 3.0, 5.0], 1e-14, "block diagonal");
    }
}

#[test]
fn test_an_infinite_entry_does_not_come_back_as_a_finite_spectrum() {
    let inf = f64::INFINITY;
    let (l, _) = eigen_hermitian(&dense(&[1.0, inf, inf, 2.0], 2, 2)).expect("square");
    assert!(
        l.as_slice().iter().all(|x| !x.is_finite()),
        "{:?}",
        l.as_slice()
    );
}

// =============================================================================
// Complex matrices
// =============================================================================

type C = Complex<f64>;

fn complex_matrix(rng: &mut Lcg, len: usize) -> Vec<C> {
    (0..len)
        .map(|_| Complex::new(rng.next(), rng.next()))
        .collect()
}

#[test]
fn test_complex_qr_and_svd_laws() {
    let mut rng = Lcg(0x11EA_0003);
    for (m, n) in [(4usize, 4usize), (6, 3), (3, 6)] {
        let a = complex_matrix(&mut rng, m * n);
        for k in [0, 600, -600] {
            let p = C::from_real(2f64.powi(k));
            let at: Vec<C> = a.iter().map(|&x| x * p).collect();
            let what = format!("complex {m}x{n} at 2^{k}");
            check_qr(&what, &at, m, n);
            check_svd(&what, &at, m, n);
        }
    }
}

/// For Hermitian positive semi-definite `BᴴB` the eigenvalues are the squared singular values of
/// `B`: one-sided and two-sided Jacobi reach the same numbers by different sweeps.
#[test]
fn test_the_spectrum_of_the_gram_matrix_is_the_squared_singular_values() {
    let mut rng = Lcg(0x11EA_0004);
    let b = complex_matrix(&mut rng, 6 * 4);
    let mut gram = matmul(&adjoint(&b, 6, 4), &b, 4, 6, 4);
    for i in 0..4 {
        gram[i * 5] = C::from_real(gram[i * 5].real_part());
        for j in 0..i {
            gram[i * 4 + j] = gram[j * 4 + i].conjugate();
        }
    }
    for k in [0, 600, -600] {
        let p = 2f64.powi(k);
        let at: Vec<C> = gram.iter().map(|&x| x * C::from_real(p)).collect();
        let mut eig = check_eigen("Gram", &at, 4);
        eig.reverse();
        for (l, s) in eig.iter().zip(check_svd("B", &b, 6, 4)) {
            assert!((l / p - s * s).abs() < 1e-13, "{l} against {s}²");
        }
    }
}

// =============================================================================
// Cholesky and least squares
// =============================================================================

fn check_cholesky<S: ConjugateScalar + Debug>(a: &[S], n: usize) {
    let l = cholesky(&dense(a, n, n)).expect("positive definite");
    let l = l.as_slice();
    for i in 0..n {
        assert_eq!(l[i * n + i], S::from_real(l[i * n + i].real_part()));
        assert!(l[i * n + i].real_part() > S::Real::zero());
        for j in i + 1..n {
            assert_eq!(l[i * n + j], S::zero());
        }
    }
    let back = matmul(l, &adjoint(l, n, n), n, n, n);
    assert_close(&back, a, slack::<S>(n) * max_modulus(a), "L Lᴴ");
}

#[test]
fn test_cholesky_reconstructs_generated_positive_definite_matrices() {
    let mut rng = Lcg(0x11EA_0005);
    for n in [1usize, 3, 5, 8] {
        let b = complex_matrix(&mut rng, (n + 2) * n);
        let a = matmul(&adjoint(&b, n + 2, n), &b, n, n + 2, n);
        check_cholesky(&a, n);

        let r = rng.matrix((n + 2) * n);
        let lifted: Vec<Float106> = r.iter().map(|&x| lift(x)).collect();
        check_cholesky(&matmul(&adjoint(&r, n + 2, n), &r, n, n + 2, n), n);
        check_cholesky(
            &matmul(&adjoint(&lifted, n + 2, n), &lifted, n, n + 2, n),
            n,
        );
    }
}

/// The refusal names the first leading minor that is not positive.
#[test]
fn test_an_indefinite_matrix_is_rejected_at_its_first_non_positive_leading_minor() {
    // Leading minors 4, `4·3 − 2·2 = 8` and `4(3·2 − 25) − 2(4 − 5) + 1·(10 − 3) = −67`.
    let a = [4.0, 2.0, 1.0, 2.0, 3.0, 5.0, 1.0, 5.0, 2.0];
    assert!(matches!(
        cholesky(&dense(&a, 3, 3)),
        Err(LinearError(LinearErrorEnum::NotPositiveDefinite {
            at_index: 2
        }))
    ));
}

/// `Aᴴ(b − A x) = 0`, the normal equations, for an inconsistent right-hand side.
#[test]
fn test_the_complex_least_squares_residual_is_orthogonal_to_the_columns() {
    let mut rng = Lcg(0x11EA_0006);
    let (m, n) = (7usize, 4usize);
    let a = complex_matrix(&mut rng, m * n);
    let b = complex_matrix(&mut rng, m);
    let x = solve_least_squares(&dense(&a, m, n), &DenseVector::from_vec(b.clone()))
        .expect("full column rank");
    let ax = matmul(&a, x.as_slice(), m, n, 1);
    let residual: Vec<C> = b.iter().zip(&ax).map(|(&p, &q)| p - q).collect();
    assert!(max_modulus(&residual) > 0.1, "the system is inconsistent");
    let normal = matmul(&adjoint(&a, m, n), &residual, n, m, 1);
    assert!(max_modulus(&normal) < 1e-13, "{normal:?}");
}

/// `argmin ‖s·A x − t·b‖ = (t/s)·argmin ‖A x − b‖`, where `s²` leaves the exponent range.
#[test]
fn test_least_squares_is_homogeneous_at_scales_whose_squares_are_out_of_range() {
    // Fitting `2 − 3t + t²` at `t = 1..5` recovers the coefficients.
    let a: Vec<f64> = (1..=5)
        .flat_map(|t| [1.0, t as f64, (t * t) as f64])
        .collect();
    let b = [0.0, 0.0, 2.0, 6.0, 12.0];
    for (s, t) in [(-600, -600), (600, 600), (-600, 0), (600, 0), (3, 1)] {
        let (ps, pt) = (2f64.powi(s), 2f64.powi(t));
        let at: Vec<f64> = a.iter().map(|x| x * ps).collect();
        let bt: Vec<f64> = b.iter().map(|x| x * pt).collect();
        let x = solve_least_squares(&dense(&at, 5, 3), &DenseVector::from_vec(bt))
            .expect("full column rank");
        for (got, want) in x.as_slice().iter().zip([2.0, -3.0, 1.0]) {
            let got = got * ps / pt;
            assert!((got - want).abs() < 1e-9, "s = 2^{s}, t = 2^{t}: {got}");
        }
    }
}

// =============================================================================
// Entries whose reciprocal is not finite
// =============================================================================

/// The largest power of two whose reciprocal is not finite.
fn without_reciprocal<R: Working>() -> R {
    let two = R::one() + R::one();
    let mut x = R::one();
    while (R::one() / x).is_finite() {
        x /= two;
    }
    assert!(x > R::zero(), "the scalar has no such value");
    x
}

/// `tiny` is the first pivot of the QR, and the off-diagonal of the first pair the eigensolver
/// visits, next to entries of order one.
fn check_tiny_entries<S: ConjugateScalar<Real: Debug> + Debug>(what: &str, tiny: S) {
    let (o, z) = (S::one(), S::zero());
    let two = o + o;
    check_qr(what, &[tiny, o, o, two, two, o], 3, 2);
    check_svd(what, &[tiny, o, o, two, two, o], 3, 2);
    check_eigen(
        what,
        &[two, tiny, o, tiny.conjugate(), o, z, o, z, two + o],
        3,
    );
}

fn check_tiny_real<T: Working>(what: &str) {
    let tiny = without_reciprocal::<T>();
    check_tiny_entries(what, tiny);
    check_tiny_entries(what, -tiny);
}

#[test]
fn test_an_entry_without_a_finite_reciprocal_decomposes() {
    check_tiny_real::<f32>("f32");
    check_tiny_real::<f64>("f64");
    check_tiny_real::<BFloat16>("BFloat16");
    check_tiny_real::<Float106>("Float106");
}

#[test]
fn test_a_complex_entry_without_a_finite_reciprocal_decomposes() {
    let tiny = without_reciprocal::<f64>();
    check_tiny_entries("real part", Complex::new(tiny, 0.0));
    check_tiny_entries("imaginary part", Complex::new(0.0, -tiny));
}

/// The non-zero columns are the first eight coordinate vectors, in the odd positions, so the basis
/// can only be completed from the later ones.
fn check_late_completion<T: Working>(what: &str) {
    let (m, n) = (24, 16);
    let a: Vec<T> = (0..m * n)
        .map(|t| {
            let (i, j) = (t / n, t % n);
            lift(if j % 2 == 1 && i == j / 2 { 1.0 } else { 0.0 })
        })
        .collect();
    check_svd(what, &a, m, n);
}

#[test]
fn test_the_basis_is_completed_from_late_coordinate_vectors() {
    check_late_completion::<f32>("f32");
    check_late_completion::<f64>("f64");
    check_late_completion::<Float106>("Float106");
}

#[test]
fn test_a_nan_off_diagonal_does_not_come_back_as_a_finite_spectrum() {
    let nan = f64::NAN;
    for a in [
        vec![1.0, nan, nan, 2.0],
        vec![1.0, nan, 0.5, nan, 2.0, 0.0, 0.5, 0.0, 3.0],
    ] {
        let n = a.len().isqrt();
        if let Ok((values, _)) = eigen_hermitian(&dense(&a, n, n)) {
            assert!(
                values.as_slice().iter().any(|v| !v.is_finite()),
                "{values:?}"
            );
        }
    }
}

/// A Hadamard matrix of order 64 with its last column set to zero. Every coordinate vector has the
/// squared residual `1/64`, the smallest that the best candidate can have, and the missing column
/// of `U` is the removed one up to its sign.
fn check_completion_from_equal_residuals<T: Working>(what: &str) {
    let n = 64;
    let sign = |i: usize, j: usize| {
        if (i & j).count_ones().is_multiple_of(2) {
            1.0
        } else {
            -1.0
        }
    };
    let a: Vec<T> = (0..n * n)
        .map(|t| (t / n, t % n))
        .map(|(i, j)| lift(if j == n - 1 { 0.0 } else { sign(i, j) }))
        .collect();
    let (u, _, _) = svd_sorted(&dense(&a, n, n)).expect("SVD of a dense matrix");
    let column: Vec<T> = (0..n).map(|i| u.as_slice()[i * n + n - 1]).collect();
    let want: Vec<T> = (0..n)
        .map(|i| {
            lift::<T>(sign(i, n - 1) / 8.0) * lift(if column[0] < T::zero() { -1.0 } else { 1.0 })
        })
        .collect();
    assert_close(&column, &want, lift(1.0 / 64.0), what);
}

#[test]
fn test_the_basis_is_completed_from_equal_residuals() {
    check_completion_from_equal_residuals::<BFloat16>("BFloat16");
    check_completion_from_equal_residuals::<f32>("f32");
    check_completion_from_equal_residuals::<f64>("f64");
    check_completion_from_equal_residuals::<Float106>("Float106");
}
