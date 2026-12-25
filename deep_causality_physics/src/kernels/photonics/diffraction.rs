/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::Length;
use crate::PhysicsError;
use crate::kernels::photonics::ray;
use crate::{RayAngle, Wavelength};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// Calculates the Single Slit Diffraction Irradiance.
///
/// Fraunhofer approximation:
/// $$ I(\theta) = I_0 \left( \frac{\sin \beta}{\beta} \right)^2 $$
/// where $\beta = \frac{\pi a \sin \theta}{\lambda}$.
///
/// # Errors
/// *   `PhysicalInvariantBroken` - If the irradiance `i0` is negative, or $\theta$ exceeds $\pi / 2$
///     in magnitude.
/// *   `Singularity` - If the wavelength is zero.
/// *   `NumericalInstability` - If `i0` or the result is not finite.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 3, OpenStax (2016), Eqs. 4.2
///   and 4.4.
pub fn single_slit_irradiance_kernel<R>(
    i0: R,
    slit_width: Length<R>,
    theta: RayAngle<R>,
    wavelength: Wavelength<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    if i0 < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Irradiance i0 cannot be negative".into(),
        ));
    }

    if !i0.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Irradiance i0 is not finite".into(),
        ));
    }

    let a = slit_width.value();
    let lambda = wavelength.value();
    let angle = theta.value();

    ray::require_front_side(angle)?;

    if lambda == R::zero() {
        return Err(PhysicsError::Singularity("Wavelength is zero".into()));
    }

    // Use R::pi() — the precision-native π — instead of round-tripping the f64
    // literal through R::from_f64, which would cap precision at f64 even for
    // Float106 callers.
    let beta = (R::pi() * a * angle.sin()) / lambda;

    // Precision-aware near-zero check on beta: at f32, 1e-9 is well below
    // representable precision; at Float106 it is far too loose. `sqrt(epsilon)`
    // is the natural first-order tolerance for "is this number near zero".
    let eps = R::epsilon().sqrt();
    if beta.abs() < eps {
        return Ok(i0);
    }

    let sinc = beta.sin() / beta;
    let i = i0 * sinc * sinc;
    if !i.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite single-slit irradiance".into(),
        ));
    }

    Ok(i)
}

/// Calculates the diffraction angle for a Grating using the Grating Equation.
///
/// $$ d (\sin \theta_m - \sin \theta_i) = m \lambda $$
///
/// # Errors
/// *   `PhysicalInvariantBroken` - If the pitch is not positive, the incidence exceeds
///     $\pi / 2$ in magnitude, or the order does not exist.
/// *   `NumericalInstability` - If the angle is not a number.
///
/// # References
/// * Loewen, E. G., and Popov, E., "Diffraction Gratings and Applications," CRC Press (2018).
pub fn grating_equation_kernel<R>(
    pitch: Length<R>,
    order: i32,
    incidence: RayAngle<R>,
    wavelength: Wavelength<R>,
) -> Result<RayAngle<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let d = pitch.value();
    let m = R::from_f64(order as f64)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(order)".into()))?;
    let lambda = wavelength.value();
    let theta_i = incidence.value();

    if d <= R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Grating pitch must be positive".into(),
        ));
    }

    ray::require_front_side(theta_i)?;

    // sin(theta_m) = (m * lambda / d) + sin(theta_i)
    let sin_theta_m = (m * lambda / d) + theta_i.sin();

    if sin_theta_m.abs() > R::one() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Diffraction order does not exist for this configuration".into(),
        ));
    }

    if sin_theta_m.is_nan() {
        return Err(PhysicsError::NumericalInstability(
            "The sine of the diffraction angle is not a number".into(),
        ));
    }

    let theta_m = sin_theta_m.asin();
    RayAngle::<R>::new(theta_m)
}
