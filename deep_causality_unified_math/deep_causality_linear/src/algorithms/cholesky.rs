/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Cholesky factorisation, and the least-squares solve built on it.
//!
//! # Why this is not in `solve`
//!
//! [`solve`](crate::algorithms::solve) factors a general square matrix by LU with partial pivoting.
//! Cholesky asks more of its input — Hermitian and positive definite — and gives more back: half the
//! arithmetic, no pivoting, and a factor whose diagonal being real and positive is itself the test
//! that the input qualified. Conflating them would mean either checking a property the general path
//! does not need or skipping a check this one depends on.
//!
//! # Positive-definiteness is discovered, not asserted
//!
//! There is no cheap test for positive-definiteness separate from the factorisation. The
//! factorisation *is* the test: the first diagonal entry whose radicand is non-positive is the
//! point at which the input is shown not to qualify, and [`LinearError::NotPositiveDefinite`]
//! carries that index.
//!
//! A matrix can be non-singular and still fail here — `diag(1, -1)` is invertible and indefinite —
//! so this is a distinct failure from [`LinearError::Singular`] and gets a distinct variant.
//!
//! # Hermitian, not merely symmetric
//!
//! Bounded on [`ConjugateScalar`], so a Hermitian complex matrix factors as `A = L Lᴴ`. Only the
//! lower triangle and the real part of the diagonal are read: a Hermitian matrix has a real
//! diagonal, and reading `A[i][i]` as complex would carry an imaginary part that the mathematics
//! says is zero into a square root that has no meaning for it.

use crate::algorithms::decomposition::flatten;
use crate::algorithms::kernels::{apply_scale, unit_scale};
use crate::errors::linear_error::LinearError;
use crate::traits::matrix_view::MatrixView;
use crate::types::dense_matrix::DenseMatrix;
use crate::types::dense_vector::DenseVector;
use alloc::vec::Vec;
use core::cmp::Ordering;
use deep_causality_algebra::{ConjugateScalar, Real};
use deep_causality_num::{One, Zero};

/// The real type carrying magnitudes for a scalar.
type Re<T> = <T as ConjugateScalar>::Real;

/// The Cholesky factor `L` of a Hermitian positive-definite matrix, so that `A = L Lᴴ`.
///
/// Lower-triangular with a real positive diagonal. The strict upper triangle is exact zero.
///
/// # Errors
///
/// [`LinearError::NotSquare`] if the matrix is not square.
///
/// [`LinearError::NotPositiveDefinite`] at the first diagonal position whose radicand is
/// non-positive — the point at which the input is shown not to qualify.
pub fn cholesky<M>(m: &M) -> Result<DenseMatrix<M::Scalar>, LinearError>
where
    M: MatrixView,
    M::Scalar: ConjugateScalar,
{
    let (rows, cols) = (m.rows(), m.cols());
    if rows != cols {
        return Err(LinearError::NotSquare((rows, cols)));
    }
    let n = rows;
    let a = flatten(m)?;
    let mut l = alloc::vec![M::Scalar::zero(); n * n];

    // Cholesky–Banachiewicz: row by row, each entry from the ones already written to its left.
    for i in 0..n {
        for j in 0..=i {
            // Σ_{k<j} L[i][k] · conj(L[j][k]).
            let mut sum = M::Scalar::zero();
            for k in 0..j {
                sum += l[i * n + k] * l[j * n + k].conjugate();
            }
            if i == j {
                // The diagonal of a Hermitian matrix is real, and so is the accumulated sum at this
                // position — taking the real part is reading what is there, not discarding.
                let radicand = a[i * n + i].real_part() - sum.real_part();
                if radicand <= Re::<M::Scalar>::zero() {
                    return Err(LinearError::NotPositiveDefinite(i));
                }
                l[i * n + j] = <M::Scalar as ConjugateScalar>::from_real(radicand.sqrt());
            } else {
                l[i * n + j] = (a[i * n + j] - sum) / l[j * n + j];
            }
        }
    }

    Ok(DenseMatrix::from_vec(l, n, n).expect("built from the shape"))
}

/// The least-squares solution of `A x ≈ b` by the normal equations, factored with Cholesky.
///
/// Returns the `x` minimising `‖A x − b‖₂` for an overdetermined `A` of `m × n` with `m ≥ n` and
/// full column rank.
///
/// # The normal equations square the condition number
///
/// `AᴴA` has the condition number of `A` squared, so this loses roughly half the available digits
/// against a QR-based least squares. It is the method the tensor crate's
/// `solve_least_squares_cholsky` has always used — the name says so — and this is where that body
/// now lives. A caller wanting the better-conditioned route should factor with [`qr`](crate::qr)
/// and back-substitute.
///
/// # Errors
///
/// [`LinearError::LengthMismatch`] if `b`'s length is not `A`'s row count.
///
/// [`LinearError::NotPositiveDefinite`] if `AᴴA` is not positive definite, which for a real `A`
/// means the columns are linearly dependent — a rank-deficient least-squares problem has no unique
/// solution, and this is where that shows up.
pub fn solve_least_squares<M>(
    a: &M,
    b: &DenseVector<M::Scalar>,
) -> Result<DenseVector<M::Scalar>, LinearError>
where
    M: MatrixView,
    M::Scalar: ConjugateScalar,
{
    let (rows, cols) = (a.rows(), a.cols());
    if b.len() != rows {
        return Err(LinearError::LengthMismatch(rows, b.len()));
    }
    let n = cols;
    let mut flat = flatten(a)?;
    // The normal equations square the entries, so they are formed from `s·A` at unit scale. If `y`
    // minimises `‖(s·A) y − t·b‖` then `x = (s/t)·y` minimises `‖A x − b‖`.
    let scale = unit_scale(&flat);
    apply_scale(&mut flat, scale);

    // AᴴA, an n × n Hermitian matrix. Formed directly rather than by transposing and multiplying,
    // which would allocate the transpose for nothing.
    let mut ata = alloc::vec![M::Scalar::zero(); n * n];
    for i in 0..n {
        for j in 0..n {
            let mut acc = M::Scalar::zero();
            for k in 0..rows {
                acc += flat[k * n + i].conjugate() * flat[k * n + j];
            }
            ata[i * n + j] = acc;
        }
    }
    let l = cholesky(&DenseMatrix::from_vec(ata, n, n).expect("built from the shape"))?;
    let lf = l.as_slice();

    let mut rhs = b.as_slice().to_vec();
    let rhs_scale = unit_scale(&rhs);
    apply_scale(&mut rhs, rhs_scale);

    // Aᴴb.
    let mut x = alloc::vec![M::Scalar::zero(); n];
    for (i, slot) in x.iter_mut().enumerate() {
        let mut acc = M::Scalar::zero();
        for k in 0..rows {
            acc += flat[k * n + i].conjugate() * rhs[k];
        }
        *slot = acc;
    }
    // A product that underflows is below the rounding of an entry of `Aᴴb` that is not itself close
    // to the smallest positive value. At unit scale none overflows.
    let zero = Re::<M::Scalar>::zero();
    let eps = Re::<M::Scalar>::epsilon();
    if x.iter().any(|entry| entry.modulus() * eps == zero) {
        let a = flatten(a)?;
        let least = smallest_scaled(&a, scale) * smallest_scaled(b.as_slice(), rhs_scale);
        if least * eps == zero {
            let x = solve_term_by_term(&a, b.as_slice(), lf, scale, n);
            return Ok(DenseVector::from_vec(x));
        }
    }
    substitute(lf, &mut x);
    let ratio = scale / rhs_scale;
    if ratio.is_finite() && ratio > zero {
        apply_scale(&mut x, ratio);
    } else {
        // The ratio leaves the exponent range and `x` need not.
        apply_scale(&mut x, scale);
        apply_scale(&mut x, Re::<M::Scalar>::one() / rhs_scale);
    }

    Ok(DenseVector::from_vec(x))
}

/// The smallest non-zero entry modulus times `scale`, at most one. An entry that the scale takes to
/// zero counts, and gives zero.
fn smallest_scaled<T: ConjugateScalar>(data: &[T], scale: Re<T>) -> Re<T> {
    let zero = Re::<T>::zero();
    let least = data.iter().fold(Re::<T>::one() / scale, |least, x| {
        let modulus = x.modulus();
        if modulus < least && modulus > zero {
            modulus
        } else {
            least
        }
    });
    least * scale
}

/// The least-squares solution as the sum of its terms `conj(a[k][i]) · b[k] · (AᴴA)⁻¹ eᵢ`, each
/// multiplied out at its own scale.
///
/// No one scale serves entries of `b`, or of a column of `A`, that are further apart than the
/// exponent range. A term is in range here wherever its value is. `l` is the factor of the normal
/// matrix of `scale · A`.
fn solve_term_by_term<T: ConjugateScalar>(
    a: &[T],
    b: &[T],
    l: &[T],
    scale: Re<T>,
    n: usize,
) -> Vec<T> {
    let one = Re::<T>::one();
    // The column of the inverse is taken times `ε`: a pivot of the smallest positive value has a
    // reciprocal outside the type, and `ε` times that reciprocal is inside it.
    let eps = Re::<T>::epsilon();
    let mut x = alloc::vec![T::zero(); n];
    for i in 0..n {
        let mut column = alloc::vec![T::zero(); n];
        column[i] = T::from_real(eps);
        substitute(l, &mut column);
        for (row, &rhs) in a.chunks_exact(n).zip(b) {
            let entry = row[i].conjugate();
            if entry == T::zero() || rhs == T::zero() {
                continue;
            }
            let (entry_scale, rhs_scale) = (unit_scale(&[entry]), unit_scale(&[rhs]));
            let product = (entry * T::from_real(entry_scale)) * (rhs * T::from_real(rhs_scale));
            // `(AᴴA)⁻¹` is `scale²` times the inverse that `l` factors.
            let mut factors = [scale, scale, one / entry_scale, one / rhs_scale, one / eps];
            factors.sort_by(|p, q| p.partial_cmp(q).unwrap_or(Ordering::Equal));
            for (slot, &c) in x.iter_mut().zip(&column) {
                *slot += scale_in_balance(c * product, &factors);
            }
        }
    }
    x
}

/// Multiplies by ascending positive factors, taking the largest one left while the product is below
/// one and the smallest one left otherwise. A partial product then leaves the exponent range only
/// where the whole product does.
fn scale_in_balance<T: ConjugateScalar>(value: T, factors: &[Re<T>]) -> T {
    let mut value = value;
    let mut rest = factors.iter();
    while let Some(&factor) = if value.modulus() < Re::<T>::one() {
        rest.next_back()
    } else {
        rest.next()
    } {
        value *= T::from_real(factor);
    }
    value
}

/// Solves `L Lᴴ x = v` in place, for a row-major lower-triangular `l`.
fn substitute<T: ConjugateScalar>(l: &[T], v: &mut [T]) {
    let n = v.len();
    // L z = v by forward substitution.
    for i in 0..n {
        let mut sum = T::zero();
        for j in 0..i {
            sum += l[i * n + j] * v[j];
        }
        v[i] = (v[i] - sum) / l[i * n + i];
    }
    // Lᴴ x = z by backward substitution. `Lᴴ[i][j]` is `conj(L[j][i])`, read from the factor rather
    // than from a transpose built to hold it.
    for i in (0..n).rev() {
        let mut sum = T::zero();
        for j in (i + 1)..n {
            sum += l[j * n + i].conjugate() * v[j];
        }
        v[i] = (v[i] - sum) / l[i * n + i].conjugate();
    }
}
