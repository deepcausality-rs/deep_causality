/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The **flight-sensor producers** for the powered-descent envelope (change
//! `add-retropropulsion-terminal-descent`, capability `flight-sensor-scalars`).
//!
//! [`CyberneticCorrect`](super::CyberneticCorrect) senses five scalars. Three of them
//! (`"heat_flux"`, `"g_load"`, `"propellant"`) come from a world's own stages. The remaining two —
//! `"q_inf"` and `"descent_rate"` — had **no producer anywhere outside the gate's own unit tests**,
//! which is why the descent-rate bound and the dynamic thrust-coefficient cap demonstrably work
//! under test while having no path to work in flight.
//!
//! The failure mode that motivates this stage is **fail-open**: the gate reads each sensed scalar
//! through a peak reduction folded from zero, so an absent producer reads as `0` — inside the
//! envelope for the descent-rate bound (it can never fire) and collapsing the dynamic ceiling to the
//! static one. Two safety axes report as enforcing while being unable to fire, and nothing in the
//! run says so.
//!
//! Both quantities are derived from what the compressible carrier already publishes:
//! - `q∞ = ½·ρ∞·V²` with `ρ∞ = n∞·m̄` from `"freestream_n"` (m⁻³) and `"flight_speed"` (m/s). The
//!   carrier holds the number density but carries **no** mean molecular mass, and the physics crate
//!   carries no air `m̄` either, so `m̄` is a **constructor parameter** rather than a smuggled
//!   species constant — the `FreestreamFeeds` example stage already performs the same `n·m̄`
//!   conversion.
//! - `ḣ = −(r·v)/|r|` from the stage-written `"truth_state"` (6 cells: position, then velocity).
//!   **Positive downward**, because the gate tests `descent_rate > max_descent_rate` after a maximum
//!   reduction — an ascent-positive convention would make the bound unreachable in exactly the
//!   regime it exists to protect.
//!
//! Both output field names are configurable, matching the gate's own `with_burn_sensing` sensing
//! configuration, so a world that renames one renames it on both sides.

use super::coupling::{CoupledField, PhysicsStage, StepContext};
use crate::CfdScalar;
use alloc::vec::Vec;
use deep_causality_physics::{BOLTZMANN_CONSTANT, PhysicsError};

/// Publishes the two powered-descent sensor scalars the safety envelope reads but nothing else
/// produces: freestream dynamic pressure and descent rate.
///
/// Construct with [`new`](Self::new), supplying the mean molecular mass of the freestream gas
/// (kg per particle). Rename either output with [`with_field_names`](Self::with_field_names).
///
/// # Errors
/// [`PhysicsError`] when the mean molecular mass is not finite and positive, or when a reading is not
/// finite. No reading is published in that case.
#[derive(Debug, Clone, Copy)]
pub struct FlightSensors<R: CfdScalar> {
    mean_molecular_mass: R,
    density_field: &'static str,
    speed_field: &'static str,
    truth_field: &'static str,
    temperature_field: &'static str,
    q_field: &'static str,
    descent_rate_field: &'static str,
    pressure_field: &'static str,
}

impl<R: CfdScalar> FlightSensors<R> {
    /// A sensor stage over the carrier's published freestream, with `mean_molecular_mass` the mass
    /// per freestream particle (kg) used to form `ρ∞ = n∞·m̄`.
    ///
    /// Defaults read `"freestream_n"`, `"flight_speed"` and `"truth_state"`, and publish `"q_inf"`
    /// and `"descent_rate"` — the names [`CyberneticCorrect`](super::CyberneticCorrect) senses by
    /// default.
    pub fn new(mean_molecular_mass: R) -> Self {
        Self {
            mean_molecular_mass,
            density_field: "freestream_n",
            speed_field: "flight_speed",
            truth_field: "truth_state",
            temperature_field: "freestream_temperature",
            q_field: "q_inf",
            descent_rate_field: "descent_rate",
            pressure_field: "p_inf",
        }
    }

    /// Rename the two published outputs. Use when a world configures the gate's sensing away from
    /// the defaults, so producer and consumer stay in step.
    pub fn with_field_names(
        mut self,
        q_field: &'static str,
        descent_rate_field: &'static str,
    ) -> Self {
        self.q_field = q_field;
        self.descent_rate_field = descent_rate_field;
        self
    }

    /// Rename the published ambient static pressure.
    pub fn with_pressure_field(mut self, pressure_field: &'static str) -> Self {
        self.pressure_field = pressure_field;
        self
    }

    /// Rename the three inputs read from the carrier and the truth propagator.
    pub fn with_input_names(
        mut self,
        density_field: &'static str,
        speed_field: &'static str,
        truth_field: &'static str,
    ) -> Self {
        self.density_field = density_field;
        self.speed_field = speed_field;
        self.truth_field = truth_field;
        self
    }

    /// Rename the freestream static temperature this stage reads to form `p∞`.
    pub fn with_temperature_field(mut self, temperature_field: &'static str) -> Self {
        self.temperature_field = temperature_field;
        self
    }
}

impl<const D: usize, R: CfdScalar> PhysicsStage<D, R> for FlightSensors<R> {
    fn apply(
        &self,
        _ctx: &StepContext<'_, D, R>,
        field: &mut CoupledField<R>,
    ) -> Result<(), PhysicsError> {
        if !self.mean_molecular_mass.is_finite() || self.mean_molecular_mass <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "FlightSensors: the mean molecular mass must be finite and positive".into(),
            ));
        }

        // ── q∞ = ½·(n∞·m̄)·V², from the carrier's published freestream. ──
        let n_inf = field
            .scalar(self.density_field)
            .and_then(|s| s.first().copied());
        let speed = field
            .scalar(self.speed_field)
            .and_then(|s| s.first().copied());
        let q_inf = n_inf.zip(speed).map(|(n_inf, speed)| {
            let two = R::one() + R::one();
            (n_inf * self.mean_molecular_mass * speed * speed) / two
        });

        // ── p∞ = n∞·k_B·T∞, the ambient static pressure. ──
        //
        // A plume model expands its jet against this. Handed a constant instead, the model is right
        // at one altitude of the descent and wrong everywhere else — and its own validity check then
        // tests the constant rather than the flight.
        let k_b = R::from_f64(BOLTZMANN_CONSTANT).ok_or_else(|| {
            PhysicsError::NumericalInstability(
                "FlightSensors: R::from_f64(BOLTZMANN_CONSTANT) failed".into(),
            )
        })?;
        let t_inf = field
            .scalar(self.temperature_field)
            .and_then(|s| s.first().copied());
        let p_inf = n_inf.zip(t_inf).map(|(n_inf, t_inf)| n_inf * k_b * t_inf);

        // ── ḣ = −(r·v)/|r|, positive downward. ──
        // A partial truth state publishes nothing rather than a rate derived from half a vector.
        // A position without a radial direction publishes none either.
        let descent_rate = field
            .scalar(self.truth_field)
            .filter(|t| t.len() >= 6)
            .and_then(|t| {
                let r_mag = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
                let r_dot_v = t[0] * t[3] + t[1] * t[4] + t[2] * t[5];
                if !r_mag.is_finite() {
                    return Some(R::nan());
                }
                (r_mag > R::zero()).then(|| R::zero() - (r_dot_v / r_mag))
            });

        // Every reading is formed and checked before the first is published.
        let readings = [
            (self.q_field, q_inf),
            (self.pressure_field, p_inf),
            (self.descent_rate_field, descent_rate),
        ];
        for (name, value) in readings {
            if value.is_some_and(|x| !x.is_finite()) {
                return Err(PhysicsError::NumericalInstability(alloc::format!(
                    "FlightSensors: the reading \"{name}\" is not finite"
                )));
            }
        }
        for (name, value) in readings {
            if let Some(x) = value {
                field.set_scalar(name, Vec::from([x]));
            }
        }
        Ok(())
    }
}
