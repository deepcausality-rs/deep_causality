/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

#[cfg(feature = "topology")]
use crate::LorentzianMetric;
use crate::PhysicsError;
#[cfg(feature = "topology")]
use crate::kernels::em::fields::require_codifferential;
use crate::kernels::finite::require_finite;
use alloc::vec;
use core::fmt::Debug;
use core::iter::Sum;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
#[cfg(feature = "topology")]
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::{CausalTensor, EinSumOp, Tensor};
#[cfg(feature = "topology")]
use deep_causality_topology::SimplicialManifold;

/// Calculates relativistic current density J^μ via covariant divergence.
///
/// # Physical Model
///
/// Computes the source current from Maxwell's equations:
/// $$ J^\mu = \nabla_\nu F^{\mu\nu} $$
///
/// which on a simplicial complex is the codifferential of the electromagnetic 2-form:
/// $$ J = \delta F $$
///
/// # The codifferential is the crate's, not this kernel's
///
/// δ is [`deep_causality_topology::SimplicialManifold::codifferential_of`], the adjoint of `d`
/// under the mass-matrix inner product:
///
/// ```text
/// δ_k = M_{k-1}^{-1} B_k M_k
/// ```
///
/// with `B_k` the **boundary** operator taking k-cells to (k−1)-cells. It is the boundary and not
/// the coboundary that δ needs: `Λ² → Λ¹`, so `J` lands on the 1-simplices where a current-density
/// 1-form belongs.
///
/// Going through this operator makes `δ² = 0` hold exactly, since
/// `δ_{k-1} δ_k = M^{-1} B_{k-1} B_k M` and `B_{k-1} B_k = 0`. That identity is charge
/// conservation, `∂_μ J^μ = 0`, and it holds whatever the mass matrices contain — which is what
/// makes it usable as an oracle here.
///
/// # Signature
///
/// `spacetime_metric` is read for its `dimension()` alone. `codifferential_of` builds a
/// Riemannian adjoint from the complex's mass matrices; the sign a Lorentzian signature
/// contributes to δ is applied nowhere in the crate, so a west coast metric and an east coast
/// metric yield the same answer. The current returned is the Riemannian codifferential of F.
///
/// # Arguments
/// * `em_manifold` - Manifold with electromagnetic 2-form F data on 2-simplices. It **must**
///   carry a Regge geometry: build it with `Manifold::with_metric`, since the codifferential
///   reads the mass matrices that geometry vends.
/// * `spacetime_metric` - Spacetime signature implementing `LorentzianMetric`
///
/// # Returns
/// Current density 1-form J as a `CausalTensor<R>`, indexed by the 1-simplices.
///
/// # Errors
/// * `DimensionMismatch` - The complex has no 2-simplices, or the spacetime metric fewer than four
///   dimensions.
/// * `CalculationError` - The manifold carries no metric, or its complex lacks a boundary or Hodge
///   star operator.
/// * `NumericalInstability` - A non-finite field or current.
///
/// # References
/// * Desbrun, M., Hirani, A. N., Leok, M., and Marsden, J. E., "Discrete Exterior Calculus,"
///   arXiv:math/0508341 (2005), Def. 6.2 (the discrete codifferential).
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eq. 1.77, there in Gaussian units.
#[cfg(feature = "topology")]
pub fn relativistic_current_kernel<R, M>(
    em_manifold: &SimplicialManifold<R, R>,
    spacetime_metric: &M,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq + Debug,
    M: LorentzianMetric,
{
    let complex = em_manifold.complex();
    let skeletons = complex.skeletons();

    // 1. Validate dimensions
    if skeletons.len() < 3 {
        return Err(PhysicsError::DimensionMismatch(
            "Requires at least 2-simplices for EM 2-form".into(),
        ));
    }

    if spacetime_metric.dimension() < 4 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Spacetime needs 4D, got {}D",
            spacetime_metric.dimension()
        )));
    }

    // 2. The codifferential of the 2-form needs a metric and the boundary operator.
    require_codifferential(em_manifold, 2, "Relativistic current")?;

    // 3. The operator counts stand in for the complex's own dimension: a 2-form on spacetime
    // needs a complex that carries 3-simplices, which a 4D metric alone does not establish.
    // `Manifold::with_metric` has already built the Hodge ⋆ operators, so this reads the cache.
    let hodge_ops = complex.hodge_star_operators()?;

    if hodge_ops.len() < 4 {
        return Err(PhysicsError::CalculationError(format!(
            "Missing Hodge star operators: need 4, have {}",
            hodge_ops.len()
        )));
    }

    // 4. Extract F as 2-form data from manifold
    // Data layout: [0-simplices | 1-simplices | 2-simplices | ...]
    let n0 = skeletons[0].simplices().len();
    let n1 = skeletons[1].simplices().len();
    let n2 = skeletons[2].simplices().len();

    let data = em_manifold.data().as_slice();
    if data.len() < n0 + n1 + n2 {
        return Err(PhysicsError::CalculationError(
            "Manifold data too short for 2-form extraction".into(),
        ));
    }

    let f_2form = &data[n0 + n1..n0 + n1 + n2];

    require_finite(f_2form, "Non-finite field in the relativistic current")?;

    // 5. J = δF, a 1-form on the 1-simplices.
    let current = em_manifold.codifferential_of(f_2form, 2);
    require_finite(current.as_slice(), "Non-finite relativistic current")?;
    Ok(current)
}

/// Calculates the electromagnetic stress-energy tensor $T^{\mu\nu}_{EM}$.
/// $$ T^{\mu\nu} = F^{\mu\alpha}F^\nu_\alpha - \frac{1}{4} g^{\mu\nu} F_{\alpha\beta}F^{\alpha\beta} $$
///
/// The formula belongs to the signature $(-,+,+,+)$, where $T^{00}$ is the energy density. With
/// $(+,-,-,-)$ it gives $-T^{\mu\nu}$.
///
/// # Arguments
/// *   `em_tensor` - Electromagnetic tensor $F^{\mu\nu}$ (Rank 2, Contravariant).
/// *   `metric` - Metric tensor $g_{\mu\nu}$ (Rank 2, Covariant).
///
/// # Returns
/// *   `Result<CausalTensor<R>, PhysicsError>` - Stress-energy tensor $T^{\mu\nu}$.
///
/// # Errors
/// * `DimensionMismatch` - A tensor that is not rank 2.
/// * `NumericalInstability` - A non-finite input or result.
/// * The tensor error of a failed product or of a singular metric.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997), Eq. 1.111,
///   there in Gaussian units.
pub fn energy_momentum_tensor_em_kernel<R>(
    em_tensor: &CausalTensor<R>,
    metric: &CausalTensor<R>,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + FromPrimitive + Sum + Default + PartialOrd + Debug,
{
    if em_tensor.num_dim() != 2 || metric.num_dim() != 2 {
        return Err(PhysicsError::DimensionMismatch(
            "Tensors must be Rank 2".into(),
        ));
    }

    for tensor in [em_tensor, metric] {
        require_finite(
            tensor.as_slice(),
            "Non-finite input in the electromagnetic stress-energy tensor",
        )?;
    }

    // 1. Compute covariant F_αβ = g_αμ * F^μν * g_νβ
    let gf = metric.matmul(em_tensor)?;
    let f_lower = gf.matmul(metric)?;

    // 2. Compute Scalar F^2 = F^ab * F_ab (Contraction)
    let f2_op =
        EinSumOp::<R>::contraction(em_tensor.clone(), f_lower.clone(), vec![0, 1], vec![0, 1]);
    let f2_tensor = CausalTensor::ein_sum(&f2_op)?;
    let f2_val = f2_tensor
        .as_slice()
        .first()
        .copied()
        .ok_or_else(|| PhysicsError::CalculationError("Scalar contraction failed".into()))?;

    // 3. Compute Term 1: T1^uv = F^ua * F^v_a
    let f_mixed = em_tensor.matmul(metric)?;
    let f_mixed_t_op = EinSumOp::<R>::transpose(f_mixed.clone(), vec![1, 0]);
    let f_mixed_t = CausalTensor::ein_sum(&f_mixed_t_op)?;
    let term1 = em_tensor.matmul(&f_mixed_t)?;

    // 4. Compute Term 2: 1/4 * g^uv * F^2
    let metric_inv = metric.inverse()?;
    let quarter = R::from_f64(0.25)
        .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64(0.25) failed".into()))?;
    let term2 = metric_inv * (quarter * f2_val);

    // 5. Result T = Term1 - Term2
    let stress_energy = term1 - term2;

    require_finite(
        stress_energy.as_slice(),
        "Non-finite electromagnetic stress-energy tensor",
    )?;

    Ok(stress_energy)
}
