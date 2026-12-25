/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

// =============================================================================
// GR Operations Trait
// =============================================================================

// =============================================================================
// GR Operations Trait
// =============================================================================

use crate::{NEWTONIAN_CONSTANT_OF_GRAVITATION, PhysicsError, SPEED_OF_LIGHT};
use deep_causality_algebra::{Field, RealField};
use deep_causality_num::{Float, FromPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::LatticeComplex;

/// Represents (Position, Velocity) state vector
pub type GeodesicState<S> = (Vec<S>, Vec<S>);

/// Operations for General Relativity — SO(3,1) Lorentz Gauge Theory.
///
/// # Mathematical Foundation
///
/// GR is formulated as a gauge theory with the Lorentz group:
///
/// ## Connection (Christoffel Symbols, Coordinate Basis)
/// ```text
/// Γ^ρ_μν = ½ g^ρσ (∂_μ g_νσ + ∂_ν g_μσ - ∂_σ g_μν)
/// ```
///
/// ## Curvature (Riemann Tensor)
/// ```text
/// R^ρ_σμν = ∂_μ Γ^ρ_νσ - ∂_ν Γ^ρ_μσ + Γ^ρ_μλ Γ^λ_νσ - Γ^ρ_νλ Γ^λ_μσ
/// ```
/// In an orthonormal frame the connection is the spin connection `ω_μ^a`, and the curvature is
/// computed from it via `GaugeFieldOps::compute_field_strength_non_abelian`.
///
/// ## Geodesic Deviation
/// ```text
/// D²ξ^μ/Dτ² = -R^μ_νρσ u^ν ξ^ρ u^σ
/// ```
/// Computed via `geodesic_deviation_kernel`.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eqs. (3.21) (Christoffel symbols), (3.67) (Riemann tensor), (3.90) and
///   (3.92) (Ricci tensor and scalar), (3.95) (Einstein tensor), (3.113) (geodesic deviation) and
///   (3.47) (geodesics).
/// * Gourgoulhon, E., "3+1 Formalism and Bases of Numerical Relativity," arXiv:gr-qc/0703035 (2007),
///   Eq. (4.66) (momentum constraint).
pub trait GrOps<S>
where
    S: Field + Float + Clone + FromPrimitive + Into<f64>,
{
    // -------------------------------------------------------------------------
    // Curvature Invariants
    // -------------------------------------------------------------------------

    /// Computes the Ricci tensor R_μν by contraction of Riemann.
    ///
    /// # Mathematical Definition
    /// ```text
    /// R_μν = R^ρ_μρν = g^ρσ R_ρμσν
    /// ```
    fn ricci_tensor(&self) -> Result<CausalTensor<S>, PhysicsError>;

    /// Computes the Ricci scalar R (scalar curvature).
    ///
    /// # Mathematical Definition
    /// ```text
    /// R = g^μν R_μν
    /// ```
    fn ricci_scalar(&self) -> Result<S, PhysicsError>;

    /// Computes the Einstein tensor G_μν.
    ///
    /// # Mathematical Definition
    /// ```text
    /// G_μν = R_μν - ½ R g_μν
    /// ```
    /// Uses `einstein_tensor_kernel` with the metric of the field, and returns an error when that
    /// metric is singular.
    fn einstein_tensor(&self) -> Result<CausalTensor<S>, PhysicsError>;

    /// Computes the Kretschmann scalar K in **geometric units**.
    ///
    /// # Mathematical Definition
    /// ```text
    /// K = R_μνρσ R^μνρσ
    /// ```
    /// For Schwarzschild: K = 48M²/r⁶
    ///
    /// # Units
    /// Returns scalar curvature in **geometric units** (`m⁻⁴`).
    /// For curvature radius in meters, use [`Self::kretschmann_curvature_radius`].
    fn kretschmann_scalar(&self) -> Result<S, PhysicsError>;

    /// Computes the curvature radius from Kretschmann scalar in **SI units**.
    ///
    /// # Mathematical Definition
    /// ```text
    /// R_curv = K^(-1/4)
    /// ```
    ///
    /// # Units
    /// Returns curvature radius in **meters**.
    ///
    /// # Conversion
    /// Takes the 4th root of 1/K to convert from `m⁻⁴` to `m`. The radius is infinite for `K = 0`.
    ///
    /// # Errors
    /// [`PhysicsError::CalculationError`] if K is negative, as in parts of the Kerr spacetime, or NaN;
    /// otherwise as [`Self::kretschmann_scalar`].
    fn kretschmann_curvature_radius(&self) -> Result<S, PhysicsError> {
        let k = self.kretschmann_scalar()?;
        if k == S::zero() {
            return Ok(S::infinity());
        }
        if k.is_nan() || k < S::zero() {
            return Err(PhysicsError::CalculationError(
                "Curvature radius requires a non-negative Kretschmann scalar".into(),
            ));
        }
        // 1.0 / k.powf(0.25)
        let quart = lift::<S>(0.25);
        Ok(S::one() / k.powf(quart))
    }

    // -------------------------------------------------------------------------
    // Geodesic Motion
    // -------------------------------------------------------------------------

    /// Computes geodesic deviation (tidal acceleration) in **geometric units**.
    ///
    /// # Mathematical Definition
    /// ```text
    /// D²ξ^μ/Dτ² = -R^μ_νρσ u^ν ξ^ρ u^σ
    /// ```
    /// Uses `geodesic_deviation_kernel`.
    ///
    /// # Units
    /// Returns acceleration in **geometric units** (`m⁻²`).
    /// For SI units (`m/s²`), use [`Self::geodesic_deviation_si`].
    fn geodesic_deviation(&self, velocity: &[S], separation: &[S]) -> Result<Vec<S>, PhysicsError>;

    /// Computes geodesic deviation (tidal acceleration) in **SI units**.
    ///
    /// # Mathematical Definition
    /// ```text
    /// a^μ = -c² × R^μ_νρσ u^ν ξ^ρ u^σ
    /// ```
    ///
    /// # Units
    /// Returns acceleration in **SI units** (`m/s²`).
    ///
    /// # Conversion
    /// Multiplies geometric result by `c² ≈ 8.99 × 10¹⁶ m²/s²`.
    fn geodesic_deviation_si(
        &self,
        velocity: &[S],
        separation: &[S],
    ) -> Result<Vec<S>, PhysicsError> {
        let geometric = self.geodesic_deviation(velocity, separation)?;
        let c = lift::<S>(SPEED_OF_LIGHT);
        let c2 = c * c;
        Ok(geometric.into_iter().map(|v| v * c2).collect())
    }

    /// Integrates the geodesic equation numerically.
    ///
    /// # Mathematical Definition
    /// ```text
    /// d²x^μ/dτ² + Γ^μ_νρ (dx^ν/dτ)(dx^ρ/dτ) = 0
    /// ```
    /// Uses `geodesic_integrator_kernel` (RK4).
    ///
    /// # Errors
    /// The kernel needs Christoffel symbols of shape `[4, 4, 4]` and receives the connection slot,
    /// which holds the metric in shape `[N, 4, 6]`. It returns [`PhysicsError::DimensionMismatch`] for
    /// that shape; call the kernel with Christoffel symbols instead.
    fn solve_geodesic(
        &self,
        initial_position: &[S],
        initial_velocity: &[S],
        proper_time_step: S,
        num_steps: usize,
    ) -> Result<Vec<GeodesicState<S>>, PhysicsError>;

    /// Computes proper time along a worldline in **geometric units**.
    ///
    /// # Mathematical Definition
    /// ```text
    /// τ = ∫ √(-g_μν dx^μ dx^ν)
    /// ```
    /// Uses `proper_time_kernel` with the metric of the field, which must have a single point.
    ///
    /// # Units
    /// Returns proper time in **geometric units** (meters).
    /// For SI units (seconds), use [`Self::proper_time_si`].
    fn proper_time(&self, path: &[Vec<S>]) -> Result<S, PhysicsError>;

    /// Computes proper time along a worldline in **SI units**.
    ///
    /// # Units
    /// Returns proper time in **seconds**.
    ///
    /// # Conversion
    /// Divides geometric result by `c ≈ 2.998 × 10⁸ m/s`.
    fn proper_time_si(&self, path: &[Vec<S>]) -> Result<S, PhysicsError> {
        let geometric = self.proper_time(path)?;
        let c = lift::<S>(SPEED_OF_LIGHT);
        Ok(geometric / c)
    }

    /// Parallel transports a vector along a path.
    ///
    /// # Mathematical Definition
    /// ```text
    /// Dv^μ/dλ = dv^μ/dλ + Γ^μ_νρ (dx^ν/dλ) v^ρ = 0
    /// ```
    /// Uses `parallel_transport_kernel`.
    ///
    /// # Errors
    /// [`PhysicsError::DimensionMismatch`] for the metric in the connection slot, as
    /// [`Self::solve_geodesic`]; call the kernel with Christoffel symbols instead.
    fn parallel_transport(
        &self,
        initial_vector: &[S],
        path: &[Vec<S>],
    ) -> Result<Vec<S>, PhysicsError>;

    // -------------------------------------------------------------------------
    // Metric Utilities
    // -------------------------------------------------------------------------

    /// Returns the metric tensor g_μν as stored in the connection slot, shape `[N, 4, 6]`: columns 0
    /// to 3 hold the components and columns 4 and 5 are padding.
    fn metric_tensor(&self) -> &CausalTensor<S>;

    /// Computes the Schwarzschild radius for a given mass.
    ///
    /// # Mathematical Definition
    /// ```text
    /// r_s = 2GM/c²
    /// ```
    fn schwarzschild_radius(mass_kg: S) -> S {
        let two = lift::<S>(2.0);
        let g = lift::<S>(NEWTONIAN_CONSTANT_OF_GRAVITATION);
        let c = lift::<S>(SPEED_OF_LIGHT);
        (two * g * mass_kg) / (c * c)
    }

    /// Computes the curvature of the Lorentz connection in the `connection` slot.
    ///
    /// # Mathematical Definition
    ///
    /// Uses `GaugeFieldOps::compute_field_strength_non_abelian` with coupling one to compute:
    /// ```text
    /// R_μν^a = ∂_μ ω_ν^a - ∂_ν ω_μ^a + f^{bca} ω_μ^b ω_ν^c
    /// ```
    ///
    /// `ω_μ^a` is the spin connection: `μ` is a coordinate index and `a` numbers the generators of
    /// `SO3_1`, the rotations J₁, J₂, J₃ and then the boosts K₁, K₂, K₃. Coordinate-basis Christoffel
    /// symbols `Γ^ν_μλ` are not a valid input. With a tetrad `e_B^ν` and its inverse `e^A_ν` they
    /// convert by
    /// ```text
    /// ω_μ^A_B = e^A_ν (∂_μ e_B^ν + Γ^ν_μλ e_B^λ)
    /// ω_μ^{J₁} = ω_μ^3_2,  ω_μ^{J₂} = ω_μ^1_3,  ω_μ^{J₃} = ω_μ^2_1,  ω_μ^{K_i} = ω_μ^i_0
    /// ```
    /// where the frame index 0 is time. This method does not perform the conversion.
    ///
    /// # Prerequisites
    ///
    /// For this method to produce meaningful results, the GR field's `connection` slot
    /// must contain `ω_μ^a` in shape `[N, 4, 6]` rather than the metric tensor. The curvature is
    /// computed at the vertices of the base manifold, whose entries come first in the slot.
    ///
    /// # Arguments
    ///
    /// * `lattice` - Shape and boundary conditions of the grid the vertices of the base manifold
    ///   lie on. Vertex `p` of the base manifold is vertex `p` of `lattice.cells(0)`
    /// * `spacing` - Distance of neighbouring points along each axis
    ///
    /// # Returns
    ///
    /// The curvature `R_μν^a` at the `V` vertices, shape `[V, 4, 4, 6]`. The Lie-algebra index
    /// stands for the frame pair, and the generator order differs from the index pairs that
    /// `expand_lie_to_riemann` reads, so this tensor is not a `field_strength` for the curvature
    /// invariants of this trait.
    ///
    /// # Errors
    ///
    /// Returns `PhysicsError::TopologyError` if the lattice and the base manifold differ in the
    /// number of vertices, or if a spacing is not positive and finite.
    fn compute_riemann_from_christoffel(
        &self,
        lattice: &LatticeComplex<4, S>,
        spacing: &[S; 4],
    ) -> Result<CausalTensor<S>, PhysicsError>
    where
        S: RealField;

    /// Computes the ADM momentum constraint across all manifold points.
    ///
    /// # Mathematical Definition
    ///
    /// The momentum constraint in the 3+1 formalism is:
    /// ```text
    /// M_i = D_j (K^j_i - δ^j_i K) - 8πj_i
    /// ```
    ///
    /// where:
    /// - D_j is the covariant derivative on the spatial slice
    /// - K^j_i is the extrinsic curvature (mixed indices)
    /// - K = K^j_j is the trace (mean curvature)
    /// - j_i is the matter momentum density
    ///
    /// # Uniform fields only
    ///
    /// The derivatives need the distance and direction of neighbouring points, which this method does
    /// not receive. It evaluates fields that are the same at every point, where `D_j T^j_i = 0` and
    /// `M_i = -8πj_i`, and refuses all others. A field with a single point counts as uniform.
    /// [`AdmOps::momentum_constraint`](crate::AdmOps) evaluates the connection terms at a point from
    /// given Christoffel symbols.
    ///
    /// # Arguments
    ///
    /// * `extrinsic_curvature` - K_ij at all manifold points, shape `[N, 3, 3]`, or one uniform value
    ///   of shape `[3, 3]`
    /// * `matter_momentum` - Optional momentum density j_i, three elements for each point of
    ///   `extrinsic_curvature`
    ///
    /// # Returns
    ///
    /// Momentum constraint M_i, shape `[N, 3]`, or `[3]` for a uniform value.
    ///
    /// # Errors
    ///
    /// * [`PhysicsError::DimensionMismatch`] if a shape differs from the above, or the metric is not
    ///   stored as `[N, 4, 6]`.
    /// * [`PhysicsError::NumericalInstability`] if the spatial metric is singular or not finite.
    /// * [`PhysicsError::CalculationError`] if the metric or the extrinsic curvature varies between
    ///   points.
    fn momentum_constraint_field(
        &self,
        extrinsic_curvature: &CausalTensor<S>,
        matter_momentum: Option<&CausalTensor<S>>,
    ) -> Result<CausalTensor<S>, PhysicsError>;
}
