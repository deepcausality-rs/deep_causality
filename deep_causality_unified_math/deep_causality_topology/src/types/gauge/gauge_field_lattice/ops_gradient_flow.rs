/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Gradient flow evolution.
//!
//! Implements the Wilson flow equation to continuously smooth gauge fields
//! towards the stationary points of the action. Used for scale setting and renormalization.

use super::utils::{alloc_slots, link_index};
use crate::{GaugeGroup, LatticeGaugeField, TopologyError};
use deep_causality_algebra::{ComplexField, DivisionAlgebra, Field, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive, lift};
use std::fmt::Debug;
// ============================================================================
// Gradient Flow (Section 13)
// ============================================================================

/// Integration method for gradient flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowMethod {
    /// Simple Euler integration.
    Euler,
    /// 3rd order Runge-Kutta (recommended).
    RungeKutta3,
}

/// Gradient flow parameters.
#[derive(Debug, Clone)]
pub struct FlowParams<R> {
    /// Flow time step ε.
    pub epsilon: R,
    /// Maximum flow time.
    pub t_max: R,
    /// Integration method.
    pub method: FlowMethod,
}

impl<R: RealField + FromPrimitive> FlowParams<R> {
    /// Default flow parameters.
    pub fn default_params() -> Self {
        Self {
            epsilon: lift(0.01),
            t_max: lift(1.0),
            method: FlowMethod::RungeKutta3,
        }
    }

    /// Checks that `epsilon > 0`, `t_max >= 0`, both are finite, and a step of `epsilon` still
    /// advances a flow time as large as `t_max`. NaN fails the first two.
    fn validate(&self) -> Result<(), TopologyError> {
        let reject = |message: &str| Err(TopologyError::LatticeGaugeError(message.to_string()));

        if self.epsilon.is_nan() || self.epsilon <= R::zero() {
            return reject("Flow epsilon must be > 0");
        }
        if self.t_max.is_nan() || self.t_max < R::zero() {
            return reject("Flow t_max must be >= 0");
        }
        if !self.epsilon.is_finite() || !self.t_max.is_finite() {
            return reject("Flow epsilon and t_max must be finite");
        }
        // Rounding is coarsest at the largest flow time, so this covers every earlier step.
        if self.t_max + self.epsilon <= self.t_max {
            return reject("Flow epsilon is below the rounding of t_max");
        }
        Ok(())
    }

    /// The step to take from flow time `t`: `epsilon`, or what is left to `t_max` if that is
    /// less. `None` once `t_max` is reached.
    fn next_step(&self, t: R) -> Option<R> {
        let left = self.t_max - t;
        if left <= R::zero() {
            None
        } else if left < self.epsilon {
            Some(left)
        } else {
            Some(self.epsilon)
        }
    }
}

impl<
    G: GaugeGroup,
    const D: usize,
    M: Field + Copy + Default + PartialOrd + Debug + ComplexField<R> + DivisionAlgebra<R>,
    R: RealField + FromPrimitive + ToPrimitive,
    S: Clone,
> LatticeGaugeField<G, D, M, R, S>
{
    /// Perform gradient flow integration.
    ///
    /// # Mathematics
    ///
    /// Integrates the Wilson flow equation (M. Lüscher, *Properties and uses of the Wilson flow in
    /// lattice QCD*, JHEP 08 (2010) 071, arXiv:1006.4518, eq. 1.4):
    ///
    /// $$\dot V_\mu(x,t) = -g_0^2 \left( \partial_{x,\mu} S_W(V_t) \right) V_\mu(x,t)$$
    ///
    /// The factor $g_0^2$ cancels the coupling in $S_W$, so the flow does not depend on $\beta$.
    /// With $\Omega = V_\mu(x) \cdot$ [`try_staple`](Self::try_staple) it reads
    ///
    /// $$\dot V_\mu = -P(\Omega) V_\mu, \qquad
    ///   P(\Omega) = \tfrac{1}{2}(\Omega - \Omega^\dagger)
    ///             - \tfrac{1}{2N} \text{Tr}(\Omega - \Omega^\dagger)$$
    ///
    /// In a product gauge group the trace is subtracted in every SU(n) factor on its own. A U(1)
    /// factor keeps it: the Lie algebra of U(1) is the imaginary line.
    ///
    /// The integration takes steps of size $\epsilon$ and shortens the last one to end at
    /// $t_{max}$.
    ///
    /// # Physics
    ///
    /// Gradient flow introduces a flow time scale $t$ (dimension $[L^2]$).
    /// Fields at flow time $t$ are effectively smeared over a radius $\sqrt{8t}$.
    /// This defines a renormalization scheme where composite operators are finite.
    ///
    /// # Arguments
    ///
    /// * `params` - Integration parameters (step size $\epsilon$, algorithm, max time)
    ///
    /// # Returns
    ///
    /// The flowed gauge field at $t = t_{max}$.
    ///
    /// # Errors
    ///
    /// Returns error if `epsilon` is not positive, `t_max` is negative, either is not finite, or
    /// `epsilon` is too small to advance a flow time of `t_max` at the precision of `R`. Returns
    /// error if flow computation fails, as it does for a gauge group that is not unitary.
    pub fn try_flow(&self, params: &FlowParams<R>) -> Result<Self, TopologyError>
    where
        M: Field + DivisionAlgebra<R> + ComplexField<R>,
        R: RealField,
    {
        params.validate()?;

        let mut current = self.clone();
        let mut t = R::zero();
        while let Some(step) = params.next_step(t) {
            current = current.try_flow_step(params.method, step)?;
            t += step;
        }

        Ok(current)
    }

    /// One step of gradient flow with the given method.
    fn try_flow_step(&self, method: FlowMethod, epsilon: R) -> Result<Self, TopologyError> {
        match method {
            FlowMethod::Euler => self.try_euler_update(epsilon)?.project_to_group(),
            FlowMethod::RungeKutta3 => self.try_rk3_step(epsilon),
        }
    }

    /// The Euler update $U - \epsilon P(U V) U$ of every link, with $V$ the staple sum.
    ///
    /// The result is not projected: it leaves the group at order $\epsilon^2$.
    fn try_euler_update(&self, epsilon: R) -> Result<Self, TopologyError> {
        let shape = *self.lattice.shape();
        let mut new_links = alloc_slots(&shape);
        let step = M::from_re_im(-epsilon, R::zero());

        for (edge, u) in self.iter_links() {
            // Ω closes the plaquettes through U at the base site, so P(Ω) is in the Lie algebra
            // there and transforms like the link's left end.
            let omega = u.mul(&self.try_staple(&edge)?);
            let force = omega.lie_algebra_part().map_err(TopologyError::from)?;

            if let Some(i) = link_index(&self.lattice, &edge) {
                new_links[i] = Some(u.add(&force.scale(&step).mul(u)));
            }
        }

        Ok(Self {
            lattice: self.lattice.clone(),
            links: new_links,
            beta: self.beta,
            source: self.source.clone(),
        })
    }

    /// Scales the gauge field by a scalar factor.
    ///
    /// # Mathematics
    ///
    /// $$U_\mu(x) \to \alpha U_\mu(x)$$
    ///
    /// Note: This generally breaks unitarity (U † U = I), so the result
    /// is no longer in SU(N). This is an intermediate operation for RK3.
    fn scale(&self, factor: &M) -> Self {
        let shape = *self.lattice.shape();
        let mut new_links = alloc_slots(&shape);
        for (cell, link) in self.iter_links() {
            let new_link = link.scale(factor);
            if let Some(i) = link_index(&self.lattice, &cell) {
                new_links[i] = Some(new_link);
            }
        }
        Self {
            lattice: self.lattice.clone(),
            links: new_links,
            beta: self.beta, // beta doesn't really scale in this context
            source: self.source.clone(),
        }
    }

    /// Adds two gauge fields link by link.
    ///
    /// # Mathematics
    ///
    /// $$U_\mu(x) \to U_\mu^{(1)}(x) + U_\mu^{(2)}(x)$$
    ///
    /// The sum of two group elements is generally not in the group; the RK3 flow step projects
    /// the result back. The result carries `self`'s lattice, coupling and source, and a link on
    /// every edge where `self` has one.
    ///
    /// # Errors
    ///
    /// Returns `TopologyError::LatticeGaugeError` if `other` has no link on an edge where `self`
    /// has one.
    pub fn try_add(&self, other: &Self) -> Result<Self, TopologyError> {
        let shape = *self.lattice.shape();
        let mut new_links = alloc_slots(&shape);
        for (cell, link) in self.iter_links() {
            if let Some(other_link) = other.link(&cell) {
                let new_link = link.add(other_link);
                if let Some(i) = link_index(&self.lattice, &cell) {
                    new_links[i] = Some(new_link);
                }
            } else {
                return Err(TopologyError::LatticeGaugeError(format!(
                    "Missing link at {:?} during add",
                    cell
                )));
            }
        }
        Ok(Self {
            lattice: self.lattice.clone(),
            links: new_links,
            beta: self.beta,
            source: self.source.clone(),
        })
    }

    /// Single 3rd-order Strong Stability Preserving Runge-Kutta (SSP-RK3) step.
    ///
    /// # Mathematics
    ///
    /// Uses the optimal SSP-RK3 scheme:
    /// 1. $U^{(1)} = U^{(n)} + \epsilon F(U^{(n)})$
    /// 2. $U^{(2)} = \frac{3}{4} U^{(n)} + \frac{1}{4} (U^{(1)} + \epsilon F(U^{(1)}))$
    /// 3. $U^{(n+1)} = \frac{1}{3} U^{(n)} + \frac{2}{3} (U^{(2)} + \epsilon F(U^{(2)}))$
    ///
    /// The stages combine linearly in the space of matrices, where the scheme has order three, and
    /// only the result is projected to the group. The unprojected result is within
    /// $O(\epsilon^4)$ of the group, so the projection keeps the order.
    fn try_rk3_step(&self, epsilon: R) -> Result<Self, TopologyError> {
        let one = R::one();
        let two = one + one;
        let three = two + one;
        let four = two + two;
        let weight = |w: R| M::from_re_im(w, R::zero());

        let u1 = self.try_euler_update(epsilon)?;
        let u2 = self
            .scale(&weight(three / four))
            .try_add(&u1.try_euler_update(epsilon)?.scale(&weight(one / four)))?;
        self.scale(&weight(one / three))
            .try_add(&u2.try_euler_update(epsilon)?.scale(&weight(two / three)))?
            .project_to_group()
    }

    /// Project whole field to the gauge group.
    fn project_to_group(&self) -> Result<Self, TopologyError>
    where
        M: Field + DivisionAlgebra<R> + ComplexField<R>,
        R: RealField,
    {
        let shape = *self.lattice.shape();
        let mut new_links = alloc_slots(&shape);
        for (cell, link) in self.iter_links() {
            let projected = link.project_sun().map_err(TopologyError::from)?;
            if let Some(i) = link_index(&self.lattice, &cell) {
                new_links[i] = Some(projected);
            }
        }
        Ok(Self {
            lattice: self.lattice.clone(),
            links: new_links,
            beta: self.beta,
            source: self.source.clone(),
        })
    }

    /// Compute the flow energy density E(t).
    ///
    /// # Mathematics
    ///
    /// $$E = 2 \sum_{\mu < \nu} \langle \text{Re Tr} (1 - U_{\mu\nu}(x)) \rangle_x$$
    ///
    /// M. Lüscher, JHEP 08 (2010) 071, arXiv:1006.4518, eq. 3.1, averaged over the sites. In the
    /// classical continuum limit it is $E = \frac{1}{4} F^a_{\mu\nu} F^a_{\mu\nu} = \frac{1}{2}
    /// \text{Tr}(F_{\mu\nu} F_{\mu\nu})$ summed over all $\mu, \nu$, for the Hermitian
    /// $F_{\mu\nu} = F^a_{\mu\nu} T^a$ with $\text{Tr}(T^a T^b) = \frac{1}{2} \delta^{ab}$, in units
    /// of $a^{-4}$. The trace is not divided by $N$.
    ///
    /// The average in a plane runs over the sites whose plaquette lies on the lattice, all of them
    /// on a periodic lattice. A plane without any plaquette contributes zero.
    ///
    /// # Physics
    ///
    /// The energy density is a gauge invariant observable of dimension 4.
    /// Under gradient flow, $\langle E(t) \rangle$ is a renormalized quantity.
    ///
    /// # Returns
    ///
    /// The energy density per site.
    ///
    /// # Errors
    ///
    /// Returns error if computation fails.
    pub fn try_energy_density(&self) -> Result<R, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        let n = G::matrix_dim();
        let n_t = R::from_f64(n as f64).ok_or_else(|| {
            TopologyError::LatticeGaugeError("Failed to convert matrix dimension to T".to_string())
        })?;

        // The sum of Re Tr(1 - U) and the number of plaquettes, per plane.
        let mut planes = vec![(R::zero(), 0usize); D * D];
        for (site, mu, nu) in self.plaquettes() {
            let (sum, count) = &mut planes[mu * D + nu];
            *sum += n_t - self.try_plaquette(&site, mu, nu)?.re_trace();
            *count += 1;
        }

        let mut density = R::zero();
        for (sum, count) in planes.into_iter().filter(|(_, count)| *count > 0) {
            let count_t = R::from_f64(count as f64).ok_or_else(|| {
                TopologyError::LatticeGaugeError("Failed to convert count to T".to_string())
            })?;
            density += sum / count_t;
        }
        Ok((R::one() + R::one()) * density)
    }

    /// Compute t² E(t) for scale setting.
    ///
    /// At flow time t, this quantity is used to define reference scales t₀ and w₀.
    ///
    /// # Errors
    ///
    /// Returns error if computation fails.
    pub fn try_t2_energy(&self, t: R) -> Result<R, TopologyError>
    where
        M: Field + DivisionAlgebra<R>,
        R: RealField,
    {
        let e = self.try_energy_density()?;
        Ok(t * t * e)
    }

    /// Find t₀ scale where t² E(t) = 0.3.
    ///
    /// The scale t₀ provides a non-perturbative reference scale for lattice QCD,
    /// defined by the condition $t^2 \langle E(t) \rangle |_{t=t_0} = 0.3$ (M. Lüscher, JHEP 08
    /// (2010) 071, arXiv:1006.4518, eq. 3.3), with the density of
    /// [`try_energy_density`](Self::try_energy_density). The flow time is in units of $a^2$.
    ///
    /// # Physics
    ///
    /// The Wilson flow smooths gauge configurations, and the energy density
    /// at flow time t is automatically renormalized at scale $\mu \sim 1/\sqrt{8t}$.
    ///
    /// The scale t₀ is widely used in lattice QCD for:
    /// - Setting the lattice spacing in physical units
    /// - Continuum extrapolations
    /// - Comparing results between different collaborations
    ///
    /// Typical values: $\sqrt{8t_0} \approx 0.4$ fm in QCD.
    ///
    /// # Algorithm
    ///
    /// 1. Flow configuration forward in time
    /// 2. Monitor t² E(t) at each step
    /// 3. Interpolate to find t where t² E(t) = 0.3
    ///
    /// # Arguments
    ///
    /// * `params` - Flow parameters (step size, method)
    ///
    /// # Returns
    ///
    /// The flow time t₀ where t² E(t) = 0.3, or an error if the condition
    /// is not reached within t_max.
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - [`try_flow`](Self::try_flow) rejects the parameters
    /// - Flow computation fails
    /// - t² E(t) never reaches 0.3 within t_max
    pub fn try_find_t0(&self, params: &FlowParams<R>) -> Result<R, TopologyError>
    where
        M: Field + DivisionAlgebra<R> + ComplexField<R>,
        R: RealField,
    {
        params.validate()?;

        let target = R::from_f64(0.3).ok_or_else(|| {
            TopologyError::LatticeGaugeError("Failed to convert 0.3 to T".to_string())
        })?;
        let mut current = self.clone();
        let mut t = R::zero();

        let mut prev_t = t;
        let mut prev_t2e = current.try_t2_energy(t)?;

        // Flow until t² E(t) crosses 0.3
        while let Some(step) = params.next_step(t) {
            current = current.try_flow_step(params.method, step)?;
            t += step;

            let t2e = current.try_t2_energy(t)?;

            // Check if we crossed the target
            if t2e >= target && prev_t2e < target {
                // Linear interpolation to find t₀
                // t₀ ≈ prev_t + (target - prev_t2e) * ε / (t2e - prev_t2e)
                let dt = t - prev_t;
                let d_t2e = t2e - prev_t2e;

                if d_t2e == R::zero() {
                    return Ok(prev_t);
                }

                let ratio = (target - prev_t2e) / d_t2e;
                return Ok(prev_t + ratio * dt);
            }

            prev_t = t;
            prev_t2e = t2e;
        }

        Err(TopologyError::LatticeGaugeError(
            "t² E(t) did not reach 0.3 within t_max".to_string(),
        ))
    }
}
