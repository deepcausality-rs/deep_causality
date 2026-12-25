/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Monte Carlo primitives.
//!
//! Helper functions for Monte Carlo algorithms, including staple calculation
//! and local action changes.

use super::utils::{link_index, rectangle_fits};
use crate::types::gauge::link_variable::ops::require_unitary;
use crate::{GaugeGroup, LatticeCell, LatticeGaugeField, LinkVariable, TopologyError};
use deep_causality_algebra::{ComplexField, DivisionAlgebra, Field, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive};
use std::fmt::Debug;

// ============================================================================
// Monte Carlo Updates
// ============================================================================
impl<
    G: GaugeGroup,
    const D: usize,
    M: Field + Copy + Default + PartialOrd + Debug + ComplexField<R> + DivisionAlgebra<R>,
    R: RealField + FromPrimitive + ToPrimitive,
    S,
> LatticeGaugeField<G, D, M, R, S>
{
    /// Compute the staple sum for a given link.
    ///
    /// # Mathematics
    ///
    /// The staple $V_{\mu}(x)$ is the sum of products of links surrounding $U_{\mu}(x)$
    /// that form closed loops (plaquettes):
    ///
    /// $$V_{\mu}(x) = \sum_{\nu \neq \mu} \left[ U_{\nu}(x+\hat\mu) U_{\mu}^\dagger(x+\hat\nu) U_{\nu}^\dagger(x)
    ///              + U_{\nu}^\dagger(x+\hat\mu-\hat\nu) U_{\mu}^\dagger(x-\hat\nu) U_{\nu}(x-\hat\nu) \right]$$
    ///
    /// Staples that leave the lattice across a non-periodic boundary are not part of the sum.
    ///
    /// # Physics
    ///
    /// The staple represents the local molecular field acting on the link variable.
    /// The Wilson action can be written as $S \propto -\text{ReTr}(U_\mu V_\mu)$.
    ///
    /// # Arguments
    ///
    /// * `edge` - The link location (x, μ)
    ///
    /// # Returns
    ///
    /// The sum of staples (which is generally NOT in SU(N)).
    ///
    /// # Errors
    ///
    /// Returns error if `edge` is not an edge of the lattice or if the gauge group is not unitary.
    pub fn try_staple(&self, edge: &LatticeCell<D>) -> Result<LinkVariable<G, M, R>, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        require_unitary::<G>().map_err(TopologyError::from)?;
        if link_index(&self.lattice, edge).is_none() {
            return Err(TopologyError::LatticeGaugeError(format!(
                "{:?} is not an edge of the lattice",
                edge
            )));
        }

        let site = *edge.position();
        let mu = edge.orientation().trailing_zeros() as usize;
        let shape = self.lattice.shape();

        let mut staple_sum = LinkVariable::<G, M, R>::try_zero().map_err(TopologyError::from)?;

        for nu in 0..D {
            if nu == mu {
                continue;
            }

            let mut site_plus_mu = site;
            site_plus_mu[mu] = (site_plus_mu[mu] + 1) % shape[mu];

            // Forward staple: U_ν(n+μ̂) U_μ†(n+ν̂) U_ν†(n)
            if rectangle_fits(&self.lattice, &site, (mu, 1), (nu, 1)) {
                let mut site_plus_nu = site;
                site_plus_nu[nu] = (site_plus_nu[nu] + 1) % shape[nu];

                let u_nu_at_n_plus_mu =
                    self.get_link_or_identity(&LatticeCell::edge(site_plus_mu, nu));
                let u_mu_at_n_plus_nu =
                    self.get_link_or_identity(&LatticeCell::edge(site_plus_nu, mu));
                let u_nu_at_n = self.get_link_or_identity(&LatticeCell::edge(site, nu));

                let forward = u_nu_at_n_plus_mu
                    .mul(&u_mu_at_n_plus_nu.dagger())
                    .mul(&u_nu_at_n.dagger());
                staple_sum = staple_sum.add(&forward);
            }

            // Backward staple: U_ν†(n+μ̂-ν̂) U_μ†(n-ν̂) U_ν(n-ν̂)
            let mut site_minus_nu = site;
            site_minus_nu[nu] = (site_minus_nu[nu] + shape[nu] - 1) % shape[nu];

            if rectangle_fits(&self.lattice, &site_minus_nu, (mu, 1), (nu, 1)) {
                let mut site_plus_mu_minus_nu = site_plus_mu;
                site_plus_mu_minus_nu[nu] = (site_plus_mu_minus_nu[nu] + shape[nu] - 1) % shape[nu];

                let u_nu_at_n_plus_mu_minus_nu =
                    self.get_link_or_identity(&LatticeCell::edge(site_plus_mu_minus_nu, nu));
                let u_mu_at_n_minus_nu =
                    self.get_link_or_identity(&LatticeCell::edge(site_minus_nu, mu));
                let u_nu_at_n_minus_nu =
                    self.get_link_or_identity(&LatticeCell::edge(site_minus_nu, nu));

                let backward = u_nu_at_n_plus_mu_minus_nu
                    .dagger()
                    .mul(&u_mu_at_n_minus_nu.dagger())
                    .mul(&u_nu_at_n_minus_nu);
                staple_sum = staple_sum.add(&backward);
            }
        }

        Ok(staple_sum)
    }

    /// Calculate the change in action if a link is updated.
    ///
    /// # Mathematics
    ///
    /// $$\Delta S = S(U') - S(U) = -\frac{\beta}{N} \text{ReTr}((U' - U) V)$$
    ///
    /// # Physics
    ///
    /// Used in the Metropolis algorithm to decide whether to accept a proposed update.
    /// Only the local contribution (staples touching the link) needs to be computed.
    ///
    /// # Arguments
    ///
    /// * `edge` - The link being updated
    /// * `new_link` - The proposed new value $U'$
    ///
    /// # Returns
    ///
    /// The change in the total action $\Delta S$.
    ///
    /// # Errors
    ///
    /// Returns error if `edge` is not an edge of the lattice or if the gauge group is not unitary.
    pub fn try_local_action_change(
        &self,
        edge: &LatticeCell<D>,
        new_link: &LinkVariable<G, M, R>,
    ) -> Result<R, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        let old_link = self.get_link_or_identity(edge);
        let staple = self.try_staple(edge)?;

        let n = G::matrix_dim();
        let n_t = R::from_f64(n as f64).ok_or_else(|| {
            TopologyError::LatticeGaugeError("Failed to convert matrix dimension to T".to_string())
        })?;

        // ΔS = -β * (Re[Tr(U'·V)] - Re[Tr(U·V)]) / N
        // (This is the change in action, negative means lower action)

        let old_tr = old_link.mul(&staple).re_trace();
        let new_tr = new_link.mul(&staple).re_trace();
        let mut trace_change = new_tr - old_tr;

        // Around a periodic axis ν of length one the link bounds its plaquette on both sides,
        // Tr(U W U† V†) with W = U_ν(n+μ̂) and V = U_ν(n). The staple is the part linear in
        // δ = U' - U, and Re Tr(δ W δ† V†) is the rest.
        let shape = self.lattice.shape();
        let site = *edge.position();
        let mu = edge.orientation().trailing_zeros() as usize;
        let mut site_plus_mu = site;
        site_plus_mu[mu] = (site_plus_mu[mu] + 1) % shape[mu];
        for nu in (0..D).filter(|&nu| nu != mu && shape[nu] == 1 && self.lattice.periodic()[nu]) {
            let delta = new_link.add(&old_link.scale(&(M::zero() - M::one())));
            let w = self.get_link_or_identity(&LatticeCell::edge(site_plus_mu, nu));
            let v = self.get_link_or_identity(&LatticeCell::edge(site, nu));
            trace_change += delta
                .mul(&w)
                .mul(&delta.dagger())
                .mul(&v.dagger())
                .re_trace();
        }

        Ok(-self.beta * trace_change / n_t)
    }
}
