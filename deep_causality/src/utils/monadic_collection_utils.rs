/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::{AggregateLogic, CausalityError};
use crate::{UncertainBool, UncertainF64};
use deep_causality_algebra::Verdict;
use deep_causality_core::CausalEffect;

/// Defines how to aggregate a collection of effects of type T.
///
/// **Carrier bound (`Verdict`).** Aggregation is only defined over a lawful verdict algebra — a
/// bounded lattice with complement — so `Verdict` is a supertrait: `All`/`Any`/`None`/`Some(k)`
/// are closed operations in that algebra, which is what makes a collection of causaloids again a
/// causaloid (`core.verdict.closure`, `lean/DeepCausalityFormal/Core/VerdictClosure.lean`;
/// assumption #5). Implementing `Aggregatable` for a carrier with no `Verdict` instance is a
/// compile error:
///
/// ```compile_fail
/// use deep_causality::{Aggregatable, AggregateLogic, CausalityError};
/// use deep_causality_core::CausalEffect;
///
/// struct NotAVerdict(u8);
///
/// // error[E0277]: the trait bound `NotAVerdict: Verdict` is not satisfied
/// impl Aggregatable for NotAVerdict {
///     fn aggregate(
///         _effects: &[CausalEffect<Self>],
///         _logic: &AggregateLogic,
///         _threshold: Option<f64>,
///     ) -> Result<CausalEffect<Self>, CausalityError> {
///         unimplemented!()
///     }
/// }
/// ```
///
/// Migration: implement [`Verdict`] for your carrier (`bottom`/`top`/`meet`/`join`/`complement`,
/// lawful per `num.verdict.*`), or aggregate into a shipped carrier (`bool`, `f64`,
/// `UncertainBool`, `UncertainF64`).
pub trait Aggregatable: Verdict + Sized {
    /// Aggregates `effects` by `logic`.
    ///
    /// `threshold` is the probability above which an effect counts as active under
    /// `AggregateLogic::Some(k)`:
    ///
    /// - `bool` needs none and ignores it.
    /// - `f64` counts the values strictly above it, and above 0.5 when it is `None`. The other
    ///   modes ignore it.
    /// - `UncertainBool` requires it in every mode. Only `Some(k)` tests each effect against it.
    ///
    /// # Errors
    ///
    /// Returns a `CausalityError` if an effect holds no value, if `UncertainBool` gets no threshold,
    /// if `Some(k)` gets a NaN threshold for `f64` or `UncertainBool`, if `Some(k)` gets a NaN `f64`
    /// value, and always for `UncertainF64`.
    fn aggregate(
        effects: &[CausalEffect<Self>],
        logic: &AggregateLogic,
        threshold: Option<f64>,
    ) -> Result<CausalEffect<Self>, CausalityError>;
}

/// Main dispatcher function for aggregation.
pub fn aggregate_effects<T: Aggregatable>(
    effects: &[CausalEffect<T>],
    logic: &AggregateLogic,
    threshold_value: Option<f64>,
) -> Result<CausalEffect<T>, CausalityError> {
    if effects.is_empty() {
        return Err(CausalityError::EmptyCollection());
    }
    T::aggregate(effects, logic, threshold_value)
}

impl Aggregatable for bool {
    fn aggregate(
        effects: &[CausalEffect<bool>],
        logic: &AggregateLogic,
        _threshold: Option<f64>,
    ) -> Result<CausalEffect<bool>, CausalityError> {
        let bools: Result<Vec<bool>, _> = effects
            .iter()
            .map(|e| {
                e.as_value().copied().ok_or_else(|| {
                    CausalityError::TypeConversionError(format!(
                        "Expected Value(bool), found {:?}",
                        e
                    ))
                })
            })
            .collect();

        let bools = bools?;
        let final_bool = match logic {
            AggregateLogic::All => bools.iter().all(|&b| b),
            AggregateLogic::Any => bools.iter().any(|&b| b),
            AggregateLogic::None => bools.iter().all(|&b| !b),
            AggregateLogic::Some(k) => bools.iter().filter(|&&b| b).count() >= *k,
        };
        Ok(CausalEffect::value(final_bool))
    }
}

impl Aggregatable for f64 {
    fn aggregate(
        effects: &[CausalEffect<f64>],
        logic: &AggregateLogic,
        threshold: Option<f64>,
    ) -> Result<CausalEffect<f64>, CausalityError> {
        let probs: Result<Vec<f64>, _> = effects
            .iter()
            .map(|e| {
                e.as_value().copied().ok_or_else(|| {
                    CausalityError::TypeConversionError(format!(
                        "Expected Value(f64), found {:?}",
                        e
                    ))
                })
            })
            .collect();

        let probs = probs?;
        let final_prob = match logic {
            AggregateLogic::All => probs.iter().product(),
            AggregateLogic::Any => 1.0 - probs.iter().map(|p| 1.0 - p).product::<f64>(),
            AggregateLogic::None => probs.iter().map(|p| 1.0 - p).product::<f64>(),
            AggregateLogic::Some(k) => {
                let threshold = threshold.unwrap_or(0.5);
                if threshold.is_nan() {
                    return Err(CausalityError::Custom(
                        "The aggregation threshold must be a number",
                    ));
                }
                if probs.iter().any(|p| p.is_nan()) {
                    return Err(CausalityError::Custom(
                        "The aggregated probabilities must be numbers",
                    ));
                }
                let count = probs.iter().filter(|&&p| p > threshold).count();
                if count >= *k { 1.0 } else { 0.0 }
            }
        };
        Ok(CausalEffect::value(final_prob))
    }
}

impl Aggregatable for UncertainBool {
    fn aggregate(
        effects: &[CausalEffect<UncertainBool>],
        logic: &AggregateLogic,
        threshold: Option<f64>,
    ) -> Result<CausalEffect<UncertainBool>, CausalityError> {
        let threshold = threshold.ok_or_else(|| {
            CausalityError::MissingParameter("Threshold is required for uncertain aggregation")
        })?;

        let u_bools: Result<Vec<UncertainBool>, _> = effects
            .iter()
            .map(|e| {
                e.as_value().cloned().ok_or_else(|| {
                    CausalityError::TypeConversionError(format!(
                        "Expected Value(UncertainBool), found {:?}",
                        e
                    ))
                })
            })
            .collect();

        let u_bools = u_bools?;
        let final_ubool = match logic {
            AggregateLogic::All => u_bools
                .into_iter()
                .reduce(|acc, u| acc & u)
                .ok_or_else(CausalityError::EmptyCollection)?,
            AggregateLogic::Any => u_bools
                .into_iter()
                .reduce(|acc, u| acc | u)
                .ok_or_else(CausalityError::EmptyCollection)?,
            AggregateLogic::None => {
                let res = u_bools
                    .into_iter()
                    .reduce(|acc, u| acc | u)
                    .ok_or_else(CausalityError::EmptyCollection)?;
                !res
            }
            AggregateLogic::Some(k) => {
                let bools: Result<Vec<bool>, _> = u_bools
                    .iter()
                    .map(|u| u.to_bool_from_entropy(threshold, 0.95, 0.05, 1000))
                    .collect();
                let true_count = bools
                    .map_err(|e| CausalityError::UncertainError(e.to_string()))?
                    .iter()
                    .filter(|&&b| b)
                    .count();
                UncertainBool::point(true_count >= *k)
            }
        };
        Ok(CausalEffect::value(final_ubool))
    }
}

impl Aggregatable for UncertainF64 {
    fn aggregate(
        _effects: &[CausalEffect<UncertainF64>],
        _logic: &AggregateLogic,
        _threshold: Option<f64>,
    ) -> Result<CausalEffect<UncertainF64>, CausalityError> {
        Err(CausalityError::UnsupportedOperation(
            "Direct aggregation of UncertainF64 is not supported. Convert to UncertainBool first.",
        ))
    }
}
