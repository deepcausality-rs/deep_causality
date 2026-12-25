/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Metropolis algorithm for Monte Carlo gauge field updates.
//!
//! The Metropolis algorithm is a Markov chain Monte Carlo method for
//! importance sampling gauge configurations according to the Boltzmann weight.

use crate::types::gauge::link_variable::random::RandomField;
use crate::{GaugeGroup, LatticeCell, LatticeGaugeField, LinkVariable, TopologyError};
use deep_causality_algebra::{ComplexField, DivisionAlgebra, Field, Real, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive};
use deep_causality_stats::RandomExt;
use std::fmt::Debug;

// ============================================================================
// Metropolis Updates
// ============================================================================

impl<
    G: GaugeGroup,
    const D: usize,
    M: Field + Copy + Default + PartialOrd + Debug + ComplexField<R> + DivisionAlgebra<R>,
    R: RealField + FromPrimitive + ToPrimitive,
    S,
> LatticeGaugeField<G, D, M, R, S>
{
    /// Perform a single Metropolis update on a link.
    ///
    /// Proposes a random modification to link U and accepts or rejects
    /// based on the Metropolis criterion.
    ///
    /// # Algorithm
    ///
    /// 1. Propose: U' = R · U where R is a random element of the unitary gauge group near identity
    /// 2. Compute: ΔS = `S[U'] - S[U]` using the local action change
    /// 3. Accept with probability: min(1, e^{-ΔS})
    ///
    /// # Mathematics
    ///
    /// The Metropolis algorithm satisfies detailed balance:
    ///
    /// $$`P[U] \cdot T(U \to U') = P[U'] \cdot T(U' \to U)`$$
    ///
    /// where `$P[U] \propto e^{-S[U]}$` is the Boltzmann distribution.
    ///
    /// # Arguments
    ///
    /// * `edge` - The link (1-cell) to update
    /// * `epsilon` - Proposal width (smaller = higher acceptance, slower decorrelation)
    /// * `rng` - Random number generator
    ///
    /// # Returns
    ///
    /// `Ok(true)` if update was accepted, `Ok(false)` if rejected.
    ///
    /// # Errors
    ///
    /// Returns error if `epsilon` is not positive, if `edge` is not an edge of the lattice, if the
    /// gauge group is not unitary ([`GaugeGroup::IS_UNITARY`]), or if link creation fails.
    pub fn try_metropolis_update<RngType>(
        &mut self,
        edge: &LatticeCell<D>,
        epsilon: R,
        rng: &mut RngType,
    ) -> Result<bool, TopologyError>
    where
        RngType: deep_causality_stats::Rng,
        M: RandomField + DivisionAlgebra<R> + Field + ComplexField<R>,
        R: RealField,
    {
        if epsilon <= R::zero() {
            return Err(TopologyError::LatticeGaugeError(
                "Invalid Metropolis epsilon: (must be > 0)".to_string(),
            ));
        }

        // Get current link
        let current = self.get_link_or_identity(edge);

        // Generate a small random perturbation
        let perturbation = self.generate_small_su_n_update(epsilon, rng)?;

        // Propose: U' = R · U
        let proposed = perturbation.mul(&current);

        // Compute action change (negative means lower action = favorable)
        // Returns R
        let delta_s = self.try_local_action_change(edge, &proposed)?;

        // Metropolis accept/reject
        let accept = if delta_s < R::zero() {
            // Always accept if action decreases
            true
        } else {
            // Accept with probability exp(-ΔS)
            let rnd: f64 = rng.random();
            let r = R::from_f64(rnd).ok_or_else(|| {
                TopologyError::LatticeGaugeError("Failed to convert random value to T".to_string())
            })?;

            if !delta_s.is_finite() {
                false // Reject NaN/Inf actions
            } else {
                r < Real::exp(-delta_s)
            }
        };

        if accept {
            self.set_link(edge.clone(), proposed);
        }

        Ok(accept)
    }

    /// Perform a full Metropolis sweep over all links.
    ///
    /// Updates each link once in a sequential sweep, in lattice order. The order is fixed, so
    /// a run is reproducible from its seed.
    ///
    /// # Physics
    ///
    /// A single sweep updates each of the D × V links once (V = lattice volume).
    /// Multiple sweeps are needed for thermalization and to reduce autocorrelation.
    ///
    /// Typical simulation structure:
    /// 1. Thermalization: 100-1000 sweeps (discard)
    /// 2. Measurements: Every N sweeps to reduce autocorrelation
    ///
    /// # Arguments
    ///
    /// * `epsilon` - Proposal width (tune for ~50% acceptance rate)
    /// * `rng` - Random number generator
    ///
    /// # Returns
    ///
    /// The acceptance rate (fraction of accepted updates).
    ///
    /// # Errors
    ///
    /// Returns error if any update fails.
    pub fn try_metropolis_sweep<RngType>(
        &mut self,
        epsilon: R,
        rng: &mut RngType,
    ) -> Result<f64, TopologyError>
    where
        RngType: deep_causality_stats::Rng,
        M: RandomField + DivisionAlgebra<R> + Field + ComplexField<R>,
        R: RealField,
    {
        // Each update below draws from `rng`, so the sweep order decides how the stream is
        // consumed and therefore whether a run is reproducible from its seed. `link_cells`
        // walks the flat link table, which fixes that order: sites row-major, directions
        // ascending at each site.
        //
        // A fixed order leaves the chain's stationary distribution alone: each single-link
        // update satisfies detailed balance on its own, and composing them in any fixed order
        // preserves the target measure.
        let edges = self.link_cells();
        let total = edges.len();

        if total == 0 {
            return Ok(0.0);
        }

        let mut accepted = 0usize;

        for edge in edges {
            if self.try_metropolis_update(&edge, epsilon, rng)? {
                accepted += 1;
            }
        }

        Ok(accepted as f64 / total as f64)
    }

    /// Generate a small element of a unitary gauge group near identity for Metropolis proposals.
    ///
    /// Creates `R ≈ 𝟙 + iεX`, the first-order expansion of `exp(iεX)`, where `X` is a random
    /// Hermitian matrix with the blocks of [`GaugeGroup::block_dims`], traceless in every SU(n)
    /// factor.
    ///
    /// # Why the generator enters multiplied by `i`
    ///
    /// The Lie algebra of SU(N) is the anti-Hermitian traceless matrices, which physics writes as
    /// `iX` for Hermitian traceless `X`. Multiplying by `i` is what puts the proposal in the group:
    /// `(𝟙 + iεX)†(𝟙 + iεX) = 𝟙 + ε²X²`, so `R` is unitary to first order and `project_sun` has an
    /// `O(ε²)` residual to clean up.
    ///
    /// A Hermitian `𝟙 + εX` instead lands in the positive-definite Hermitian matrices for small
    /// `ε`, and the unitary polar factor of such a matrix is exactly `𝟙`. `project_sun` would then
    /// return the identity for every draw, every proposal would be `U' = U`, every `ΔS` would be
    /// zero, and the sweep would report 100% acceptance while leaving the field where it started.
    fn generate_small_su_n_update<RngType>(
        &self,
        epsilon: R,
        rng: &mut RngType,
    ) -> Result<LinkVariable<G, M, R>, TopologyError>
    where
        RngType: deep_causality_stats::Rng,
        M: RandomField + DivisionAlgebra<R> + Field + ComplexField<R>,
        R: RealField,
    {
        // Start with identity
        let result = LinkVariable::<G, M, R>::try_identity().map_err(TopologyError::from)?;

        // Add small random perturbation
        let n = G::matrix_dim();
        let data = result.as_slice();
        let mut new_data = data.to_vec();

        // The scale is `iε`, which is what carries X into the Lie algebra of SU(N).
        let eps_m = M::from_re_im(R::zero(), epsilon);

        // Create a traceless Hermitian matrix X in `new_data` buffer
        let mut x_data = vec![M::zero(); n * n];

        // Each factor of the group has a generator of its own, in its diagonal block.
        let mut start = 0;
        for size in G::block_dims() {
            let end = start + size;

            // 1. Fill off-diagonal elements (upper triangular) and mirror to lower triangular
            //    (Hermitian)
            for i in start..end {
                for j in (i + 1)..end {
                    let r_val = M::generate_uniform(rng);
                    x_data[i * n + j] = r_val;
                    x_data[j * n + i] = ComplexField::conjugate(&r_val);
                }
            }

            // 2. Fill diagonal elements.
            //
            // U(1) is not SU(1). Its generator is a phase, so the Lie algebra is the real line,
            // whereas the *traceless* Hermitian 1x1 matrices are {0}. Applying the SU(N) traceless
            // constraint at size 1 would therefore zero X, make every proposal the identity, and
            // freeze the field at 100% acceptance. The two cases are kept apart for that reason.
            if size == 1 {
                let r_val = M::generate_uniform(rng);
                x_data[start * n + start] = r_val + ComplexField::conjugate(&r_val);
            } else if size >= 2 {
                // Every element but the last is a random real value (imaginary part = 0 for a
                // Hermitian diagonal). The last one makes the trace vanish.
                let mut diagonal_sum = M::zero();
                for i in start..(end - 1) {
                    let r_val = M::generate_uniform(rng);
                    let val = r_val + ComplexField::conjugate(&r_val);
                    x_data[i * n + i] = val;
                    diagonal_sum = diagonal_sum + val;
                }
                x_data[(end - 1) * n + (end - 1)] = M::zero() - diagonal_sum;
            }
            start = end;
        }

        // 3. Compute U' = I + i·epsilon·X, the first-order expansion of exp(i·epsilon·X).
        for i in 0..(n * n) {
            new_data[i] = new_data[i] + eps_m * x_data[i];
        }

        // Create perturbed matrix and project to the gauge group. `new_data` is already the row-major
        // `n x n` buffer a link holds, so it is handed over directly.
        let perturbed = LinkVariable::from_matrix_unchecked(new_data);
        perturbed.project_sun().map_err(TopologyError::from)
    }
}
