/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Continuum limit quantities for lattice gauge theory.
//!
//! These methods extract continuum field theory quantities from lattice configurations.

use super::utils::link_index;
use crate::traits::cellular_complex::CellularComplex;
use crate::{GaugeGroup, LatticeCell, LatticeGaugeField, LinkVariable, TopologyError};
use deep_causality_algebra::{ComplexField, DivisionAlgebra, Field, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive};

use std::fmt::Debug;

// ============================================================================
// Continuum Limit Quantities
// ============================================================================

impl<
    G: GaugeGroup,
    const D: usize,
    M: Field + Copy + Default + PartialOrd + Debug + ComplexField<R> + DivisionAlgebra<R>,
    R: RealField + FromPrimitive + ToPrimitive,
    S,
> LatticeGaugeField<G, D, M, R, S>
{
    /// Extract the naive lattice field strength tensor F_μν.
    ///
    /// Computes an approximation to the continuum field strength from the plaquette.
    ///
    /// # Mathematics
    ///
    /// The clover (symmetric) definition uses plaquettes centered at site x:
    ///
    /// $$\tilde F_{\mu\nu}(x) = -\frac{i}{8a^2}\left[Q_{\mu\nu}(x) - Q_{\mu\nu}^\dagger(x)\right]$$
    ///
    /// where $Q_{\mu\nu}$ is the sum of four plaquettes ("clover") around x.
    ///
    /// For the naive (asymmetric) discretization used here, with $\Delta = U_{\mu\nu}(x) -
    /// U_{\mu\nu}^\dagger(x)$:
    ///
    /// $$i a^2 F_{\mu\nu}(x) \approx \frac{1}{2} \Delta - \frac{1}{2N} \text{Tr} \Delta$$
    ///
    /// The sign follows $U_{\mu\nu} = \exp(i a^2 F_{\mu\nu})$ with a Hermitian $F_{\mu\nu}$. The
    /// anti-Hermitian traceless part of the plaquette is the field tensor of M. Lüscher,
    /// *Properties and uses of the Wilson flow in lattice QCD*, JHEP 08 (2010) 071,
    /// arXiv:1006.4518, fig. 1, taken there of the average of four plaquettes.
    ///
    /// The trace is subtracted in every SU(n) factor of the gauge group. A U(1) factor keeps it,
    /// because its Lie algebra is the imaginary line.
    ///
    /// # Physics
    ///
    /// The field strength tensor encodes:
    /// - **Electric field:** $E_i = F_{0i}$
    /// - **Magnetic field:** $B_i = \frac{1}{2}\epsilon_{ijk} F_{jk}$
    ///
    /// For SU(N) gauge theories, $F_{\mu\nu}$ is Lie algebra-valued:
    /// $F_{\mu\nu} = F_{\mu\nu}^a T^a$ where $T^a$ are generators.
    ///
    /// # Arguments
    ///
    /// * `site` - LatticeComplex site coordinates
    /// * `mu` - First Lorentz index (0 to D-1)
    /// * `nu` - Second Lorentz index (0 to D-1)
    ///
    /// # Returns
    ///
    /// The element of the Lie algebra of the gauge group approximating $ia^2 F_{\mu\nu}$: an
    /// anti-Hermitian matrix, traceless in every SU(n) factor.
    ///
    /// # Errors
    ///
    /// Returns error if plaquette computation fails, as it does for a gauge group that is not
    /// unitary.
    pub fn try_field_strength(
        &self,
        site: &[usize; D],
        mu: usize,
        nu: usize,
    ) -> Result<LinkVariable<G, M, R>, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        if mu == nu {
            // F_μμ = 0 by antisymmetry
            return LinkVariable::<G, M, R>::try_zero().map_err(TopologyError::from);
        }

        // Get plaquette U_μν
        let u_munu = self.try_plaquette(site, mu, nu)?;

        u_munu.lie_algebra_part().map_err(TopologyError::from)
    }

    /// Compute the topological charge density q(x).
    ///
    /// The topological charge density measures the local winding of the gauge field.
    ///
    /// # Mathematics
    ///
    /// In 4D, the topological charge density is:
    ///
    /// $$q(x) = \frac{1}{32\pi^2} \epsilon_{\mu\nu\rho\sigma}
    ///          \text{Tr}\left[F_{\mu\nu}(x) F_{\rho\sigma}(x)\right],
    ///   \qquad \epsilon_{0123} = +1$$
    ///
    /// with the Hermitian $F_{\mu\nu}$ of $U_{\mu\nu} = \exp(i a^2 F_{\mu\nu})$. The density is
    /// positive where the field is self-dual ($F_{01} = F_{23}$, $F_{02} = -F_{13}$,
    /// $F_{03} = F_{12}$), so an instanton has $Q = +1$: A. A. Belavin, A. M. Polyakov,
    /// A. S. Schwartz, Yu. S. Tyupkin, *Pseudoparticle solutions of the Yang-Mills equations*,
    /// Phys. Lett. B 59 (1975) 85. Exchanging two of the four directions reverses the sign.
    ///
    /// The total topological charge $Q = \sum_x q(x)$ is quantized to integers
    /// for smooth configurations.
    ///
    /// # Physics
    ///
    /// Topological charge is related to:
    /// - **Instanton number:** Q counts instantons - anti-instantons
    /// - **Chiral anomaly:** $\partial_\mu j_5^\mu = \frac{g^2}{16\pi^2} \text{Tr}(F \tilde F)$
    /// - **U(1) problem:** Explains η' mass via topological fluctuations
    ///
    /// # Note
    ///
    /// [`try_field_strength`](Self::try_field_strength) returns the anti-Hermitian matrix
    /// $i a^2 F_{\mu\nu}$. The trace of a product of two of them is
    /// $-a^4 \text{Tr}[F_{\mu\nu} F_{\rho\sigma}]$, which the density takes with the opposite sign.
    ///
    /// This implementation requires D ≥ 4 for the full definition.
    /// For D < 4, returns 0.
    ///
    /// # Arguments
    ///
    /// * `site` - LatticeComplex site coordinates
    ///
    /// # Returns
    ///
    /// The topological charge density q(x).
    ///
    /// # Errors
    ///
    /// Returns error if field strength computation fails.
    pub fn try_topological_charge_density(&self, site: &[usize; D]) -> Result<R, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        if D < 4 {
            // Topological charge requires 4 dimensions
            return Ok(R::zero());
        }

        // The epsilon contraction runs over all 24 permutations of four distinct indices. They
        // fall into three unordered pairings — {01|23}, {02|13}, {03|12} — of eight permutations
        // each: two orderings within the first pair, two within the second, and two for
        // exchanging the pairs. Every one of the eight contributes the same term, because
        // reversing a pair flips the sign of both epsilon and F and the two cancel.
        //
        // So  ε_{μνρσ} Tr[F_μν F_ρσ] = 8 (Tr[F01 F23] − Tr[F02 F13] + Tr[F03 F12]),
        //
        // the signs coming from ε_0123 = +1, ε_0213 = −1 and ε_0312 = +1. The three-term sum
        // below is therefore an eighth of the contraction the docstring states, and the constant
        // absorbs the eight: 8/(32π²) = 1/(4π²). Its minus sign is the i² of the two factors iF.
        let mut q = R::zero();
        let four = R::from_f64(4.0).ok_or_else(|| {
            TopologyError::LatticeGaugeError("Failed to convert normalization to T".to_string())
        })?;
        let normalization = -R::one() / (four * R::pi() * R::pi());

        // F_01 * F_23
        let f01 = self.try_field_strength(site, 0, 1)?;
        let f23 = self.try_field_strength(site, 2, 3)?;
        let prod1 = f01.mul(&f23);
        q += prod1.re_trace();

        // F_02 * F_31 (note: F_31 = -F_13)
        let f02 = self.try_field_strength(site, 0, 2)?;
        let f13 = self.try_field_strength(site, 1, 3)?;
        let prod2 = f02.mul(&f13);
        q -= prod2.re_trace(); // minus from epsilon

        // F_03 * F_12
        let f03 = self.try_field_strength(site, 0, 3)?;
        let f12 = self.try_field_strength(site, 1, 2)?;
        let prod3 = f03.mul(&f12);
        q += prod3.re_trace();

        Ok(normalization * q)
    }

    /// Compute the total topological charge Q.
    ///
    /// $$Q = \sum_x q(x)$$
    ///
    /// The sum runs over the sites where the density is defined: on a non-periodic axis the last
    /// site has no plaquette in that direction and is left out.
    ///
    /// For smooth gauge configurations, Q is close to an integer.
    ///
    /// # Returns
    ///
    /// The total topological charge Q.
    ///
    /// # Errors
    ///
    /// Returns error if computation fails.
    pub fn try_topological_charge(&self) -> Result<R, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        let mut total = R::zero();
        if D < 4 {
            return Ok(total);
        }

        for site_cell in self.lattice.cells(0) {
            let site = *site_cell.position();
            // The density needs a plaquette in every plane of the first four directions.
            if (0..4).any(|d| link_index(&self.lattice, &LatticeCell::edge(site, d)).is_none()) {
                continue;
            }
            let q = self.try_topological_charge_density(&site)?;
            total += q;
        }

        Ok(total)
    }
}
