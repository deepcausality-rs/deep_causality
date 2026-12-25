/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::error::PhysicsError;
use crate::kernels::finite::require_finite;
use alloc::format;
use deep_causality_algebra::RealField;
use deep_causality_multivector::{CausalMultiVector, MultiVector};

// Kernels

/// Calculates the magnetic force component of the Lorentz Force: $F = J \times B$.
///
/// In Geometric Algebra, this is computed via the outer product $J \wedge B$, representing the
/// force as a bivector (torque-like/plane) in this implementation.
/// To recover the vector force in 3D, one would typically take the dual.
///
/// # Arguments
/// * `j` - Current density vector $J$.
/// * `b` - Magnetic field vector $B$.
///
/// # Returns
/// * `Ok(CausalMultiVector<R>)` - Force bivector ($J \wedge B$).
///
/// # Errors
/// * `DimensionMismatch` - The metrics differ.
/// * `NumericalInstability` - A non-finite input or result.
///
/// # References
/// * Tong, D., "Electromagnetism," lecture notes, University of Cambridge (2015), Eq. 1.3.
pub fn lorentz_force_kernel<R>(
    j: &CausalMultiVector<R>,
    b: &CausalMultiVector<R>,
) -> Result<CausalMultiVector<R>, PhysicsError>
where
    R: RealField,
{
    if j.metric() != b.metric() {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric mismatch in Lorentz Force: {:?} vs {:?}",
            j.metric(),
            b.metric()
        )));
    }
    // The product skips zero coefficients, so a non-finite component can leave no trace in it.
    for mv in [j, b] {
        require_finite(mv.data(), "Non-finite input in Lorentz force")?;
    }
    let f = j.outer_product(b);
    require_finite(f.data(), "Non-finite value in Lorentz force (J ∧ B)")?;
    Ok(f)
}
