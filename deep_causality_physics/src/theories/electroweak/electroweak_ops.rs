/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::{EM, ElectroweakParams, PhysicsError};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{GaugeField, SimplicialManifold, U1};

pub trait ElectroweakOps<S>
where
    S: RealField + Clone + FromPrimitive + Into<f64>,
{
    /// Creates a new Electroweak Field (SU(2) x U(1)) with West Coast metric.
    fn new_field(
        base: SimplicialManifold<S, S>,
        connection: CausalTensor<S>,
    ) -> Result<Self, PhysicsError>
    where
        Self: Sized;

    /// Returns the Standard Model parameters.
    fn standard_model_params() -> ElectroweakParams<S>;
    /// The photon field `A = B cos θ_W + W³ sin θ_W`.
    ///
    /// # References
    /// * Navas, S., et al. (Particle Data Group), Phys. Rev. D 110, 030001 (2024), Sec. 10, Eq. (10.3a).
    fn extract_photon(&self) -> Result<EM<S>, PhysicsError>;
    /// The Z field `Z = W³ cos θ_W - B sin θ_W`.
    ///
    /// # References
    /// * Navas, S., et al. (Particle Data Group), Phys. Rev. D 110, 030001 (2024), Sec. 10, Eq. (10.3c).
    fn extract_z(&self) -> Result<GaugeField<U1, S, S>, PhysicsError>;
    fn sin2_theta_w(&self) -> S;
    fn w_mass(&self) -> S;
    fn z_mass(&self) -> S;
}
