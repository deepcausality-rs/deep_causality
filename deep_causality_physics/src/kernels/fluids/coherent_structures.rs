/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Coherent-structure detector kernels for fluid mechanics.
//!
//! Each kernel takes a [`VelocityGradient<R>`] (Jacobian convention
//! `[i][j] = ∂u_i/∂x_j`) and returns a scalar criterion used to identify
//! vortex cores in 3-D flow:
//!
//! - **Q-criterion** (Hunt, Wray & Moin 1988): `Q = 0.5 · (‖Ω‖² − ‖S‖²)`.
//! - **λ₂-criterion** (Jeong & Hussain 1995): the second-largest eigenvalue
//!   of the symmetric tensor `S² + Ω²`.
//! - **Δ-criterion** (Chong, Perry & Cantwell 1990): the discriminant
//!   `Δ = (Q/3)³ + (R/2)²` of the velocity-gradient characteristic polynomial
//!   in the trace-free (incompressible) limit, with `(Q, R)` from
//!   [`velocity_gradient_invariants_kernel`].
//! - **Swirling strength λ_ci** (Zhou et al. 1999): the imaginary part of the
//!   complex eigenvalue pair of `∇u`, or zero when all eigenvalues are real.
//!
//! Note: the "Q" of the Q-criterion is `0.5·(‖Ω‖² − ‖S‖²) = −0.5·tr(∇u · ∇u)`,
//! which equals the Chong–Perry–Cantwell `Q` invariant **only** for
//! incompressible flow (`tr(∇u) = 0`). For compressible flow the two differ
//! by `0.5·(tr(∇u))²`. The Δ-criterion below uses the CPC convention.
//!
//! # References
//! * Hunt, J. C. R., Wray, A. A., & Moin, P., "Eddies, streams, and convergence zones in turbulent
//!   flows," Center for Turbulence Research Report CTR-S88 (1988), p. 193.
//! * Jeong, J., & Hussain, F., "On the identification of a vortex," J. Fluid Mech. 285:69–94 (1995).
//! * Chong, M. S., Perry, A. E., & Cantwell, B. J., "A general classification of three-dimensional
//!   flow fields," Phys. Fluids A 2(5):765–777 (1990).
//! * Zhou, J., Adrian, R. J., Balachandar, S., & Kendall, T. M., "Mechanisms for generating coherent
//!   packets of hairpin vortices in channel flow," J. Fluid Mech. 387:353–396 (1999).
//! * Chakraborty, P., Balachandar, S., & Adrian, R. J., "On the relationships between local vortex
//!   identification schemes," J. Fluid Mech. 535:189–214 (2005).

use crate::PhysicsError;
use crate::VelocityGradient;
use crate::kernels::fluids::dimensionless::ensure_finite;
use crate::kernels::fluids::kinematics::velocity_gradient_invariants_kernel;
use alloc::format;
use deep_causality_algebra::RealField;
use deep_causality_linear::{eigen_symmetric_3x3, trace_of_square_3x3};
use deep_causality_num::FromPrimitive;

/// Q-criterion: `Q = 0.5 · (‖Ω‖² − ‖S‖²) = −0.5 · tr(∇u · ∇u)`.
///
/// Positive `Q` indicates regions where rotation dominates strain (vortex
/// cores). Reduces algebraically to `-0.5·tr(G²)` for any velocity gradient,
/// independent of compressibility.
///
/// Errors when the result is not finite.
pub fn q_criterion_kernel<R>(grad_u: &VelocityGradient<R>) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let g = grad_u.value();
    ensure_finite(-half * trace_of_square_3x3(g), "q_criterion_kernel")
}

/// Δ-criterion (Chong, Perry & Cantwell 1990; generalized form): the
/// discriminant of the *depressed* velocity-gradient characteristic polynomial
/// `Δ = (p̃/3)³ + (q̃/2)²` where
/// `p̃ = Q − P²/3`, `q̃ = 2P³/27 − PQ/3 + R`,
/// and `(P, Q, R)` are the velocity-gradient invariants in the CPC convention.
///
/// `Δ > 0`: complex eigenvalues exist ⇒ rotational (focus/swirl) topology.
/// `Δ < 0`: three distinct real eigenvalues ⇒ non-rotational topology.
/// `Δ = 0`: repeated real eigenvalues (discriminant boundary).
///
/// In the incompressible limit `P = 0`, `(p̃, q̃) = (Q, R)` and this reduces to
/// the classical `Δ = (Q/3)³ + (R/2)²`. The general form here uses the
/// trace-shifted invariants so the criterion is correct for compressible
/// flow as well.
///
/// `Δ` scales with the sixth power of the gradient: in `f32` it overflows for entries above about
/// `10⁶ s⁻¹` and underflows to zero below about `10⁻⁶ s⁻¹`.
///
/// # Errors
/// `NumericalInstability` if a velocity-gradient invariant or `Δ` is not finite.
pub fn delta_criterion_kernel<R>(grad_u: &VelocityGradient<R>) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let three = R::from_f64(3.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(3.0) failed".into()))?;
    let third = R::one() / three;
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let two = R::from_f64(2.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(2.0) failed".into()))?;
    let twenty_seven = R::from_f64(27.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(27.0) failed".into()))?;

    let (p, q, r) = velocity_gradient_invariants_kernel(grad_u)?;
    // Depressed cubic coefficients (substitution λ = y − P/3).
    let p_d = q - p * p * third;
    let q_d = two * p * p * p / twenty_seven - p * q * third + r;
    let p3 = p_d * third;
    let q2 = q_d * half;
    finite_discriminant(p3 * p3 * p3 + q2 * q2, "delta_criterion_kernel")
}

/// λ₂-criterion (Jeong & Hussain 1995): the **second-largest** (middle)
/// eigenvalue of the symmetric tensor `M = S² + Ω²` where `S` and `Ω` are
/// the symmetric and antisymmetric parts of `∇u`.
///
/// `λ₂ < 0` identifies a vortex core. Implemented via the closed-form Smith
/// (1961) algorithm for 3×3 symmetric eigenvalues.
///
/// Errors when the result is not finite.
pub fn lambda2_kernel<R>(grad_u: &VelocityGradient<R>) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let g = grad_u.value();

    // S = 0.5 (G + Gᵀ), Ω = 0.5 (G − Gᵀ).
    let mut s = [[R::zero(); 3]; 3];
    let mut o = [[R::zero(); 3]; 3];
    for (i, (s_row, o_row)) in s.iter_mut().zip(o.iter_mut()).enumerate() {
        for (j, (s_ij, o_ij)) in s_row.iter_mut().zip(o_row.iter_mut()).enumerate() {
            *s_ij = half * (g[i][j] + g[j][i]);
            *o_ij = half * (g[i][j] - g[j][i]);
        }
    }
    // M = S² + Ω² (symmetric).
    let m = sym_3x3_add(&mat3_mul(&s, &s), &mat3_mul(&o, &o));
    let eigs = symmetric_3x3_eigenvalues(&m)?;
    // Middle eigenvalue (sorted descending → index 1).
    ensure_finite(eigs[1], "lambda2_kernel")
}

/// Swirling strength `λ_ci` (Zhou et al. 1999): the imaginary part of the
/// complex eigenvalue pair of `∇u`, or zero when all eigenvalues are real.
///
/// Computed from the discriminant of the velocity-gradient characteristic
/// polynomial via Cardano's formula on the depressed cubic. Returns
/// the non-negative magnitude `|Im(λ)|`.
///
/// Near a repeated real eigenvalue the discriminant is a difference of nearly equal terms, so
/// `λ_ci` is resolved there to about `√ε · ‖∇u‖`, where `ε` is the rounding unit of `R`.
/// The discriminant scales with the sixth power of the gradient: in `f32` it overflows for entries
/// above about `10⁶ s⁻¹` and underflows to zero below about `10⁻⁶ s⁻¹`, where the result is zero.
///
/// # Errors
/// `NumericalInstability` if a velocity-gradient invariant or the discriminant is not finite.
pub fn swirling_strength_kernel<R>(grad_u: &VelocityGradient<R>) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let two = R::from_f64(2.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(2.0) failed".into()))?;
    let three = R::from_f64(3.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(3.0) failed".into()))?;
    let third = R::one() / three;
    let twenty_seven = R::from_f64(27.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(27.0) failed".into()))?;

    let (p, q, r) = velocity_gradient_invariants_kernel(grad_u)?;

    // Characteristic polynomial of A: λ³ − tr(A)·λ² + I2·λ − det(A) = 0.
    // In CPC notation: λ³ + P·λ² + Q·λ + R = 0 since P = -tr(A), Q = I2, R = -det(A).
    // Substitute λ = y − P/3 to depress: y³ + p_d·y + q_d = 0.
    let p_d = q - p * p * third;
    let q_d = two * p * p * p / twenty_seven - p * q * third + r;

    // Discriminant of the depressed cubic: (q_d/2)² + (p_d/3)³.
    // > 0  → 1 real + 2 complex conjugates (vortex regime)
    // ≤ 0  → 3 real roots  →  swirling strength = 0
    let disc = (q_d * half) * (q_d * half) + (p_d * third) * (p_d * third) * (p_d * third);
    let disc = finite_discriminant(disc, "swirling_strength_kernel")?;
    if disc <= R::zero() {
        return Ok(R::zero());
    }

    // Real cube roots u₁, u₂ of (−q_d/2 ± √disc). The larger magnitude is a sum without
    // cancellation, and u₁·u₂ = −p_d/3 gives the other root.
    let u = ((q_d * half).abs() + disc.sqrt()).cbrt();

    // Complex part of the eigenvalue pair: (√3 / 2) · |u₁ − u₂|. The difference is positive because
    // the root of larger magnitude is `u`.
    let sqrt_3_over_2 = three.sqrt() * half;
    Ok(sqrt_3_over_2 * (u + p_d * third / u))
}

// =============================================================================
// Private helpers
// =============================================================================

/// `disc`, or an error if it is NaN or infinite.
fn finite_discriminant<R: RealField>(disc: R, ctx: &str) -> Result<R, PhysicsError> {
    if disc.is_finite() {
        Ok(disc)
    } else {
        Err(PhysicsError::NumericalInstability(format!(
            "{ctx}: discriminant is not finite"
        )))
    }
}

fn mat3_mul<R: RealField>(a: &[[R; 3]; 3], b: &[[R; 3]; 3]) -> [[R; 3]; 3] {
    let mut out = [[R::zero(); 3]; 3];
    for (i, out_row) in out.iter_mut().enumerate() {
        for (j, out_ij) in out_row.iter_mut().enumerate() {
            *out_ij = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

fn sym_3x3_add<R: RealField>(a: &[[R; 3]; 3], b: &[[R; 3]; 3]) -> [[R; 3]; 3] {
    let mut out = [[R::zero(); 3]; 3];
    for (i, out_row) in out.iter_mut().enumerate() {
        for (j, out_ij) in out_row.iter_mut().enumerate() {
            *out_ij = a[i][j] + b[i][j];
        }
    }
    out
}

/// Eigenvalues of a real symmetric 3×3 matrix, sorted descending.
///
/// Delegates to the closed-form Smith (1961) algorithm [`eigen_symmetric_3x3`].
///
/// # Accuracy
///
/// The closed form is about `√ε` accurate where two eigenvalues coincide, against `ε` for a
/// well-separated spectrum: the eigenvalues come off an `acos` whose derivative is unbounded at a
/// repeated root. That matters here rather than in general — `λ₂ = 0` is exactly the vortex /
/// non-vortex boundary [`lambda2_kernel`] reports on, and it is a degenerate-spectrum question. A
/// caller needing the boundary resolved more finely than `√ε·‖M‖` wants
/// `deep_causality_linear::eigen_hermitian`, which is backward stable and does not lose half its
/// digits there.
fn symmetric_3x3_eigenvalues<R>(m: &[[R; 3]; 3]) -> Result<[R; 3], PhysicsError>
where
    R: RealField + FromPrimitive,
{
    Ok(eigen_symmetric_3x3(m)?)
}
