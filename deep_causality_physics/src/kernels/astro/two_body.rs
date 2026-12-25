/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Exact two-body (Kepler) propagation as a **constant-generator matrix exponential** — the reusable core
//! validated in the Gap-3 trajectory-axis feasibility study
//! (`openspec/notes/archive/cfd-plasma-blackout/gap-3/gap-three-resolution-3-trajectory-axis.md`, FS-1).
//!
//! The bound inverse-square orbit is *exactly linear* under the eccentric-anomaly reparametrisation: in
//! eccentric anomaly `s = E`, the recentred perifocal coordinate `Q = (a·cos E, b·sin E)` solves the
//! unit-frequency harmonic oscillator `Q'' = −Q`, so the phase state `ψ = (Q, Q')` advances by the
//! **constant** symplectic generator `Ω = [[0, I], [−I, 0]]` whose exponential is the cos/sin block
//! `e^{Ω·s}`. Physical time follows from Kepler's equation `M = E − e·sin E`, `t = M/n`. FS-1 measured this
//! reproducing a Kepler orbit to ~1e-15·a — i.e. the "exact conformal core" of the perturbed-conformal
//! trajectory split (Resolution 1, B1) is concrete and textbook; the heavier Bars `(4,2)` packaging is not
//! required.
//!
//! This type is the **planar** realisation (the orbital plane). The 3-D, singularity-free generalisation is
//! Kustaanheimo–Stiefel regularisation (the same constant-generator idea lifted to a 4-D oscillator); it is
//! the documented production extension.
//!
//! # References
//! * Stiefel, E. L. & Scheifele, G., *Linear and Regular Celestial Mechanics*, Springer (1971).
//! * Battin, R. H., *An Introduction to the Mathematics and Methods of Astrodynamics*, AIAA (1999).

use crate::PhysicsError;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// An exact planar two-body (Kepler) propagator built from a single physical state. Propagation is the
/// constant-generator matrix exponential in eccentric anomaly (see the module docs). There is no
/// step-size error; the phase error is the rounding of `n·dt`, which grows with the number of
/// revolutions in `dt`.
#[derive(Clone, Copy, Debug)]
pub struct TwoBodyPropagator<R> {
    gravitational_parameter: R,
    semi_major_axis: R,
    eccentricity: R,
    mean_motion: R,
    /// Semi-minor axis, signed by the sense of motion: positive counter-clockwise, negative
    /// clockwise.
    signed_semi_minor_axis: R,
    /// Argument of periapsis in the plane (rad).
    omega_peri: R,
    /// Eccentric anomaly at construction (the epoch state).
    ea0: R,
}

impl<R> TwoBodyPropagator<R>
where
    R: RealField + FromPrimitive,
{
    /// Build the propagator from a planar physical state `(position, velocity)` about a primary with
    /// gravitational parameter `gm = GM`. Both senses of motion are supported. On an exactly circular
    /// orbit, which has no periapsis, the epoch point takes its place; the propagated state does not
    /// depend on that choice.
    ///
    /// # Errors
    /// [`PhysicsError::NumericalInstability`] if an input is not finite or the orbital energy overflows
    /// the scalar type; [`PhysicsError::PhysicalInvariantBroken`] if `gm ≤ 0` or the state is not a
    /// bound ellipse (`energy ≥ 0`, or `e ≥ 1` as for a purely radial state);
    /// [`PhysicsError::Singularity`] on a non-positive radius.
    pub fn from_state(position: [R; 2], velocity: [R; 2], gm: R) -> Result<Self, PhysicsError> {
        if !(gm.is_finite() && position.iter().chain(&velocity).all(|x| x.is_finite())) {
            return Err(PhysicsError::NumericalInstability(
                "Position, velocity and GM must be finite".into(),
            ));
        }
        if gm <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Gravitational parameter GM must be positive".into(),
            ));
        }
        let two = Self::lit(2.0)?;
        let one = R::one();

        let r = (position[0] * position[0] + position[1] * position[1]).sqrt();
        if r <= R::zero() {
            return Err(PhysicsError::Singularity("Radius must be positive".into()));
        }
        let v2 = velocity[0] * velocity[0] + velocity[1] * velocity[1];
        let energy = v2 / two - gm / r;
        if !energy.is_finite() {
            return Err(PhysicsError::NumericalInstability(
                "Orbital energy is not finite in the working scalar type".into(),
            ));
        }
        if energy >= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "State is not a bound orbit (energy >= 0); only ellipses are supported".into(),
            ));
        }
        let semi_major_axis = -gm / (two * energy);
        let rv = position[0] * velocity[0] + position[1] * velocity[1];
        // Specific angular momentum, positive for counter-clockwise motion.
        let h = position[0] * velocity[1] - position[1] * velocity[0];
        // r = a(1 − e·cos E) and r·v = √(μa)·e·sin E give both parts of the epoch anomaly.
        let e_cos = one - r / semi_major_axis;
        // The roots are taken one by one, because μa and a/μ can leave the range of the scalar type.
        let (sqrt_gm, sqrt_a) = (gm.sqrt(), semi_major_axis.sqrt());
        let e_sin = rv / sqrt_gm / sqrt_a;
        let eccentricity = (e_cos * e_cos + e_sin * e_sin).sqrt();
        if eccentricity >= one || h == R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Non-elliptic orbit (e >= 1) is out of scope".into(),
            ));
        }
        // √(μ/a³) without forming a³, which overflows `f32` from a ≈ 7e12 m.
        let mean_motion = (gm / semi_major_axis).sqrt() / semi_major_axis;
        // h² = μ·a·(1 − e²), so b = a·√(1 − e²) = h·√(a/μ) without forming 1 − e².
        let signed_semi_minor_axis = h / sqrt_gm * sqrt_a;
        let ea0 = e_sin.atan2(e_cos);
        // The periapsis direction is the epoch direction turned back by the epoch true anomaly.
        let nu0 = (signed_semi_minor_axis * ea0.sin())
            .atan2(semi_major_axis * (ea0.cos() - eccentricity));
        let omega_peri = position[1].atan2(position[0]) - nu0;

        Ok(Self {
            gravitational_parameter: gm,
            semi_major_axis,
            eccentricity,
            mean_motion,
            signed_semi_minor_axis,
            omega_peri,
            ea0,
        })
    }

    /// The state `(position, velocity)` at time `dt` after the epoch; negative `dt` steps back.
    ///
    /// # Errors
    /// [`PhysicsError::NotConverged`] if Kepler's equation is not solved, as for a non-finite `dt`.
    pub fn propagate(&self, dt: R) -> Result<([R; 2], [R; 2]), PhysicsError> {
        let two = Self::lit(2.0)?;
        let one = R::one();
        let e = self.eccentricity;
        let a = self.semi_major_axis;
        let b = self.signed_semi_minor_axis;
        let m0 = self.ea0 - e * self.ea0.sin();
        let ea = Self::solve_kepler(m0 + self.mean_motion * dt, e, two)?;
        // Perifocal position and velocity (the eccentric-anomaly / matrix-exponential advance).
        let x_pf = a * (ea.cos() - e);
        let y_pf = b * ea.sin();
        let edot = self.mean_motion / (one - e * ea.cos());
        let xdot_pf = -a * ea.sin() * edot;
        let ydot_pf = b * ea.cos() * edot;
        // Rotate the perifocal frame into the plane by the argument of periapsis.
        let (c, s) = (self.omega_peri.cos(), self.omega_peri.sin());
        let position = [c * x_pf - s * y_pf, s * x_pf + c * y_pf];
        let velocity = [c * xdot_pf - s * ydot_pf, s * xdot_pf + c * ydot_pf];
        Ok((position, velocity))
    }

    /// Semi-major axis `a` (m).
    pub fn semi_major_axis(&self) -> R {
        self.semi_major_axis
    }
    /// Eccentricity `e` (0 ≤ e < 1).
    pub fn eccentricity(&self) -> R {
        self.eccentricity
    }
    /// Mean motion `n = √(GM/a³)` (rad/s).
    pub fn mean_motion(&self) -> R {
        self.mean_motion
    }
    /// Gravitational parameter `GM` (m³/s²).
    pub fn gravitational_parameter(&self) -> R {
        self.gravitational_parameter
    }
    /// Orbital period `T = 2π/n` (s).
    ///
    /// # Errors
    /// Numeric-conversion failures.
    pub fn period(&self) -> Result<R, PhysicsError> {
        let two = Self::lit(2.0)?;
        Ok(two * R::pi() / self.mean_motion)
    }

    // ── helpers ─────────────────────────────────────────────────────────────────────────────────────

    fn lit(x: f64) -> Result<R, PhysicsError> {
        R::from_f64(x)
            .ok_or_else(|| PhysicsError::NumericalInstability("R::from_f64 failed".into()))
    }
    /// Solves Kepler's equation `M = E − e·sin E` for the eccentric anomaly `E` by Newton steps kept
    /// inside a bracket. `E − e·sin E` is monotone and the root lies in `[M − e, M + e]`; a step that
    /// leaves the bracket is replaced by its midpoint, because at high eccentricity free Newton steps
    /// can wander without converging.
    fn solve_kepler(m: R, e: R, two: R) -> Result<R, PhysicsError> {
        let two_pi = two * R::pi();
        // Wrap M into [0, 2π) via floor (no rem_euclid on the generic field).
        let m = m - two_pi * (m / two_pi).floor();
        // The stopping test is set in units of the working scalar's own resolution, not as an
        // absolute constant. `E` and `M` are both `O(1)` radians after the wrap above, so the
        // floor the residual can reach is a small multiple of `ε`: about `6e-8` at `f32` against
        // `2e-16` at `f64`. A fixed `1e-15` therefore sits below anything `f32` arithmetic can
        // produce, and an iterate that solves the equation to the last bit the type has would
        // still be refused — measured at `a = 2, e = 0.9, M = 0.25`, where `f64` converges and
        // `f32` does not. Eight ulp is `1.8e-15` at `f64`.
        let tol = Self::lit(8.0)? * R::epsilon();
        let mut ea = m;
        let (mut lower, mut upper) = (m - e, m + e);
        for _ in 0..100 {
            let residual = ea - e * ea.sin() - m;
            if residual > R::zero() {
                upper = ea;
            } else {
                lower = ea;
            }
            let newton = ea - residual / (R::one() - e * ea.cos());
            let next = if newton < lower || newton > upper {
                lower + (upper - lower) / two
            } else {
                newton
            };
            let step = (next - ea).abs();
            ea = next;
            if step < tol {
                return Ok(ea);
            }
        }
        // The step test ran out. That is not the same as a wrong answer: at high eccentricity the
        // iterates can alternate between neighbouring values with the root already in hand, as at
        // `e = 0.98, M = 5.9816` in `f64`, where the residual is `8.9e-16`. `1 − e·cos E` is small
        // there and the correction is dominated by rounding.
        //
        // So the acceptance is on the residual, which is what the caller actually asked for, and
        // the refusal is reserved for an iterate that solves neither test.
        let residual = ea - e * ea.sin() - m;
        if residual.abs() < tol {
            return Ok(ea);
        }
        Err(PhysicsError::NotConverged(
            "Kepler's equation did not converge in 100 iterations: neither the step test nor the \
             residual test was met"
                .into(),
        ))
    }
}
