/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Quantum Chromodynamics (QCD) kernels for SU(3) gauge theory.
//!
//! Provides fundamental QCD operations including:
//! - Gell-Mann matrices (SU(3) generators)
//! - Structure constants (f^{abc})
//! - Covariant derivative
//! - Wilson loop (confinement order parameter)
//! - Confinement potential (string tension)
//! - Running coupling (asymptotic freedom)
//!
//! All kernels are generic over a real field `R: RealField`. The `f64`-defined
//! numeric constants (½, 3, 11, …) are cast into `R` via [`crate::real_from_f64`].

use crate::PhysicsError;
use crate::real_from_f64;
use alloc::{format, vec, vec::Vec};
use deep_causality_algebra::RealField;
use deep_causality_linear::{DenseMatrix, eigen_hermitian};
use deep_causality_num::FromPrimitive;
use deep_causality_num_complex::Complex;

// ============================================================================
// Constants: Gell-Mann Matrices
// ============================================================================

/// The real parts of the 8 Gell-Mann matrices λ^a (a = 1..8), generators of SU(3).
///
/// Returns 8 matrices, each 3x3 in row-major order.
///
/// λ_2, λ_5 and λ_7 are purely imaginary, so their entries here are all zero. The set returned
/// does not span the algebra; [`covariant_derivative_kernel`] applies all eight generators.
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Physical Review D 110,
///   030001 (2024), Sec. 47, Eq. 47.7.
pub fn gell_mann_matrices<R: RealField + FromPrimitive>() -> [[R; 9]; 8] {
    let zero = R::zero();
    let one = R::one();

    // λ_1: off-diagonal in (1,2) positions
    let lambda1 = [zero, one, zero, one, zero, zero, zero, zero, zero];

    // λ_2: purely imaginary, on (1,2)
    let lambda2 = [zero; 9];

    // λ_3: diagonal (1, -1, 0)
    let lambda3 = [one, zero, zero, zero, -one, zero, zero, zero, zero];

    // λ_4: off-diagonal in (1,3) positions
    let lambda4 = [zero, zero, one, zero, zero, zero, one, zero, zero];

    // λ_5: purely imaginary, on (1,3)
    let lambda5 = [zero; 9];

    // λ_6: off-diagonal in (2,3) positions
    let lambda6 = [zero, zero, zero, zero, zero, one, zero, one, zero];

    // λ_7: purely imaginary, on (2,3)
    let lambda7 = [zero; 9];

    // λ_8: diagonal (1, 1, -2) / sqrt(3)
    let inv_sqrt3 = one / real_from_f64::<R>(3.0).sqrt();
    let lambda8 = [
        inv_sqrt3,
        zero,
        zero,
        zero,
        inv_sqrt3,
        zero,
        zero,
        zero,
        real_from_f64::<R>(-2.0) * inv_sqrt3,
    ];

    [
        lambda1, lambda2, lambda3, lambda4, lambda5, lambda6, lambda7, lambda8,
    ]
}

// ============================================================================
// Constants: SU(3) Structure Constants
// ============================================================================

/// Returns the totally antisymmetric SU(3) structure constants f^{abc}.
///
/// Non-zero values (and their antisymmetric permutations):
/// - f^{123} = 1
/// - f^{147} = f^{165} = f^{246} = f^{257} = f^{345} = f^{376} = 1/2
/// - f^{458} = f^{678} = √3/2
///
/// Returns: Function that computes f^{abc} for given indices (1-indexed).
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Physical Review D 110,
///   030001 (2024), Sec. 47, the table below Eq. 47.8.
pub fn structure_constant<R: RealField + FromPrimitive>(a: usize, b: usize, c: usize) -> R {
    // Canonical non-zero structure constants (1-indexed in physics convention)
    // We convert to 0-indexed internally
    let half = real_from_f64::<R>(0.5);
    let sqrt3_half = real_from_f64::<R>(3.0).sqrt() * half;

    // Normalize to sorted order with sign tracking for antisymmetry
    let mut indices = [a, b, c];
    let mut sign = R::one();

    // Bubble sort with sign tracking
    for i in 0..2 {
        for j in 0..2 - i {
            if indices[j] > indices[j + 1] {
                indices.swap(j, j + 1);
                sign = -sign;
            }
        }
    }

    let [i, j, k] = indices;

    // Non-zero structure constants (1-indexed)
    let value = match (i, j, k) {
        (1, 2, 3) => R::one(),
        (1, 4, 7) => half,
        (1, 5, 6) => -half, // Note sign
        (2, 4, 6) => half,
        (2, 5, 7) => half,
        (3, 4, 5) => half,
        (3, 6, 7) => -half, // Note sign
        (4, 5, 8) => sqrt3_half,
        (6, 7, 8) => sqrt3_half,
        _ => R::zero(),
    };

    sign * value
}

/// Returns all non-zero structure constants as a list of (a, b, c, f^abc).
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Physical Review D 110,
///   030001 (2024), Sec. 47, the table below Eq. 47.8.
pub fn all_structure_constants<R: RealField + FromPrimitive>() -> Vec<(usize, usize, usize, R)> {
    let half = real_from_f64::<R>(0.5);
    let sqrt3_half = real_from_f64::<R>(3.0).sqrt() * half;

    vec![
        (1, 2, 3, R::one()),
        (1, 4, 7, half),
        (1, 6, 5, half), // Permutation of (1,5,6)
        (2, 4, 6, half),
        (2, 5, 7, half),
        (3, 4, 5, half),
        (3, 7, 6, half), // Permutation of (3,6,7)
        (4, 5, 8, sqrt3_half),
        (6, 7, 8, sqrt3_half),
    ]
}

// ============================================================================
// Kernels
// ============================================================================

/// Computes the gauge covariant derivative: $D_\mu \psi = \partial_\mu \psi + i g A_\mu \psi$.
///
/// For SU(3), $A_\mu = A_\mu^a T^a$ where $T^a = \lambda^a / 2$.
///
/// # Arguments
/// * `psi` - Field value (color triplet, 3 complex components = 6 real values).
/// * `psi_gradient` - Ordinary derivative $\partial_\mu \psi$ (4 spacetime × 6 color = 24 values).
/// * `gluon_field` - Gluon potential $A_\mu^a$ (4 spacetime × 8 color = 32 values).
/// * `coupling` - QCD coupling constant $g$.
///
/// # Returns
/// * `Ok(Vec<R>)` - Covariant derivative $D_\mu \psi$ (4 × 6 = 24 values).
///
/// # Errors
/// * `DimensionMismatch` - An argument of the wrong length.
/// * `NumericalInstability` - A non-finite result.
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Physical Review D 110,
///   030001 (2024), Sec. 9, Eq. 9.1.
pub fn covariant_derivative_kernel<R>(
    psi: &[R],          // 6 values: (Re, Im) for each color
    psi_gradient: &[R], // 24 values: 4 spacetime × 6 color
    gluon_field: &[R],  // 32 values: 4 spacetime × 8 color adjoint
    coupling: R,
) -> Result<Vec<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    // Validate input dimensions
    if psi.len() != 6 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Psi must have 6 components (3 complex), got {}",
            psi.len()
        )));
    }
    if psi_gradient.len() != 24 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Psi gradient must have 24 components, got {}",
            psi_gradient.len()
        )));
    }
    if gluon_field.len() != 32 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Gluon field must have 32 components, got {}",
            gluon_field.len()
        )));
    }

    let zero = R::zero();
    let half = real_from_f64::<R>(0.5);
    let matrices = gell_mann_matrices::<R>();
    let mut result = vec![zero; 24];

    // For each spacetime direction mu
    for mu in 0..4 {
        // Start with ordinary derivative
        for c in 0..6 {
            result[mu * 6 + c] = psi_gradient[mu * 6 + c];
        }

        // Add gauge term: i * g * A_mu^a * (lambda^a / 2) * psi
        // The generators with a real matrix: every one but λ_2, λ_5 and λ_7.
        for a in 0..8 {
            let a_mu_a = gluon_field[mu * 8 + a];
            let lambda = &matrices[a];

            // Matrix-vector multiply (lambda/2) * psi
            // For real matrices acting on complex vector
            for i in 0..3 {
                for j in 0..3 {
                    let m_ij = lambda[i * 3 + j] * half; // T^a = λ^a / 2
                    if m_ij != zero {
                        // Multiply complex: (0 + i * g * A * m_ij) * psi[j]
                        // = i * g * A * m_ij * (psi_re + i * psi_im)
                        // = i * g * A * m_ij * psi_re - g * A * m_ij * psi_im
                        let psi_re = psi[j * 2];
                        let psi_im = psi[j * 2 + 1];
                        let factor = coupling * a_mu_a * m_ij;

                        // Re part: -g * A * m * psi_im
                        result[mu * 6 + i * 2] -= factor * psi_im;
                        // Im part: +g * A * m * psi_re
                        result[mu * 6 + i * 2 + 1] += factor * psi_re;
                    }
                }
            }
        }

        // λ_2, λ_5 and λ_7 have the entry -i at (p, q) and +i at (q, p), so i * g * A * λ/2 is
        // the real rotation by g * A / 2 in the (p, q) plane of color.
        for (a, p, q) in [(1, 0, 1), (4, 0, 2), (6, 1, 2)] {
            let factor = coupling * gluon_field[mu * 8 + a] * half;
            for part in 0..2 {
                result[mu * 6 + p * 2 + part] += factor * psi[q * 2 + part];
                result[mu * 6 + q * 2 + part] -= factor * psi[p * 2 + part];
            }
        }
    }

    // Check for numerical issues
    if result.iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite result in covariant derivative".into(),
        ));
    }

    Ok(result)
}

/// Computes the real part of the Wilson loop trace without path ordering.
///
/// The Wilson loop is $W(C) = \text{Tr}[\mathcal{P} \exp(i g \oint_C A_\mu dx^\mu)]$. This kernel
/// drops the path ordering $\mathcal{P}$ and returns
/// $\text{Re} \, \text{Tr}[\exp(i H)]$ with $H = \sum_a h_a \lambda_a / 2$ and
/// $h_a = g \sum_i A_i^a \Delta x_i$. That is the Wilson loop when the segments' fields commute.
/// The trace of an SU(3) matrix is complex in general; the imaginary part is not returned.
///
/// $H$ is Hermitian, so the result is $\sum_k \cos q_k$ over its eigenvalues $q_k$. For small
/// $|h|$ it is $3 - |h|^2 / 4$.
///
/// # Arguments
/// * `gluon_values` - Component of the gluon field along each path segment (N segments × 8 color).
/// * `path_lengths` - Signed length of each path segment (N values).
/// * `coupling` - QCD coupling constant $g$.
///
/// # Returns
/// * `Ok(R)` - A value in $[-3/2, 3]$, up to rounding; 3 for a trivial loop. The eigenvalues are
///   phases, so the absolute error grows with $|h|$, to about $6 |h| \epsilon$ with $\epsilon$ the
///   machine epsilon of `R`.
///
/// # Errors
/// * `DimensionMismatch` - If there are not 8 gluon values for each segment.
/// * `NumericalInstability` - If an argument or a sum $h_a$ is not finite, or $|h| \epsilon$ exceeds
///   $\sqrt{3} / 8$, where rounding can shift the phases by a radian.
///
/// # References
/// * Wilson, K. G., "Confinement of quarks," Physical Review D 10, 2445 (1974).
pub fn wilson_loop_kernel<R>(
    gluon_values: &[R],
    path_lengths: &[R],
    coupling: R,
) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let three = real_from_f64::<R>(3.0);
    let num_segments = path_lengths.len();
    if gluon_values.len() != num_segments * 8 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Expected {} gluon values for {} segments, got {}",
            num_segments * 8,
            num_segments,
            gluon_values.len()
        )));
    }

    let mut h = [R::zero(); 8];
    for (field, &dl) in gluon_values.as_chunks::<8>().0.iter().zip(path_lengths) {
        for (sum, &a) in h.iter_mut().zip(field) {
            *sum += a * dl;
        }
    }
    for component in &mut h {
        *component *= coupling;
    }
    if h.iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite line integral in the Wilson loop".into(),
        ));
    }

    // Dividing by the largest component keeps the squares in range.
    let largest = h
        .iter()
        .fold(R::zero(), |m, v| if v.abs() > m { v.abs() } else { m });
    if largest.is_zero() {
        return Ok(three); // Tr(I) = 3 for SU(3)
    }
    let scaled = h.map(|v| v / largest);
    let length = scaled.iter().fold(R::zero(), |sum, &v| sum + v * v).sqrt();
    if largest / three.sqrt() * length * R::epsilon() > real_from_f64::<R>(0.125) {
        return Err(PhysicsError::NumericalInstability(
            "The scalar type does not resolve the phases of the Wilson loop".into(),
        ));
    }

    // The Jacobi eigenvalues keep an error of order |h| ε also where two of them coincide.
    let (phases, _) = eigen_hermitian(&su3_generator(&scaled)?)?;
    let w = phases
        .as_slice()
        .iter()
        .fold(R::zero(), |sum, phase| sum + (largest * phase.re).cos());

    Ok(w)
}

/// The Hermitian matrix $\sum_a h_a \lambda_a / 2$ for the Gell-Mann matrices $\lambda_a$.
fn su3_generator<R>(h: &[R; 8]) -> Result<DenseMatrix<Complex<R>>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = real_from_f64::<R>(0.5);
    let [h1, h2, h3, h4, h5, h6, h7, h8] = h.map(|v| v * half);
    let hypercharge = h8 / real_from_f64::<R>(3.0).sqrt();
    let real = |x| Complex::new(x, R::zero());
    let matrix = DenseMatrix::from_vec(
        vec![
            real(hypercharge + h3),
            Complex::new(h1, -h2),
            Complex::new(h4, -h5),
            Complex::new(h1, h2),
            real(hypercharge - h3),
            Complex::new(h6, -h7),
            Complex::new(h4, h5),
            Complex::new(h6, h7),
            real(-(hypercharge + hypercharge)),
        ],
        3,
        3,
    )?;
    Ok(matrix)
}

/// Computes the Cornell potential of a static quark pair: $V(r) = \sigma r - \alpha / r$.
///
/// The string tension $\sigma \approx 0.18 \text{ GeV}^2$ in physical units.
///
/// # Arguments
/// * `distance` - Separation distance $r$ in GeV⁻¹ (1 fm = 5.068 GeV⁻¹).
/// * `string_tension` - String tension $\sigma$ in GeV² (typically ~0.18).
/// * `coulomb_term` - Dimensionless Coulomb coefficient $\alpha$; `None` leaves the term out.
///
/// # Returns
/// * `Ok(R)` - Potential energy $V(r)$ in GeV.
///
/// # Errors
/// * `PhysicalInvariantBroken` - A distance that is not positive.
/// * `NumericalInstability` - A non-finite argument or result.
///
/// # References
/// * Eichten, E., et al., "Charmonium: The model," Physical Review D 17(11), 3090-3117 (1978).
/// * Bali, G. S., "QCD forces and heavy quark bound states," Physics Reports 343, 1-136 (2001),
///   arXiv:hep-ph/0001312, Eq. 2.12.
pub fn confinement_potential_kernel<R>(
    distance: R,
    string_tension: R,
    coulomb_term: Option<R>,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    let zero = R::zero();
    if distance <= zero {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Distance must be positive".into(),
        ));
    }

    if !distance.is_finite() || !string_tension.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite input to confinement potential".into(),
        ));
    }

    // Linear confining term
    let mut v = string_tension * distance;

    // Optional Coulomb term for short-range behavior
    if let Some(alpha) = coulomb_term {
        if !alpha.is_finite() {
            return Err(PhysicsError::NumericalInstability(
                "Non-finite Coulomb coefficient".into(),
            ));
        }
        v -= alpha / distance;
    }

    if !v.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite confinement potential".into(),
        ));
    }

    Ok(v)
}

/// Computes the running QCD coupling constant $\alpha_s(Q^2)$ (asymptotic freedom).
///
/// One-loop beta function: $\alpha_s(Q^2) = \frac{4\pi}{(11 - 2n_f/3) \ln(Q^2/\Lambda_{QCD}^2)}$
///
/// # Arguments
/// * `q_squared` - Momentum transfer squared $Q^2$ in GeV².
/// * `lambda_qcd` - QCD scale $\Lambda_{QCD}$ in GeV (typically ~0.2).
/// * `n_flavors` - Number of active quark flavors (typically 3-6).
///
/// # Returns
/// * `Ok(R)` - Running coupling $\alpha_s(Q^2)$.
///
/// # Errors
/// * `PhysicalInvariantBroken` - $Q^2$ or $\Lambda_{QCD}$ not positive, $Q^2 \le \Lambda_{QCD}^2$,
///   or more than 16 flavors, where $11 - 2n_f/3$ is no longer positive.
/// * `NumericalInstability` - A result that is not finite and positive.
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Physical Review D 110,
///   030001 (2024), Sec. 9, Eq. 9.3.
pub fn running_coupling_kernel<R>(
    q_squared: R,
    lambda_qcd: R,
    n_flavors: u32,
) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let zero = R::zero();
    if q_squared <= zero {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Q² must be positive".into(),
        ));
    }

    if lambda_qcd <= zero {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Lambda_QCD must be positive".into(),
        ));
    }

    let lambda_squared = lambda_qcd * lambda_qcd;
    if q_squared <= lambda_squared {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Q² must be greater than Λ_QCD² for perturbative regime".into(),
        ));
    }

    // 11 - 2 n_f / 3 is positive up to n_f = 16.
    if n_flavors > 16 {
        return Err(PhysicsError::PhysicalInvariantBroken(format!(
            "Too many flavors ({n_flavors}): 11 - 2 n_f / 3 is not positive"
        )));
    }
    let b0 = real_from_f64::<R>(11.0)
        - real_from_f64::<R>(2.0 * n_flavors as f64) / real_from_f64::<R>(3.0);

    let log_ratio = (q_squared / lambda_squared).ln();
    let four_pi = real_from_f64::<R>(4.0) * R::pi();
    let alpha_s = four_pi / (b0 * log_ratio);

    if !alpha_s.is_finite() || alpha_s <= zero {
        return Err(PhysicsError::NumericalInstability(
            "Invalid running coupling (non-finite or non-positive)".into(),
        ));
    }

    Ok(alpha_s)
}
