/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use crate::kernels::em::fields::require_codifferential;
use crate::kernels::finite::require_finite;
use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::SimplicialManifold;

/// Calculates the Klein-Gordon operator action: $(\Delta + m^2)\psi$.
///
/// $\Delta$ is the positive Hodge Laplacian of the manifold, $-\nabla^2$ in flat space, so this is the
/// Klein-Gordon operator $\partial_t^2 - \nabla^2 + m^2$ on a static field.
///
/// # Errors
/// * [`PhysicsError::DimensionMismatch`] if the field is shorter than the vertex count.
/// * [`PhysicsError::CalculationError`] if a complex with edges carries no metric or no boundary
///   operator.
/// * [`PhysicsError::NumericalInstability`] if the mass, the field or the result is not finite.
///
/// # References
/// * Peskin, M. E., & Schroeder, D. V., "An Introduction to Quantum Field Theory," Addison-Wesley
///   (1995), Ch. 2 (the Klein-Gordon field).
pub fn klein_gordon_kernel<R>(
    psi_manifold: &SimplicialManifold<R, R>,
    mass: R,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq + Debug,
{
    if psi_manifold.complex().skeletons().len() > 1 {
        require_codifferential(psi_manifold, 1, "Klein-Gordon")?;
    }
    let laplacian = psi_manifold.laplacian(0);

    require_finite(&[mass], "Mass is not finite in Klein-Gordon")?;
    require_finite(
        laplacian.as_slice(),
        "Laplacian contains non-finite entries",
    )?;

    let m2 = mass * mass;
    require_finite(&[m2], "m^2 overflowed in Klein-Gordon")?;
    let psi_data = psi_manifold.data();

    let vertex_count = laplacian.len();
    if psi_data.len() < vertex_count {
        return Err(PhysicsError::DimensionMismatch(
            "psi_data is smaller than laplacian data".to_string(),
        ));
    }
    let psi_vertex_data = &psi_data.as_slice()[..vertex_count];
    require_finite(psi_vertex_data, "psi data contains non-finite entries")?;
    let psi_vertex_tensor =
        CausalTensor::new(psi_vertex_data.to_vec(), laplacian.shape().to_vec())?;
    let m2_psi = psi_vertex_tensor * m2;
    require_finite(m2_psi.as_slice(), "m^2 * psi produced non-finite entries")?;

    let result = laplacian + m2_psi;
    require_finite(
        result.as_slice(),
        "Klein-Gordon result contains non-finite entries",
    )?;

    Ok(result)
}
