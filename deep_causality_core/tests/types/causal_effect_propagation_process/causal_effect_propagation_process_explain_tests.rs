/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{CausalEffect, EffectLog};
use deep_causality_core::{CausalEffectPropagationProcess, CausalityError};
use deep_causality_haft::LogAddEntry;

#[test]
fn test_explain_value_only() {
    let process: CausalEffectPropagationProcess<i32, (), (), CausalityError, EffectLog> =
        CausalEffectPropagationProcess::new(
            Ok(CausalEffect::value(42)),
            (),
            None,
            EffectLog::new(),
        );

    let explanation = process.explain();

    assert_eq!(explanation, "Final Value: Value(42)\n");
}

#[test]
fn test_explain_with_error() {
    // Value and error are one channel: an errored process holds no value, so
    // explain() prints the error arm INSTEAD of a final value.
    let error = CausalityError::InternalLogicError("test invariant");
    let process: CausalEffectPropagationProcess<i32, (), (), CausalityError, EffectLog> =
        CausalEffectPropagationProcess::new(Err(error), (), None, EffectLog::new());

    let explanation = process.explain();

    assert_eq!(
        explanation,
        "Error: CausalityError(InternalLogicError(\"test invariant\"))\n"
    );
}

#[test]
fn test_explain_with_logs() {
    let mut logs = EffectLog::new();
    logs.add_entry("Step 1: Processing data");
    logs.add_entry("Step 2: Computing result");

    let process: CausalEffectPropagationProcess<i32, (), (), CausalityError, EffectLog> =
        CausalEffectPropagationProcess::new(Ok(CausalEffect::value(100)), (), None, logs);

    assert_eq!(
        process.explain(),
        format!("Final Value: Value(100)\n--- Logs ---\n{}", process.logs())
    );
    assert_eq!(
        process.logs().messages().collect::<Vec<_>>(),
        ["Step 1: Processing data", "Step 2: Computing result"]
    );
}

#[test]
fn test_explain_with_error_and_logs() {
    // A process holds a value or an error, never both: the explanation is the error arm plus the
    // logs.
    let mut logs = EffectLog::new();
    logs.add_entry("Initial computation");
    logs.add_entry("Final computation");

    let error = CausalityError::InternalLogicError("test invariant");
    let process: CausalEffectPropagationProcess<i32, (), (), CausalityError, EffectLog> =
        CausalEffectPropagationProcess::new(Err(error), (), None, logs);

    assert_eq!(
        process.explain(),
        format!(
            "Error: CausalityError(InternalLogicError(\"test invariant\"))\n--- Logs ---\n{}",
            process.logs()
        )
    );
}

#[test]
fn test_explain_with_effect_value_none() {
    let process: CausalEffectPropagationProcess<i32, (), (), CausalityError, EffectLog> =
        CausalEffectPropagationProcess::new(Ok(CausalEffect::none()), (), None, EffectLog::new());

    let explanation = process.explain();

    assert_eq!(explanation, "Final Value: None\n");
}

/// `Display` of a stateless process is its `Debug` rendering.
#[test]
fn test_display_renders_every_channel() {
    let process: CausalEffectPropagationProcess<i32, (), (), CausalityError, Vec<&str>> =
        CausalEffectPropagationProcess::new(Ok(CausalEffect::value(42)), (), Some(()), vec!["a"]);

    assert_eq!(
        process.to_string(),
        "CausalEffectPropagationProcess { outcome: Ok(Value(42)), state: (), context: Some(()), \
         logs: [\"a\"] }"
    );
}
