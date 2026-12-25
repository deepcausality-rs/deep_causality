/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Pointwise kinematic kernels for fluid mechanics.
//!
//! # Velocity gradient convention
//!
//! All kernels in this module consume a [`VelocityGradient<R>`] whose
//! underlying matrix follows the Jacobian convention `[i][j] = ∂u_i / ∂x_j`.
//! The newtype pins this convention at the call site; see `quantities.rs`
//! for the type definition.
//!
//! A kernel that returns a plain value has no error channel: non-finite input or an overflow gives a
//! non-finite result.
//!
//! # References
//! * Batchelor, G. K., "An Introduction to Fluid Dynamics," Cambridge University Press (1967), Ch. 2
//!   (strain rate, rotation rate, vorticity).
//! * Chong, M. S., Perry, A. E., & Cantwell, B. J., "A general classification of three-dimensional
//!   flow fields," Phys. Fluids A 2(5):765–777 (1990) (invariants `P`, `Q`, `R`).
//! * Moffatt, H. K., "The degree of knottedness of tangled vortex lines," J. Fluid Mech.
//!   35:117–129 (1969) (helicity).
//! * Doering, C. R., & Gibbon, J. D., "Applied Analysis of the Navier–Stokes Equations," Cambridge
//!   University Press (1995) (enstrophy).

use crate::PhysicsError;
use crate::kernels::fluids::dimensionless::ensure_finite;
use crate::{RotationRateTensor, StrainRateTensor, Velocity3, VelocityGradient, VorticityVector};
use deep_causality_algebra::RealField;
use deep_causality_linear::{determinant_3x3, trace_of_square_3x3};
use deep_causality_num::FromPrimitive;

/// Strain-rate tensor `S = 0.5 · (∇u + ∇uᵀ)`.
///
/// Symmetric part of the velocity gradient. Captures the rate of deformation
/// of fluid elements (stretching, shearing) independent of rigid-body rotation.
/// Vanishes for rigid-body motion.
///
/// Errors when a component is not finite.
pub fn strain_rate_tensor_kernel<R>(
    grad_u: &VelocityGradient<R>,
) -> Result<StrainRateTensor<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let g = grad_u.value();
    let mut s = [[R::zero(); 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            s[i][j] = half * (g[i][j] + g[j][i]);
        }
    }
    StrainRateTensor::new(s)
}

/// Rate-of-rotation (spin) tensor `Ω = 0.5 · (∇u − ∇uᵀ)`.
///
/// Antisymmetric part of the velocity gradient. Captures the rate of rigid-body
/// rotation of fluid elements. Vanishes for irrotational flow.
///
/// Errors when a component is not finite.
pub fn rotation_rate_tensor_kernel<R>(
    grad_u: &VelocityGradient<R>,
) -> Result<RotationRateTensor<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let g = grad_u.value();
    let mut omega = [[R::zero(); 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            omega[i][j] = half * (g[i][j] - g[j][i]);
        }
    }
    RotationRateTensor::new(omega)
}

/// Vorticity vector `ω = ∇ × u`, computed from the velocity gradient.
///
/// Component formulas (Jacobian convention):
/// - `ω_x = ∂u_z/∂y − ∂u_y/∂z = grad_u[2][1] − grad_u[1][2]`
/// - `ω_y = ∂u_x/∂z − ∂u_z/∂x = grad_u[0][2] − grad_u[2][0]`
/// - `ω_z = ∂u_y/∂x − ∂u_x/∂y = grad_u[1][0] − grad_u[0][1]`
///
/// In terms of the rate-of-rotation tensor `Ω_{jk} = 0.5·(∂u_j/∂x_k − ∂u_k/∂x_j)`:
/// `ω_i = −ε_{ijk} Ω_{jk}`. Vanishes for irrotational flow.
pub fn vorticity_from_gradient_kernel<R>(grad_u: &VelocityGradient<R>) -> VorticityVector<R>
where
    R: RealField,
{
    let g = grad_u.value();
    VorticityVector::new_unchecked([g[2][1] - g[1][2], g[0][2] - g[2][0], g[1][0] - g[0][1]])
}

/// Invariants `(P, Q, R)` of the velocity gradient tensor `A = ∇u`,
/// following the Chong–Perry–Cantwell (1990) convention used in vortex
/// classification:
///
/// - `P = −tr(A) = −div(u)`
/// - `Q = 0.5 · (P² − tr(A²))`
/// - `R = −det(A)`
///
/// For incompressible flow `P = 0`, and `(Q, R)` parametrise the standard
/// vortex-classification chart.
///
/// # Errors
/// `NumericalInstability` if an invariant is not finite.
pub fn velocity_gradient_invariants_kernel<R>(
    grad_u: &VelocityGradient<R>,
) -> Result<(R, R, R), PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let g = grad_u.value();

    // P = -tr(A)
    let trace_a = g[0][0] + g[1][1] + g[2][2];
    let p = -trace_a;

    // tr(A²) = Σ_{i,j} A_ij · A_ji. Note the transposed second index: this is not Σ A_ij², which
    // is the same number for a symmetric `A` and a different one for the general velocity gradient.
    let q = half * (p * p - trace_of_square_3x3(g));

    // R = −det(A).
    let r = -determinant_3x3(g);

    if !p.is_finite() || !q.is_finite() || !r.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "velocity_gradient_invariants_kernel: result is not finite".into(),
        ));
    }
    Ok((p, q, r))
}

/// Helicity density `h = u · ω`.
///
/// Signed scalar measuring local alignment of velocity and vorticity vectors.
/// Flips sign under spatial reflection (helicity is a pseudoscalar).
pub fn helicity_density_kernel<R>(u: &Velocity3<R>, omega: &VorticityVector<R>) -> R
where
    R: RealField,
{
    let u_raw = u.value();
    let w_raw = omega.value();
    u_raw[0] * w_raw[0] + u_raw[1] * w_raw[1] + u_raw[2] * w_raw[2]
}

/// Enstrophy density `ξ = 0.5 · ‖ω‖²`.
///
/// Non-negative, in `s⁻²`. Doering & Gibbon define the enstrophy as the integral of `‖ω‖²`, without
/// the factor `0.5` used here.
///
/// Errors when the result is not finite.
pub fn enstrophy_density_kernel<R>(omega: &VorticityVector<R>) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let w = omega.value();
    ensure_finite(
        half * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]),
        "enstrophy_density_kernel",
    )
}
