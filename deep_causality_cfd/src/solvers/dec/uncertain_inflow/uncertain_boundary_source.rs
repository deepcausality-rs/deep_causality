/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The cross-domain uncertain boundary source: a sensor-fed, presence-gated, dropout-intervening
//! time-varying scalar value.

use alloc::format;

use deep_causality_algebra::RealField;
use deep_causality_core::EffectLog;
use deep_causality_haft::LogAddEntry;
use deep_causality_num::FromPrimitive;
use deep_causality_uncertain::{MaybeUncertain, UncertainError};

use super::dropout_verbosity::DropoutVerbosity;

/// Supplies the time-varying scalar value of a boundary (or, in principle, any parameter) from a
/// `MaybeUncertain<R>` stream — the cross-domain generalization of the Stage-4 uncertain-inflow
/// mechanism (CFD `add-boundary-zone-abstraction` D4).
///
/// Each step it presence-gates the sample (`lift_to_uncertain`) and, on success, collapses the
/// present `Uncertain<R>` to a scalar (`expected_value`), updating the caller's last-good value;
/// on a **dropout** (presence error, or a non-finite collapse) it returns the last-good value for
/// the caller to substitute (via `.intervene`) and records the dropout in the `EffectLog` at the
/// configured [`DropoutVerbosity`].
///
/// It depends only on `MaybeUncertain<R>` and the effect log — **not** on any fluid-dynamics type
/// — so the same source serves any sensor-fed time-varying parameter in any domain. Its bound is
/// the minimal `RealField + FromPrimitive`, not the solver's `DecNsScalar`.
#[derive(Debug, Clone, Copy)]
pub struct UncertainBoundarySource<R> {
    /// The SPRT presence gate's three probabilities, in the caller's scalar.
    threshold: R,
    confidence: R,
    epsilon: R,
    max_samples: usize,
    collapse_samples: usize,
    default_value: R,
    verbosity: DropoutVerbosity,
    /// Opt-in: collapse the present sample with the Quasi-Monte-Carlo estimator
    /// (`expected_value_qmc`) seeded from this base, instead of the default Monte-Carlo mean.
    /// `None` = Monte-Carlo (unchanged). See [`Self::with_qmc_collapse`].
    qmc_collapse_seed: Option<u64>,
    gate_seed: Option<u64>,
}

impl<R> UncertainBoundarySource<R>
where
    R: RealField + FromPrimitive + core::fmt::Debug,
{
    /// A source falling back to `default_value` until the sensor first reads present, with the
    /// default SPRT gate (`threshold 0.5`, `confidence 0.95`, `epsilon 0.05`, `max_samples 1000`),
    /// a `1000`-sample collapse, and [`DropoutVerbosity::EachDropout`].
    pub fn new(default_value: R) -> Self {
        Self {
            threshold: lift(0.5),
            confidence: lift(0.95),
            epsilon: lift(0.05),
            max_samples: 1000,
            collapse_samples: 1000,
            default_value,
            verbosity: DropoutVerbosity::EachDropout,
            qmc_collapse_seed: None,
            gate_seed: None,
        }
    }

    /// Sets the SPRT presence-gate parameters.
    pub fn with_presence_gate(
        mut self,
        threshold: R,
        confidence: R,
        epsilon: R,
        max_samples: usize,
    ) -> Self {
        self.threshold = threshold;
        self.confidence = confidence;
        self.epsilon = epsilon;
        self.max_samples = max_samples;
        self
    }

    /// Sets the sample count used to collapse a present `Uncertain<R>` to its mean.
    pub fn with_collapse_samples(mut self, collapse_samples: usize) -> Self {
        self.collapse_samples = collapse_samples;
        self
    }

    /// Makes the presence gate reproducible: at each step it draws from
    /// `base_seed.wrapping_add(step)`.
    ///
    /// The gate is a sequential probability ratio test, so it draws; without a seed the draws come
    /// from host entropy. The seed covers the gate only. The default Monte-Carlo collapse draws from
    /// entropy, so a run that must replay bit for bit also needs [`Self::with_qmc_collapse`].
    pub fn with_gate_seed(mut self, base_seed: u64) -> Self {
        self.gate_seed = Some(base_seed);
        self
    }

    /// Opt into a **Quasi-Monte-Carlo collapse**: a present sample's mean is estimated with
    /// `Uncertain::expected_value_qmc` (low-discrepancy Sobol + inverse-CDF) instead of the default
    /// Monte-Carlo mean, cutting the estimator variance at equal sample count. The Sobol shift of a
    /// step is `base_seed.wrapping_add(step)`, so every step is an independent, reproducible
    /// randomized-QMC realization. The presence gate is **unaffected**: it stays on the
    /// SPRT/Monte-Carlo path, because QMC is invalid for the sequential test.
    ///
    /// The sensor's value channel must be QMC-eligible (a statically-structured `Uncertain` of at
    /// most [`MAX_SOBOL_DIM`](deep_causality_uncertain) leaves); otherwise the collapse returns the
    /// `UncertainError` from `expected_value_qmc`.
    pub fn with_qmc_collapse(mut self, base_seed: u64) -> Self {
        self.qmc_collapse_seed = Some(base_seed);
        self
    }

    /// Sets the dropout-logging verbosity.
    pub fn with_verbosity(mut self, verbosity: DropoutVerbosity) -> Self {
        self.verbosity = verbosity;
        self
    }

    /// The fallback value (seeds the last-good).
    pub fn default_value(&self) -> R {
        self.default_value
    }

    /// The dropout-logging verbosity.
    pub fn verbosity(&self) -> DropoutVerbosity {
        self.verbosity
    }

    /// Resolves one sample against a mutable last-good value. On a present, finite collapse it
    /// updates `last_good` and returns `(value, false)`; on a dropout (presence error or a
    /// non-finite mean) it returns `(last_good, true)` without changing `last_good`.
    ///
    /// `step` is the index of this sample in the march. It selects the gate's draws and the QMC
    /// shift when the base seeds are set.
    ///
    /// # Errors
    /// `UncertainError` for a sampling/gate failure that is **not** a presence error (those are
    /// dropouts, not errors).
    pub fn resolve(
        &self,
        sample: &MaybeUncertain<R>,
        last_good: &mut R,
        step: u64,
    ) -> Result<(R, bool), UncertainError> {
        // One session per step. Seeded when the caller asked for reproducibility, from entropy
        // otherwise; either way the seed is this value's own rather than something ambient.
        let gate = match self.gate_seed {
            Some(base) => deep_causality_uncertain::SampleSession::seeded(base.wrapping_add(step)),
            None => deep_causality_uncertain::SampleSession::from_entropy(),
        };

        match sample.lift_to_uncertain(
            &gate,
            self.threshold,
            self.confidence,
            self.epsilon,
            self.max_samples,
        ) {
            Ok(present) => {
                // Opt-in QMC collapse uses a per-step reproducible Sobol shift, `base + step`
                // with wrapping addition (not an XOR digital shift), so each step is an
                // independent randomized-QMC realization; default is the MC mean.
                let collapsed = match self.qmc_collapse_seed {
                    Some(base) => {
                        present.expected_value_qmc(self.collapse_samples, base.wrapping_add(step))
                    }
                    None => present.expected_value_from_entropy(self.collapse_samples),
                };
                match collapsed {
                    Ok(mean) if mean.is_finite() => {
                        *last_good = mean;
                        Ok((mean, false))
                    }
                    // A present-but-degenerate (non-finite) mean is treated as a dropout.
                    Ok(_) => Ok((*last_good, true)),
                    Err(e) => Err(e),
                }
            }
            Err(UncertainError::PresenceError(_)) => Ok((*last_good, true)),
            Err(e) => Err(e),
        }
    }

    /// Records this step's dropout/recovery in `logs` per the verbosity. `in_dropout` is the
    /// previous step's dropout state; `value` is the resolved (fallback) value.
    pub fn record(
        &self,
        logs: &mut EffectLog,
        step: usize,
        dropout: bool,
        in_dropout: bool,
        value: R,
    ) {
        match self.verbosity {
            DropoutVerbosity::EachDropout => {
                if dropout {
                    logs.add_entry(&format!(
                        "uncertain boundary source: dropout at step {step} (fallback {value:?})"
                    ));
                }
            }
            DropoutVerbosity::Transitions => {
                if dropout && !in_dropout {
                    logs.add_entry(&format!(
                        "uncertain boundary source: dropout ONSET at step {step} (fallback {value:?})"
                    ));
                } else if !dropout && in_dropout {
                    logs.add_entry(&format!(
                        "uncertain boundary source: RECOVERY at step {step} (sensor present again)"
                    ));
                }
            }
        }
    }
}

/// One of the gate's default probabilities, at the caller's scalar.
///
/// The three defaults are small dyadic-ish constants every scalar in the workspace represents to
/// its own resolution, so the conversion cannot fail for a real scalar; `expect` records that
/// rather than hiding it behind a silent fallback that would make a wrong gate look like a
/// deliberate one.
fn lift<R: FromPrimitive>(value: f64) -> R {
    R::from_f64(value).expect("a probability between zero and one converts to every real scalar")
}
