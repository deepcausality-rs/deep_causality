/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Ideal-flow primitive kernels: dynamic pressure, Bernoulli total head,
//! 2D stream function and velocity potential differential updates, line
//! circulation, and the Kutta–Joukowski lift per unit span.
//!
//! Conventions: standard surface gravity `g = 9.80665 m/s²` (constant `G`)
//! is used for the Bernoulli head. 2D differential updates `dψ`, `dφ` are
//! returned per call; integrating along a path is the caller's concern.
//!
//! A kernel that returns a plain value has no error channel: non-finite input or an overflow gives a
//! non-finite result.
//!
//! # References
//! * Batchelor, G. K., "An Introduction to Fluid Dynamics," Cambridge University Press (1967)
//!   (stream function, velocity potential, circulation).
//! * White, F. M., "Fluid Mechanics," 5th ed., McGraw-Hill (2003) (dynamic pressure, total head).
//! * Anderson, J. D., "Fundamentals of Aerodynamics," McGraw-Hill (1984), Secs. 2.13 and 3.16
//!   (circulation, Kutta–Joukowski theorem).

use crate::PhysicsError;
use crate::kernels::fluids::turbulence::require_positive;
use crate::{Density, G};
use crate::{Length, Speed};
use crate::{Pressure, Velocity3};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// Dynamic pressure `q = 0.5 · ρ · u²` (Pa).
///
/// Always non-negative since `ρ ≥ 0` (`Density` invariant) and `u² ≥ 0`.
pub fn dynamic_pressure_kernel<R>(
    rho: &Density<R>,
    u: &Speed<R>,
) -> Result<Pressure<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let v = u.value();
    Pressure::new(half * rho.value() * v * v)
}

/// Bernoulli total head `H = p / (ρ · g) + u² / (2 · g) + h` (m).
///
/// Errors unless `ρ · g` is finite and positive, or when [`Length::new`] rejects a
/// negative or non-finite head.
pub fn bernoulli_total_head_kernel<R>(
    p: &Pressure<R>,
    rho: &Density<R>,
    u: &Speed<R>,
    h: &Length<R>,
) -> Result<Length<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let g = R::from_f64(G)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(G) failed".into()))?;
    let rho_g = require_positive(rho.value() * g, "bernoulli_total_head_kernel: ρ · g")?;
    let two = R::one() + R::one();
    let v = u.value();
    let head = p.value() / rho_g + (v * v) / (two * g) + h.value();
    Length::new(head)
}

/// 2D stream-function differential update `dψ = u · dy − v · dx`.
///
/// Caller integrates along a path. Pure scalar arithmetic.
pub fn stream_function_2d_kernel<R>(u: R, v: R, dx: R, dy: R) -> R
where
    R: RealField,
{
    u * dy - v * dx
}

/// 2D velocity-potential differential update `dφ = u · dx + v · dy`.
///
/// Caller integrates along a path. Defined only for irrotational flow.
pub fn velocity_potential_2d_kernel<R>(u: R, v: R, dx: R, dy: R) -> R
where
    R: RealField,
{
    u * dx + v * dy
}

/// Circulation `Γ = ∮ u · dl` as a discrete line integral.
///
/// `velocity_at_loop_points[i]` and `tangents[i]` are paired sample points
/// along the closed loop; `tangents[i]` is the directed edge vector `dl_i`.
/// The sign follows the direction of travel: positive for a counterclockwise loop in a
/// counterclockwise rotation. [`kutta_joukowski_lift_kernel`] takes the opposite sign.
/// Errors when the two slices have different lengths or the sum is not finite.
pub fn circulation_kernel<R>(
    velocity_at_loop_points: &[Velocity3<R>],
    tangents: &[[R; 3]],
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    if velocity_at_loop_points.len() != tangents.len() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "circulation_kernel: velocity and tangent slices must have equal length".into(),
        ));
    }
    let mut gamma = R::zero();
    for (u_pt, dl) in velocity_at_loop_points.iter().zip(tangents.iter()) {
        let u = u_pt.value();
        gamma += u[0] * dl[0] + u[1] * dl[1] + u[2] * dl[2];
    }
    if !gamma.is_finite() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "circulation_kernel: circulation must be finite".into(),
        ));
    }
    Ok(gamma)
}

/// Kutta–Joukowski lift per unit span `L' = ρ · u_∞ · Γ` (N/m).
///
/// Sign convention: positive `Γ` corresponds to clockwise circulation in
/// the conventional 2D setup (x right, y up), giving positive lift. Negate a
/// [`circulation_kernel`] value taken around a counterclockwise loop.
pub fn kutta_joukowski_lift_kernel<R>(rho: &Density<R>, u_inf: &Speed<R>, circulation: R) -> R
where
    R: RealField,
{
    rho.value() * u_inf.value() * circulation
}
