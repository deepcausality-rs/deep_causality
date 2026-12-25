/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::*;

#[test]
fn test_propagating_effect_alternate_value() {
    let effect = PropagatingEffect::pure(42);
    if let Some(v) = effect.value() {
        assert_eq!(*v, 42);
    } else {
        panic!("Expected Value(42)");
    }

    let alternated = effect.alternate_value(100);
    if let Some(v) = alternated.value() {
        assert_eq!(*v, 100);
    } else {
        panic!("Expected Value(100)");
    }
}

#[test]
fn test_propagating_effect_alternate_value_with_error() {
    let err = CausalityError::new(CausalityErrorEnum::Custom("Something bad happened".into()));
    let effect = PropagatingEffect::<i32>::from_error(err);

    assert!(effect.is_err());

    let alternated = effect.alternate_value(100);

    // Alternation should NOT happen if there is an error
    assert_eq!(
        alternated.error(),
        Some(&CausalityError::Custom("Something bad happened"))
    );

    // An errored carrier has no value channel: value() lends nothing.
    assert!(alternated.value().is_none());
}

#[test]
fn test_propagating_process_alternate_value() {
    let process = PropagatingProcess::pure(10);
    let process = PropagatingProcess::with_state(process, "initial_state", None::<()>);

    assert_eq!(process.value(), Some(&10));
    assert_eq!(*process.state(), "initial_state");

    let alternated = process.alternate_value(999);

    assert_eq!(alternated.value(), Some(&999));
    // State must be preserved across a value-channel alternation.
    assert_eq!(*alternated.state(), "initial_state");
}

#[test]
fn test_alternate_value_appends_log_marker() {
    let effect = PropagatingEffect::pure(1_i32);
    let alternated = effect.alternate_value(2);
    assert_eq!(
        alternated.logs().messages().collect::<Vec<_>>(),
        ["!!ValueAlternation!!: Value(1) replaced with Value(2)"]
    );
}

/// The substitution works on a carrier without a value, and the log names what was replaced.
#[test]
fn test_alternate_value_replaces_absence_and_commands() {
    let relay = CausalEffect::relay_to(3, CausalEffect::value(1));
    for (effect, rendered) in [
        (CausalEffect::none(), "None"),
        (relay, "RelayTo(3, Value(1))"),
    ] {
        let alternated = PropagatingEffect::from_effect(effect).alternate_value(2_i32);
        assert_eq!(alternated.effect(), Some(&CausalEffect::value(2)));
        assert_eq!(
            alternated.logs().messages().collect::<Vec<_>>(),
            [format!(
                "!!ValueAlternation!!: {rendered} replaced with Value(2)"
            )]
        );
    }
}
