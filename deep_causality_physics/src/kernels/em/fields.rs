/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use alloc::format;
use deep_causality_multivector::{CausalMultiVector, MultiVector};

// Kernels

use crate::PhysicsError;
#[cfg(feature = "topology")]
use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
#[cfg(feature = "topology")]
use deep_causality_tensor::CausalTensor;
#[cfg(feature = "topology")]
use deep_causality_topology::SimplicialManifold;

/// Calculates the Maxwell gradient (Electromagnetic Field Tensor).
///
/// Computes the exterior derivative $F = dA$ of the electromagnetic potential 1-form $A$.
/// Requires the potential to be defined on a Manifold structure to provide spatial context.
///
/// # Arguments
/// * `potential_manifold` - Manifold containing the potential 1-form $A$ on its 1-simplices.
///
/// # Returns
/// * `Result<CausalTensor<R>, PhysicsError>` - Field tensor $F$ (2-form) on the 2-simplices.
///
/// # Errors
/// * `DimensionMismatch` - The complex has no 2-simplices.
/// * `NumericalInstability` - A non-finite field.
///
/// # References
/// * Desbrun, M., Hirani, A. N., Leok, M., and Marsden, J. E., "Discrete Exterior Calculus,"
///   arXiv:math/0508341 (2005), Def. 5.7 (the discrete exterior derivative).
/// * Dressel, J., Bliokh, K. Y., and Nori, F., "Spacetime algebra as a powerful tool for
///   electromagnetism," Physics Reports 589, 1-71 (2015), arXiv:1411.5002, Eq. 6.4 ($F = \nabla
///   \wedge A$).
#[cfg(feature = "topology")]
pub fn maxwell_gradient_kernel<R>(
    potential_manifold: &SimplicialManifold<R, R>,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + Default + PartialEq + Debug,
{
    let f_tensor = potential_manifold.exterior_derivative(1);
    if f_tensor.is_empty() || f_tensor.shape().is_empty() {
        return Err(PhysicsError::DimensionMismatch(
            "Maxwell gradient produced empty or invalid 2-form".into(),
        ));
    }
    if f_tensor.as_slice().iter().any(|v: &R| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite field in Maxwell gradient".into(),
        ));
    }
    Ok(f_tensor)
}

/// Calculates the Lorenz gauge condition: $\nabla \cdot A = 0$.
///
/// Computes the codifferential $\delta A$ of the potential 1-form, the adjoint of $d$. Its sign is
/// opposite to the divergence: $\delta A = -\nabla \cdot A$.
///
/// # Arguments
/// * `potential_manifold` - Manifold containing the potential 1-form $A$.
///
/// # Returns
/// * `Result<CausalTensor<R>, PhysicsError>` - The 0-form $\delta A$ on the vertices.
///
/// # Errors
/// * `DimensionMismatch` - The complex has no 1-simplices.
/// * `CalculationError` - The manifold carries no metric, or its complex no boundary operators.
/// * `NumericalInstability` - A non-finite divergence.
///
/// # References
/// * Desbrun, M., Hirani, A. N., Leok, M., and Marsden, J. E., "Discrete Exterior Calculus,"
///   arXiv:math/0508341 (2005), Def. 6.2 (the discrete codifferential).
/// * Dressel, J., Bliokh, K. Y., and Nori, F., "Spacetime algebra as a powerful tool for
///   electromagnetism," Physics Reports 589, 1-71 (2015), arXiv:1411.5002, Eq. 6.5.
#[cfg(feature = "topology")]
pub fn lorenz_gauge_kernel<R>(
    potential_manifold: &SimplicialManifold<R, R>,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq,
{
    require_codifferential(potential_manifold, 1, "Lorenz gauge")?;

    let divergence = potential_manifold.codifferential(1);
    if divergence.as_slice().iter().any(|v: &R| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite divergence in Lorenz gauge".into(),
        ));
    }
    Ok(divergence)
}

/// Refuses a manifold on which the codifferential $\delta$ of a `k`-form is not defined.
///
/// # Errors
/// * `DimensionMismatch` - The complex has no `k`-cells.
/// * `CalculationError` - The manifold carries no metric, or the complex carries no boundary
///   operator $\partial_k$. `Manifold::codifferential` panics on the former and reads the latter
///   as zero.
#[cfg(feature = "topology")]
pub(crate) fn require_codifferential<R>(
    manifold: &SimplicialManifold<R, R>,
    k: usize,
    context: &str,
) -> Result<(), PhysicsError>
where
    R: RealField,
{
    let complex = manifold.complex();
    if complex.skeletons().len() <= k {
        return Err(PhysicsError::DimensionMismatch(format!(
            "{context} needs a complex with {k}-simplices"
        )));
    }
    if manifold.metric().is_none() {
        return Err(PhysicsError::CalculationError(format!(
            "{context} reads the mass matrices a Regge geometry vends; this manifold carries no \
             metric. Construct it with Manifold::with_metric"
        )));
    }
    let operators = complex.boundary_operators().len();
    if operators < k {
        return Err(PhysicsError::CalculationError(format!(
            "Missing boundary operator in {context}: need {k} boundary operators, have {operators}"
        )));
    }
    Ok(())
}

/// Refuses a multivector too short to hold the spatial components at indices 2, 3 and 4.
fn require_spatial_components<R>(
    mv: &CausalMultiVector<R>,
    context: &str,
) -> Result<(), PhysicsError>
where
    R: RealField,
{
    if mv.data().len() < 5 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "{context} reads the spatial components at indices 2, 3 and 4; the multivector has {} \
             components",
            mv.data().len()
        )));
    }
    Ok(())
}

/// Calculates the Poynting Vector (Energy Flux): $S = E \times B$.
///
/// Computes the classical 3D cross product of E and B fields.
/// The result is returned as a 3D vector in the same multivector format.
///
/// # Arguments
/// * `e` - Electric field vector $E$ (spatial components at indices 2, 3, 4).
/// * `b` - Magnetic field vector $B$ (spatial components at indices 2, 3, 4).
///
/// # Returns
/// * `Result<CausalMultiVector<R>, PhysicsError>` - Poynting vector $S = E \times B$.
///
/// # Errors
/// * `DimensionMismatch` - The metrics differ, or have fewer than five components.
/// * `NumericalInstability` - A non-finite input or result.
///
/// # References
/// * Tong, D., "Electromagnetism," lecture notes, University of Cambridge (2015), Sec. 4.4.
pub fn poynting_vector_kernel<R>(
    e: &CausalMultiVector<R>,
    b: &CausalMultiVector<R>,
) -> Result<CausalMultiVector<R>, PhysicsError>
where
    R: RealField + MaybeParallel,
{
    if e.metric() != b.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch in Poynting Vector: {:?} vs {:?}",
            e.metric(),
            b.metric()
        )));
    }
    require_spatial_components(e, "Poynting Vector")?;
    if e.data().iter().any(|v| !v.is_finite()) || b.data().iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite input in Poynting Vector".into(),
        ));
    }

    let s = e.euclidean_cross_product_3d(b);

    if s.data().iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite result in Poynting Vector".into(),
        ));
    }

    Ok(s)
}

/// Calculates Magnetic Helicity Density: $h = A \cdot B$.
///
/// # Arguments
/// * `potential` - Vector potential $A$.
/// * `field` - Magnetic field $B$.
///
/// # Returns
/// * `Result<R, PhysicsError>` - Helicity density scalar. The product is taken in the metric of
///   the multivectors, with blades indexed by bitmask ($e_1$ = 1, $e_2$ = 2, $e_3$ = 4).
///
/// # Errors
/// * `DimensionMismatch` - The metrics differ.
/// * `NumericalInstability` - A non-finite input or result.
///
/// # References
/// * Berger, M. A., and Field, G. B., "The topological properties of magnetic helicity," Journal of
///   Fluid Mechanics 147, 133-148 (1984).
pub fn magnetic_helicity_density_kernel<R>(
    potential: &CausalMultiVector<R>,
    field: &CausalMultiVector<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel,
{
    if potential.metric() != field.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch in Magnetic Helicity: {:?} vs {:?}",
            potential.metric(),
            field.metric()
        )));
    }

    if potential.data().iter().any(|v| !v.is_finite())
        || field.data().iter().any(|v| !v.is_finite())
    {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite input in Magnetic Helicity".into(),
        ));
    }

    let h_scalar_mv = potential.inner_product(field);
    // Extract Grade 0 (Scalar)
    let h_val = h_scalar_mv.data()[0];
    if !h_val.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite result in Magnetic Helicity".into(),
        ));
    }
    Ok(h_val)
}

/// Calculates the Proca Equation (Massive Electromagnetism): $\delta F + m^2 A = J$.
///
/// Computes the source current density 1-form $J$ given the field $F$, potential $A$, and mass $m$.
///
/// # Arguments
/// * `field_manifold` - Manifold containing the field 2-form $F$ (maxwell gradient).
/// * `potential_manifold` - Manifold containing the potential 1-form $A$ on its 1-simplices, over
///   the same complex as `field_manifold`.
/// * `mass` - Mass of the photon $m$ (typically $\approx 0$, but $>0$ in Proca theory).
///
/// # Returns
/// * `Result<CausalTensor<R>, PhysicsError>` - Current density 1-form $J$ on the 1-simplices.
///
/// # Errors
/// * `DimensionMismatch` - The field's complex has no 2-simplices, or the two complexes differ in
///   their number of 1-simplices.
/// * `CalculationError` - The field manifold carries no metric, or its complex no boundary
///   operators.
/// * `NumericalInstability` - A non-finite mass, input or result.
///
/// # References
/// * Goldhaber, A. S., and Nieto, M. M., "Photon and graviton mass limits," Reviews of Modern
///   Physics 82, 939-979 (2010), arXiv:0809.1003, Sec. II.B.
#[cfg(feature = "topology")]
pub fn proca_equation_kernel<R>(
    field_manifold: &SimplicialManifold<R, R>,
    potential_manifold: &SimplicialManifold<R, R>,
    mass: R,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq + Debug,
{
    require_codifferential(field_manifold, 2, "Proca")?;
    let edges = field_manifold.complex().skeletons()[1].simplices().len();

    // The potential's data slab is laid out [0-simplices | 1-simplices | ...].
    let skeletons = potential_manifold.complex().skeletons();
    if skeletons.len() < 2 || skeletons[1].simplices().len() != edges {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Proca: the potential's complex must carry the {edges} 1-simplices of the field's"
        )));
    }
    let start = skeletons[0].simplices().len();
    let a_1form = &potential_manifold.data().as_slice()[start..start + edges];

    if !mass.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite mass in Proca".into(),
        ));
    }

    // 1. Compute delta F (codifferential of 2-form)
    let delta_f = field_manifold.codifferential(2);
    if delta_f.as_slice().iter().any(|v: &R| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "delta(F) has non-finite entries".into(),
        ));
    }

    // 2. Compute m^2 A
    let m2 = mass * mass;
    if !m2.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "m^2 overflowed in Proca".into(),
        ));
    }
    if a_1form.iter().any(|v: &R| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "A(1-form) has non-finite entries".into(),
        ));
    }
    let m2_a = CausalTensor::new(a_1form.to_vec(), delta_f.shape().to_vec())? * m2;
    if m2_a.as_slice().iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "m^2 A has non-finite entries".into(),
        ));
    }

    // 3. Sum: J = delta F + m^2 A
    let j = delta_f + m2_a;

    if j.as_slice().iter().any(|v: &R| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Proca current J has non-finite entries".into(),
        ));
    }

    Ok(j)
}

/// Calculates the Electromagnetic Energy Density: $u = \frac{1}{2}(E^2 + B^2)$.
///
/// This is the $T^{00}$ component of the stress-energy tensor in natural units.
///
/// # Arguments
/// * `e` - Electric field vector $E$ (spatial components at indices 2, 3, 4).
/// * `b` - Magnetic field vector $B$ (spatial components at indices 2, 3, 4).
///
/// # Returns
/// * `Result<R, PhysicsError>` - Energy density scalar $u$.
///
/// # Errors
/// * `DimensionMismatch` - The metrics differ, or have fewer than five components.
/// * `NumericalInstability` - A non-finite input, squared magnitude or result.
///
/// # References
/// * Tong, D., "Electromagnetism," lecture notes, University of Cambridge (2015), Eq. 4.3.
pub fn energy_density_kernel<R>(
    e: &CausalMultiVector<R>,
    b: &CausalMultiVector<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive,
{
    if e.metric() != b.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch in Energy Density: {:?} vs {:?}",
            e.metric(),
            b.metric()
        )));
    }
    require_spatial_components(e, "Energy Density")?;

    if e.data().iter().any(|v| !v.is_finite()) || b.data().iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite input in Energy Density".into(),
        ));
    }

    let e_squared = e.euclidean_squared_magnitude_3d();
    let b_squared = b.euclidean_squared_magnitude_3d();

    if !e_squared.is_finite() || !b_squared.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite squared magnitude in Energy Density".into(),
        ));
    }

    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let u = half * (e_squared + b_squared);

    if !u.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite result in Energy Density".into(),
        ));
    }

    Ok(u)
}

/// Calculates the Electromagnetic Lagrangian Density: $\mathcal{L} = -\frac{1}{4} F_{\mu\nu} F^{\mu\nu}$.
///
/// In terms of E and B fields: $\mathcal{L} = \frac{1}{2}(E^2 - B^2)$ (West Coast convention).
///
/// # Arguments
/// * `e` - Electric field vector $E$ (spatial components at indices 2, 3, 4).
/// * `b` - Magnetic field vector $B$ (spatial components at indices 2, 3, 4).
///
/// # Returns
/// * `Result<R, PhysicsError>` - Lagrangian density scalar $\mathcal{L}$.
///
/// # Errors
/// * `DimensionMismatch` - The metrics differ, or have fewer than five components.
/// * `NumericalInstability` - A non-finite input, squared magnitude or result.
///
/// # References
/// * Dressel, J., Bliokh, K. Y., and Nori, F., "Spacetime algebra as a powerful tool for
///   electromagnetism," Physics Reports 589, 1-71 (2015), arXiv:1411.5002, Eq. 5.15.
pub fn lagrangian_density_kernel<R>(
    e: &CausalMultiVector<R>,
    b: &CausalMultiVector<R>,
) -> Result<R, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive,
{
    if e.metric() != b.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch in Lagrangian Density: {:?} vs {:?}",
            e.metric(),
            b.metric()
        )));
    }
    require_spatial_components(e, "Lagrangian Density")?;

    if e.data().iter().any(|v| !v.is_finite()) || b.data().iter().any(|v| !v.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite input in Lagrangian Density".into(),
        ));
    }

    let e_squared = e.euclidean_squared_magnitude_3d();
    let b_squared = b.euclidean_squared_magnitude_3d();

    if !e_squared.is_finite() || !b_squared.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite squared magnitude in Lagrangian Density".into(),
        ));
    }

    let half = R::from_f64(0.5)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.5) failed".into()))?;
    let lagrangian = half * (e_squared - b_squared);

    if !lagrangian.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite result in Lagrangian Density".into(),
        ));
    }

    Ok(lagrangian)
}
