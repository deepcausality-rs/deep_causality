/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

// =============================================================================
// Weak Field Operations Trait
// =============================================================================

use crate::PhysicsError;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::LatticeComplex;

/// Operations for the Weak Force — SU(2)_L gauge theory.
///
/// # Mathematical Foundation
///
/// The weak force is a non-abelian SU(2)_L gauge theory. Key features:
///
/// ## Field Strength (Non-Abelian)
/// ```text
/// W_μν^a = ∂_μ W_ν^a - ∂_ν W_μ^a + g ε^{abc} W_μ^b W_ν^c
/// ```
///
/// ## Propagators
/// ```text
/// D_W(q²) = 1 / (q² - M_W²)           (W boson)
/// D_Z(q²) = (g_V² + g_A²) / (q² - M_Z²)  (Z boson)
/// ```
///
/// ## Decay Width (Fermi Theory)
/// ```text
/// Γ = G_F² m⁵ / (192 π³)
/// ```
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110, 030001
///   (2024), Sec. 10, Eqs. (10.9) (muon lifetime, here without `F(ρ)` and the radiative
///   corrections) and (10.76a)–(10.76c) (W and Z widths, here without QCD corrections).
/// * Peskin, M. E., & Schroeder, D. V., "An Introduction to Quantum Field Theory," Addison-Wesley
///   (1995), Sec. 20.2 (the Glashow-Weinberg-Salam theory).
pub trait WeakFieldOps<S>
where
    S: RealField + Clone + FromPrimitive + Into<f64>,
{
    /// Creates a new Weak Interaction Field (SU(2)) with West Coast metric.
    fn new_field(
        base: deep_causality_topology::SimplicialManifold<S, S>,
        connection: CausalTensor<S>,
    ) -> Result<Self, PhysicsError>
    where
        Self: Sized;

    fn fermi_constant(&self) -> S;
    fn w_mass(&self) -> S;
    fn z_mass(&self) -> S;
    fn sin2_theta_w(&self) -> S;
    /// The W propagator factor `1 / (q² - M_W²)`.
    ///
    /// # Errors
    /// [`PhysicsError::NumericalInstability`] if `q²` is not finite, or equals `M_W²` to within 16
    /// units of rounding of the scalar type.
    fn charged_current_propagator(momentum_transfer_sq: S) -> Result<S, PhysicsError>;
    /// The Z propagator factor `(g_V² + g_A²) / (q² - M_Z²)` for the couplings of `fermion`.
    ///
    /// # Errors
    /// [`PhysicsError::NumericalInstability`] if `q²` is not finite, or equals `M_Z²` to within 16
    /// units of rounding of the scalar type.
    fn neutral_current_propagator(
        momentum_transfer_sq: S,
        fermion: &crate::WeakIsospin,
    ) -> Result<S, PhysicsError>;
    fn weak_decay_width(mass: S) -> Result<S, PhysicsError>;
    fn muon_lifetime() -> S;
    fn w_boson_width() -> S;
    fn z_boson_width() -> S;

    /// Computes the SU(2) field strength from the connection, with the coupling `g = 2 M_W / v`.
    ///
    /// ```text
    /// W_μν^a = ∂_μ W_ν^a - ∂_ν W_μ^a + g ε^{abc} W_μ^b W_ν^c
    /// ```
    ///
    /// `lattice` and `spacing` describe the grid the vertices of the base manifold lie on, as in
    /// `GaugeFieldOps::compute_field_strength_non_abelian`. On a lattice of shape `[1, 1, 1, 1]`
    /// the field is uniform and only the self-interaction is left.
    ///
    /// # Returns
    ///
    /// The field strength at the `V` vertices, shape `[V, 4, 4, 3]`.
    ///
    /// # Errors
    ///
    /// Returns `PhysicsError::TopologyError` if the lattice and the base manifold differ in the
    /// number of vertices, or if a spacing is not positive and finite.
    fn weak_field_strength(
        &self,
        lattice: &LatticeComplex<4, S>,
        spacing: &[S; 4],
    ) -> Result<CausalTensor<S>, PhysicsError>;
}
