/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::kernels::finite::require_finite;
use crate::{Frequency, Mass, MomentOfInertia, PhysicsError};
use alloc::{format, vec};
use deep_causality_algebra::RealField;
use deep_causality_multivector::{CausalMultiVector, MultiVector};

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalVector<R: RealField>(pub CausalMultiVector<R>);

impl<R: RealField> Default for PhysicalVector<R> {
    fn default() -> Self {
        Self(
            CausalMultiVector::new(
                vec![R::zero()],
                deep_causality_multivector::Metric::Euclidean(0),
            )
            .unwrap(),
        )
    }
}

impl<R: RealField> PhysicalVector<R> {
    pub fn new(val: CausalMultiVector<R>) -> Self {
        Self(val)
    }
    pub fn inner(&self) -> &CausalMultiVector<R> {
        &self.0
    }
    pub fn into_inner(self) -> CausalMultiVector<R> {
        self.0
    }
}

/// Calculates translational kinetic energy: $K = \frac{1}{2} m v^2$.
///
/// # Arguments
/// * `mass` - Mass of the object.
/// * `velocity` - Velocity vector (multivector).
///
/// # Returns
/// * `Ok(R)` - Kinetic energy in Joules.
///
/// # Errors
/// * [`PhysicsError::NumericalInstability`] if the sum of the squared components or the energy is
///   not finite.
/// * [`PhysicsError::PhysicalInvariantBroken`] if `v²` is negative beyond the rounding of its terms,
///   as for a spacelike vector in an indefinite metric.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 1, OpenStax (2016), Eq. 7.6.
pub fn kinetic_energy_kernel<R>(
    mass: Mass<R>,
    velocity: &CausalMultiVector<R>,
) -> Result<R, PhysicsError>
where
    R: deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    let v_sq = velocity.squared_magnitude();
    // Rounding of `v²` is bounded by the sum of its unsigned terms.
    let sixteen = R::from_f64(16.0)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(16.0)".into()))?;
    let scale = velocity
        .data()
        .iter()
        .fold(R::zero(), |acc, &x| acc + x * x);
    // `|v²|` does not exceed this sum.
    require_finite(&[scale], "Velocity squared magnitude is not finite")?;
    if v_sq < -(sixteen * R::epsilon() * scale) {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Negative squared speed in kinetic energy calculation".into(),
        ));
    }
    let v_sq_clamped = if v_sq < R::zero() { R::zero() } else { v_sq };
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5)".into()))?;
    let e = half * mass.value() * v_sq_clamped;
    require_finite(&[e], "Kinetic energy is not finite")?;
    Ok(e)
}

/// Calculates rotational kinetic energy: $K_{rot} = \frac{1}{2} I \omega^2$.
///
/// # Arguments
/// * `inertia` - Moment of inertia.
/// * `omega` - Angular frequency (magnitude of angular velocity).
///
/// # Returns
/// * `Ok(R)` - Rotational kinetic energy in Joules.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] if the energy is not finite.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 1, OpenStax (2016),
///   Eq. 10.18.
pub fn rotational_kinetic_energy_kernel<R>(
    inertia: MomentOfInertia<R>,
    omega: Frequency<R>,
) -> Result<R, PhysicsError>
where
    R: deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    let w = omega.value();
    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5)".into()))?;
    let e = half * inertia.value() * w * w;
    require_finite(&[e], "Rotational kinetic energy is not finite")?;
    Ok(e)
}

/// The outer product of two finite multivectors, refused with `message` where an argument or the
/// product is not finite. The product skips zero coefficients, so it does not show every non-finite
/// argument.
fn finite_outer_product<R>(
    a: &CausalMultiVector<R>,
    b: &CausalMultiVector<R>,
    message: &str,
) -> Result<CausalMultiVector<R>, PhysicsError>
where
    R: RealField,
{
    let product = a.outer_product(b);
    for mv in [a, b, &product] {
        require_finite(mv.data(), message)?;
    }
    Ok(product)
}

/// Calculates torque as the outer product of radius and force: $\tau = r \wedge F$.
///
/// In Geometric Algebra, torque is a bivector representing the plane of rotation.
///
/// # Arguments
/// * `radius` - Position vector from pivot.
/// * `force` - Force vector applied.
///
/// # Returns
/// * `Result<PhysicalVector, PhysicsError>` - The torque bivector wrapped in a physical vector.
///
/// # Errors
/// * [`PhysicsError::DimensionMismatch`] if the metrics differ.
/// * [`PhysicsError::NumericalInstability`] if an argument or the result is not finite.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 1, OpenStax (2016),
///   Eq. 10.22.
pub fn torque_kernel<R>(
    radius: &CausalMultiVector<R>,
    force: &CausalMultiVector<R>,
) -> Result<PhysicalVector<R>, PhysicsError>
where
    R: RealField,
{
    if radius.metric() != force.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch: {:?} != {:?}",
            radius.metric(),
            force.metric()
        )));
    }
    let t = finite_outer_product(radius, force, "Non-finite input or result in torque")?;
    Ok(PhysicalVector(t))
}

/// Calculates angular momentum as the outer product of radius and linear momentum: $L = r \wedge p$.
///
/// # Arguments
/// * `radius` - Position vector.
/// * `momentum` - Linear momentum vector ($p = mv$).
///
/// # Returns
/// * `Result<PhysicalVector, PhysicsError>` - The angular momentum bivector.
///
/// # Errors
/// * [`PhysicsError::DimensionMismatch`] if the metrics differ.
/// * [`PhysicsError::NumericalInstability`] if an argument or the result is not finite.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 1, OpenStax (2016),
///   Eq. 11.5.
pub fn angular_momentum_kernel<R>(
    radius: &CausalMultiVector<R>,
    momentum: &CausalMultiVector<R>,
) -> Result<PhysicalVector<R>, PhysicsError>
where
    R: RealField,
{
    if radius.metric() != momentum.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch: {:?} != {:?}",
            radius.metric(),
            momentum.metric()
        )));
    }
    let l = finite_outer_product(
        radius,
        momentum,
        "Non-finite input or result in angular momentum",
    )?;
    Ok(PhysicalVector(l))
}
