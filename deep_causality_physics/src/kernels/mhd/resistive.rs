/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::AlfvenSpeed;
#[cfg(feature = "topology")]
use crate::Diffusivity;
#[cfg(feature = "topology")]
use crate::kernels::em::fields::require_codifferential;
use crate::kernels::finite::require_finite;
use crate::{PhysicsError, Speed};
#[cfg(feature = "topology")]
use core::fmt::Debug;
use deep_causality_algebra::RealField;
#[cfg(feature = "topology")]
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
#[cfg(feature = "topology")]
use deep_causality_tensor::CausalTensor;
#[cfg(feature = "topology")]
use deep_causality_topology::SimplicialManifold;

/// Calculates the diffusion term of the induction equation.
/// $$ \frac{\partial \mathbf{B}}{\partial t}_{diff} = \eta \nabla^2 \mathbf{B} $$
///
/// The magnetic field is the 2-form on the 2-simplices, and $\nabla^2 = -(d\delta + \delta d)$.
///
/// # Errors
/// * `PhysicalInvariantBroken` - A negative diffusivity.
/// * `DimensionMismatch` - The complex has no 2-simplices.
/// * `CalculationError` - The manifold carries no metric, or its complex lacks a boundary operator.
/// * `NumericalInstability` - A non-finite rate.
///
/// # References
/// * Fitzpatrick, R., "Plasma Physics," CRC Press (2022), Eqs. 9.5-9.8 of the online edition.
#[cfg(feature = "topology")]
pub fn resistive_diffusion_kernel<R>(
    b_manifold: &SimplicialManifold<R, R>,
    diffusivity: Diffusivity<R>,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq + Debug,
{
    let eta = diffusivity.value();

    if eta < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Diffusivity cannot be negative".into(),
        ));
    }

    // delta d raises the 2-form to the 3-simplices before it lowers it, where they exist.
    let top = b_manifold.complex().skeletons().len().saturating_sub(1);
    require_codifferential(b_manifold, top.clamp(2, 3), "Resistive diffusion")?;

    // Compute Hodge Laplacian Delta B = (d delta + delta d) B
    let laplacian = b_manifold.laplacian(2);

    // Rate = - eta * Laplacian
    let rate = laplacian * (-eta);

    require_finite(rate.as_slice(), "Non-finite resistive diffusion rate")?;

    Ok(rate)
}

/// Estimates reconnection rate (Sweet-Parker model simplified).
/// $$ v_{in} = \frac{v_A}{\sqrt{S}} $$
///
/// The scaling holds for a Lundquist number $S \gg 1$; the kernel does not check it.
///
/// # Errors
/// * `Singularity` - A Lundquist number that is not positive, or NaN.
/// * `NumericalInstability` - An infinite Lundquist number.
/// * The error of `Speed::new` for an inflow speed that is not finite.
///
/// # References
/// * Parker, E. N., "Sweet's Mechanism for Merging Magnetic Fields in Conducting Fluids," Journal
///   of Geophysical Research 62(4), 509-520 (1957).
/// * Fitzpatrick, R., "Plasma Physics," CRC Press (2022), Eqs. 9.138-9.147 of the online edition.
pub fn magnetic_reconnection_rate_kernel<R>(
    alfven_speed: AlfvenSpeed<R>,
    lundquist: R,
) -> Result<Speed<R>, PhysicsError>
where
    R: RealField + MaybeParallel,
{
    let va = alfven_speed.value();

    if lundquist <= R::zero() || lundquist.is_nan() {
        return Err(PhysicsError::Singularity(
            "Lundquist number must be positive for reconnection".into(),
        ));
    }

    // An infinite Lundquist number would give an inflow speed of zero.
    require_finite(&[lundquist], "Non-finite Lundquist number")?;

    let vin = va / lundquist.sqrt();
    Speed::new(vin)
}
