/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::{GaugeGroup, LinkVariable, LinkVariableError};
use deep_causality_algebra::{ComplexField, Field, RealField};
use deep_causality_num::FromPrimitive;
use std::fmt::Debug;
use std::marker::PhantomData;

impl<
    G: GaugeGroup,
    M: Field + Copy + Default + PartialOrd + Debug,
    R: RealField + FromPrimitive + deep_causality_num::ToPrimitive,
> LinkVariable<G, M, R>
{
    /// Hermitian conjugate U†.
    ///
    /// For real matrices, this is the transpose.
    /// For complex matrices, this is transpose + complex conjugate.
    pub fn dagger(&self) -> Self
    where
        M: ComplexField<R>,
        R: RealField,
    {
        let n = G::matrix_dim();
        let slice = self.data.as_slice();
        let mut result = vec![M::default(); n * n];

        for i in 0..n {
            for j in 0..n {
                result[j * n + i] = slice[i * n + j].conjugate();
            }
        }

        Self {
            data: result,
            _gauge: PhantomData,
            _scalar: PhantomData,
        }
    }

    /// Group multiplication: self * other.
    ///
    /// Standard matrix multiplication for group elements.
    ///
    /// # Arguments
    ///
    /// * `other` - The matrix to multiply with (on the right)
    ///
    /// # Returns
    ///
    /// The product $U \cdot V$.
    pub fn mul(&self, other: &Self) -> Self
    where
        M: Field,
    {
        let data = matrix_product(&self.data, &other.data, G::matrix_dim());

        Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        }
    }

    /// Matrix addition: self + other.
    pub fn add(&self, other: &Self) -> Self
    where
        M: Field,
    {
        let n = G::matrix_dim();
        let a = self.data.as_slice();
        let b = other.data.as_slice();
        let mut result = vec![M::default(); n * n];

        for i in 0..(n * n) {
            result[i] = a[i] + b[i];
        }

        Self {
            data: result,
            _gauge: PhantomData,
            _scalar: PhantomData,
        }
    }

    /// Scalar multiplication: α * self.
    pub fn scale(&self, alpha: &M) -> Self
    where
        M: Field,
    {
        let n = G::matrix_dim();
        let a = self.data.as_slice();
        let mut result = vec![M::default(); n * n];

        for i in 0..(n * n) {
            result[i] = *alpha * a[i];
        }

        Self {
            data: result,
            _gauge: PhantomData,
            _scalar: PhantomData,
        }
    }

    /// Trace of the matrix: Tr(U) = Σ_i U_ii.
    pub fn trace(&self) -> M
    where
        M: Field,
    {
        let n = G::matrix_dim();
        let slice = self.data.as_slice();
        let mut sum = M::default();

        for i in 0..n {
            sum = sum + slice[i * n + i];
        }
        sum
    }

    /// Real part of trace (for action computation with real scalars).
    ///
    /// Returns the real component R of the trace.
    #[inline]
    pub fn re_trace(&self) -> R
    where
        M: ComplexField<R>,
        R: RealField,
    {
        self.trace().real()
    }

    /// Frobenius norm squared: ||U||²_F = Tr(U†U) = Σ_{ij} |U_ij|².
    ///
    /// For real matrices: Σ_{ij} U_ij².
    /// For complex matrices: Σ_{ij} |z_ij|² (returns R).
    pub fn frobenius_norm_sq(&self) -> R
    where
        M: ComplexField<R>,
        R: RealField,
    {
        let slice = self.data.as_slice();
        let mut sum = R::zero();

        for val in slice {
            // Use norm_sqr() to get real-valued squared norm |z|^2
            sum += val.norm_sqr();
        }
        sum
    }

    /// Project to a unitary gauge group using polar decomposition.
    ///
    /// Each diagonal block M that [`GaugeGroup::block_dims`] names is replaced by the unitary
    /// factor U = M (M†M)^{-1/2}, the closest unitary matrix to M in Frobenius norm. A block of
    /// size `n >= 2` is then divided by det^{1/n}, which puts it in SU(n); a block of size one is
    /// a U(1) factor and keeps its phase. A block of zeros projects to the identity. The entries
    /// outside the blocks do not enter the result and are zero in it.
    ///
    /// The input is divided by its largest component and then by its Frobenius norm, so the result
    /// does not depend on the scale of the input. The Newton–Schulz iteration maps each singular
    /// value σ to σ(3 − σ²)/2, so a zero singular value stays zero and a rank-deficient input has
    /// no unitary limit. Convergence is quadratic: the step taken from a residual
    /// `‖X†X − I‖_F < √ε` leaves one of order `ε`, the working precision of `R`, and is the last.
    ///
    /// # Returns
    ///
    /// The projected group element.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::InvalidDimension` if `G::matrix_dim()` is zero.
    /// Returns `LinkVariableError::NumericalError` if [`GaugeGroup::IS_UNITARY`] is false, if a
    /// numeric constant does not convert to `R`, or if the residual of a block is not below `√ε`
    /// after 50 iterations: the block is singular, too ill-conditioned, or not finite.
    pub fn project_sun(&self) -> Result<Self, LinkVariableError>
    where
        M: ComplexField<R>,
        R: RealField,
    {
        let n = G::matrix_dim();
        if n == 0 {
            return Err(LinkVariableError::InvalidDimension(n));
        }
        require_unitary::<G>()?;

        let mut data = vec![M::zero(); n * n];
        for (start, size) in blocks::<G>() {
            let block: Vec<M> = block_entries(n, start, size)
                .map(|at| self.data[at])
                .collect();
            let projected = project_block::<M, R>(&block, size)?;
            for (at, value) in block_entries(n, start, size).zip(projected) {
                data[at] = value;
            }
        }

        Ok(Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        })
    }

    /// The orthogonal projection of the matrix onto the Lie algebra of a unitary gauge group.
    ///
    /// The callers have a plaquette or a staple, which only a group with
    /// [`GaugeGroup::IS_UNITARY`] has.
    ///
    /// In every block of size `n >= 2` this is the anti-Hermitian traceless part
    /// `(U − U†)/2 − Tr(U − U†)/(2n)`. The Lie algebra of a U(1) factor is the imaginary line, so
    /// a block of size one keeps its trace. The entries outside the blocks are zero.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::NumericalError` if a block size does not convert to `R`.
    pub(crate) fn lie_algebra_part(&self) -> Result<Self, LinkVariableError>
    where
        M: ComplexField<R>,
        R: RealField,
    {
        let n = G::matrix_dim();
        let half = R::one() / (R::one() + R::one());
        let mut data = vec![M::zero(); n * n];

        for (start, size) in blocks::<G>() {
            for i in start..start + size {
                for j in start..start + size {
                    let difference = self.data[i * n + j] - self.data[j * n + i].conjugate();
                    data[i * n + j] =
                        M::from_re_im(half * difference.real(), half * difference.imag());
                }
            }
            if size >= 2 {
                let diagonal = || (start..start + size).map(|i| i * n + i);
                let trace = diagonal().fold(M::zero(), |sum, at| sum + data[at]);
                let mean = trace / M::from_re_im(real_from_usize(size)?, R::zero());
                for at in diagonal() {
                    data[at] = data[at] - mean;
                }
            }
        }

        Ok(Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        })
    }

    /// Determinant of the `N x N` matrix.
    ///
    /// Closed forms for `N <= 3`. Above that, LU elimination with partial pivoting: at each
    /// column the row with the largest `|z|²` becomes the pivot, the determinant is the product
    /// of the pivots, and each row swap negates it. A column with no non-zero pivot candidate
    /// makes the determinant exactly zero. `N = 0` gives one, the empty product.
    pub fn determinant(&self) -> M
    where
        M: ComplexField<R>,
    {
        block_determinant::<M, R>(self.as_slice(), G::matrix_dim())
    }
}

/// An error unless the matrices of `G` are unitary.
///
/// Guards the operations that project to SU(n) or U(1) blocks and those that take `U†` for `U⁻¹`.
pub(crate) fn require_unitary<G: GaugeGroup>() -> Result<(), LinkVariableError> {
    if G::IS_UNITARY {
        Ok(())
    } else {
        Err(LinkVariableError::NumericalError(format!(
            "{} is not a unitary group: its links have no SU(n) projection, and U† is not U⁻¹",
            G::name()
        )))
    }
}

/// The offset and the size of every diagonal block of the matrices of `G`.
pub(super) fn blocks<G: GaugeGroup>() -> impl Iterator<Item = (usize, usize)> {
    G::block_dims().scan(0, |next, size| {
        let start = *next;
        *next += size;
        Some((start, size))
    })
}

/// The row-major positions in an `n x n` matrix of the diagonal block at `start`.
fn block_entries(n: usize, start: usize, size: usize) -> impl Iterator<Item = usize> {
    (start..start + size).flat_map(move |i| (start..start + size).map(move |j| i * n + j))
}

/// `value` in the scalar type `R`.
fn real_from_usize<R: FromPrimitive>(value: usize) -> Result<R, LinkVariableError> {
    R::from_usize(value).ok_or_else(|| {
        LinkVariableError::NumericalError(format!(
            "Cannot represent dimension {value} as underlying real type"
        ))
    })
}

/// The product of two row-major `n x n` matrices.
fn matrix_product<M: Field + Copy>(a: &[M], b: &[M], n: usize) -> Vec<M> {
    let mut product = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            product.push((0..n).fold(M::zero(), |sum, k| sum + a[i * n + k] * b[k * n + j]));
        }
    }
    product
}

/// Projects one row-major `n x n` block to SU(n), or to U(1) for `n = 1`.
///
/// See [`LinkVariable::project_sun`] for the method and the errors.
fn project_block<M, R>(block: &[M], n: usize) -> Result<Vec<M>, LinkVariableError>
where
    M: ComplexField<R> + Copy,
    R: RealField + FromPrimitive,
{
    // Newton–Schulz steps allowed to reach the residual √ε.
    const MAX_STEPS: usize = 50;

    // The largest component in modulus. A NaN component wins, so it reaches the iteration and
    // fails the convergence test instead of being skipped.
    let magnitude = block
        .iter()
        .flat_map(|z| [z.real().abs(), z.imag().abs()])
        .fold(R::zero(), |m, c| if c.is_nan() || c > m { c } else { m });

    if magnitude == R::zero() {
        return Ok((0..n * n)
            .map(|at| {
                if at / n == at % n {
                    M::one()
                } else {
                    M::zero()
                }
            })
            .collect());
    }

    // Dividing by the largest component keeps the squares in the Frobenius norm in range.
    let mut x: Vec<M> = block
        .iter()
        .map(|z| M::from_re_im(z.real() / magnitude, z.imag() / magnitude))
        .collect();

    // Normalize by Frobenius norm for numerical stability: every singular value is at most 1.
    let norm_sq = x.iter().fold(R::zero(), |sum, z| sum + z.norm_sqr());
    let inv_norm = M::from_re_im(R::one() / norm_sq.sqrt(), R::zero());
    x.iter_mut().for_each(|z| *z = inv_norm * *z);

    let two = R::one() + R::one();
    let three = M::from_re_im(two + R::one(), R::zero());
    let half = M::from_re_im(R::one() / two, R::zero());

    let mut converged = false;
    // The residual is tested before every step and once more after the last of `MAX_STEPS`. The
    // step that follows a passed test brings the residual from √ε to the working precision.
    for step in 0..=MAX_STEPS {
        let x_dag: Vec<M> = (0..n * n)
            .map(|at| x[(at % n) * n + at / n].conjugate())
            .collect();
        let xdx = matrix_product(&x_dag, &x, n);
        converged = identity_deviation::<M, R>(&xdx, n) < R::epsilon();
        if !converged && step == MAX_STEPS {
            break;
        }

        // X_{k+1} = X (3I − X†X) / 2
        let factor: Vec<M> = xdx
            .iter()
            .enumerate()
            .map(|(at, z)| {
                if at / n == at % n {
                    three - *z
                } else {
                    M::zero() - *z
                }
            })
            .collect();
        x = matrix_product(&x, &factor, n);
        x.iter_mut().for_each(|z| *z = half * *z);

        if converged {
            break;
        }
    }

    // A rank-deficient input keeps a residual of at least one per missing direction, and a
    // non-finite one a NaN residual; both end here, before det^{1/n} is taken of a determinant
    // near zero.
    if !converged {
        return Err(LinkVariableError::NumericalError(
            "SU(N) projection did not converge: the input is singular, too \
             ill-conditioned, or not finite"
                .to_string(),
        ));
    }

    // U(1) is the unit circle: dividing its element by the determinant would leave one.
    if n >= 2 {
        // det = e^{iθ} for a unitary matrix, so det^{-1/n} = e^{-iθ/n}.
        let theta = block_determinant::<M, R>(&x, n).arg();
        let correction = M::from_polar(R::one(), -(theta / real_from_usize(n)?));
        x.iter_mut().for_each(|z| *z = correction * *z);
    }

    Ok(x)
}

/// Determinant of the row-major `n x n` matrix `s`; see [`LinkVariable::determinant`].
fn block_determinant<M, R>(s: &[M], n: usize) -> M
where
    M: ComplexField<R> + Copy,
    R: RealField,
{
    match n {
        0 => M::one(),
        1 => s[0],
        2 => {
            // | a b |
            // | c d |
            // det = ad - bc
            let a = s[0];
            let b = s[1];
            let c = s[2];
            let d = s[3];
            a * d - b * c
        }
        3 => {
            // Rule of Sarrus
            let m00 = s[0];
            let m01 = s[1];
            let m02 = s[2];
            let m10 = s[3];
            let m11 = s[4];
            let m12 = s[5];
            let m20 = s[6];
            let m21 = s[7];
            let m22 = s[8];

            let term1 = m00 * m11 * m22;
            let term2 = m01 * m12 * m20;
            let term3 = m02 * m10 * m21;

            let term4 = m02 * m11 * m20;
            let term5 = m01 * m10 * m22;
            let term6 = m00 * m12 * m21;

            term1 + term2 + term3 - term4 - term5 - term6
        }
        _ => lu_determinant::<M, R>(s.to_vec(), n),
    }
}

/// Determinant of the row-major `n x n` matrix `work` by LU elimination with partial pivoting.
fn lu_determinant<M, R>(mut work: Vec<M>, n: usize) -> M
where
    M: ComplexField<R> + Copy,
    R: RealField,
{
    let mut det = M::one();
    for col in 0..n {
        // The row at or below `col` whose entry in this column has the largest modulus. A NaN
        // modulus wins, so a NaN entry propagates into the determinant instead of the column
        // reading as all zero.
        let (pivot_row, pivot_norm) = (col..n).map(|r| (r, work[r * n + col].norm_sqr())).fold(
            (col, R::zero()),
            |best, cand| {
                if !best.1.is_nan() && (cand.1.is_nan() || cand.1 > best.1) {
                    cand
                } else {
                    best
                }
            },
        );
        if pivot_norm <= R::zero() {
            return M::zero();
        }
        if pivot_row != col {
            for c in 0..n {
                work.swap(col * n + c, pivot_row * n + c);
            }
            det = M::zero() - det;
        }
        let head = work[col * n + col];
        det = det * head;
        for r in (col + 1)..n {
            let factor = work[r * n + col] / head;
            for c in col..n {
                work[r * n + c] = work[r * n + c] - factor * work[col * n + c];
            }
        }
    }
    det
}

/// `‖X − I‖_F²` of the row-major `n x n` matrix `x`.
fn identity_deviation<M, R>(x: &[M], n: usize) -> R
where
    M: ComplexField<R> + Copy,
    R: RealField,
{
    x.iter().enumerate().fold(R::zero(), |sum, (at, z)| {
        let difference = if at / n == at % n { *z - M::one() } else { *z };
        sum + difference.norm_sqr()
    })
}
