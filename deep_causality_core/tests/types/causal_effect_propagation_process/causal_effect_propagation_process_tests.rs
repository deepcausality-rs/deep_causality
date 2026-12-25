/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{
    CausalEffect, CausalEffectPropagationProcess, CausalityError, CausalityErrorEnum, EffectLog,
    PropagatingEffect, PropagatingProcess,
};
use deep_causality_haft::LogAddEntry;

#[derive(Debug, Clone, PartialEq, Default)]
struct TestLog(Vec<String>);

impl deep_causality_haft::LogAppend for TestLog {
    fn append(&mut self, other: &mut Self) {
        self.0.append(&mut other.0);
    }
}

fn unwrap_value<T: Copy>(val: CausalEffect<T>) -> T {
    val.into_value().expect("expected a value effect")
}

#[test]
fn test_bind_propagation() {
    let initial_process: CausalEffectPropagationProcess<i32, i32, (), String, TestLog> =
        CausalEffectPropagationProcess::new(
            Ok(CausalEffect::value(10)),
            0,
            None,
            TestLog::default(),
        );

    let next_process = initial_process.bind(|val, state, _ctx| {
        let new_val = unwrap_value(val) + 1;
        let new_state = state + 1;
        CausalEffectPropagationProcess::new(
            Ok(CausalEffect::value(new_val)),
            new_state,
            None,
            TestLog(vec!["step1".to_string()]),
        )
    });

    let (outcome, state, _context, logs) = next_process.into_parts();
    assert_eq!(unwrap_value(outcome.unwrap()), 11);
    assert_eq!(state, 1);
    assert_eq!(logs.0, vec!["step1".to_string()]);
}

#[test]
fn test_bind_error_propagation() {
    // Value and error are one channel: an errored process is constructed as `Err`
    // and can no longer also carry a value.
    let error_process: CausalEffectPropagationProcess<i32, i32, (), CausalityError, TestLog> =
        CausalEffectPropagationProcess::new(
            Err(CausalityError::InternalLogicError("test invariant")),
            7,
            Some(()),
            TestLog(vec!["upstream".to_string()]),
        );

    let next_process: CausalEffectPropagationProcess<i32, i32, (), CausalityError, TestLog> =
        error_process.bind(|_, _, _| panic!("ran on an errored process"));

    assert_eq!(*next_process.state(), 7);
    assert_eq!(next_process.context(), &Some(()));
    assert_eq!(next_process.logs().0, ["upstream"]);
    assert_eq!(
        next_process.error().unwrap().0,
        CausalityErrorEnum::InternalLogicError("test invariant".to_string())
    );
    assert!(next_process.value().is_none()); // An errored carrier holds no value
}

#[test]
fn test_with_state() {
    let stateless_effect: CausalEffectPropagationProcess<i32, (), (), String, TestLog> =
        CausalEffectPropagationProcess::new(
            Ok(CausalEffect::value(42)),
            (),
            None,
            TestLog(vec!["init".to_string()]),
        );

    let stateful_process = CausalEffectPropagationProcess::with_state(
        stateless_effect,
        100,
        Some("Context".to_string()),
    );

    let (outcome, state, context, logs) = stateful_process.into_parts();
    assert_eq!(unwrap_value(outcome.unwrap()), 42);
    assert_eq!(state, 100);
    assert_eq!(context, Some("Context".to_string()));
    assert_eq!(logs.0, vec!["init".to_string()]);
}

#[test]
fn test_from_error() {
    let error = CausalityError::InternalLogicError("test invariant");
    let process =
        CausalEffectPropagationProcess::<i32, i32, (), CausalityError, EffectLog>::from_error(
            error,
        );

    assert!(process.error().is_some());
    assert_eq!(
        process.error().unwrap().0,
        CausalityErrorEnum::InternalLogicError("test invariant".to_string())
    );
    assert!(process.value().is_none()); // An errored carrier holds no value
    assert_eq!(*process.state(), 0);
    assert!(process.context().is_none());
}

#[test]
fn test_none() {
    let process = CausalEffectPropagationProcess::<i32, i32, (), CausalityError, EffectLog>::none();

    assert!(process.effect().is_some_and(CausalEffect::is_none));
    assert_eq!(*process.state(), 0);
    assert!(process.context().is_none());
    assert!(process.error().is_none());
}

#[test]
fn test_pure() {
    let process =
        CausalEffectPropagationProcess::<i32, i32, (), CausalityError, EffectLog>::pure(99);

    assert!(matches!(process.value(), Some(&99)));
    assert_eq!(*process.state(), 0);
    assert!(process.context().is_none());
    assert!(process.error().is_none());
}

#[test]
fn test_from_effect() {
    let val = CausalEffect::value(123);
    let process =
        CausalEffectPropagationProcess::<i32, i32, (), CausalityError, EffectLog>::from_effect(val);

    assert!(matches!(process.value(), Some(&123)));
    assert_eq!(*process.state(), 0);
    assert!(process.context().is_none());
    assert!(process.error().is_none());
}

#[test]
fn test_from_effect_with_log() {
    let val = CausalEffect::value(456);
    let logs = EffectLog::from("history");
    let process = CausalEffectPropagationProcess::<
        i32,
        i32,
        (),
        CausalityError,
        EffectLog,
    >::from_effect_with_log(val, logs.clone());

    assert_eq!(process.logs(), &logs);

    assert!(matches!(process.value(), Some(&456)));
    assert_eq!(*process.state(), 0);
    assert!(process.context().is_none());
    assert!(process.error().is_none());
}

/// The value and command constructors on a stateful carrier, against the total constructor.
#[test]
fn test_named_constructors_equal_new() {
    type P = PropagatingProcess<i32, i32, String>;
    let new = |outcome, logs| P::new(outcome, 0, None, logs);
    let logs = || EffectLog::from("history");
    let value = || Ok(CausalEffect::value(7));

    assert_eq!(P::from_value(7), new(value(), EffectLog::new()));
    assert_eq!(P::from_value_with_log(7, logs()), new(value(), logs()));
    assert_eq!(
        P::relay_to(4, CausalEffect::value(7)),
        new(
            Ok(CausalEffect::relay_to(4, CausalEffect::value(7))),
            EffectLog::new()
        )
    );
}

/// `with_state` moves outcome and log over unchanged, whatever the outcome.
#[test]
fn test_with_state_keeps_every_outcome_and_the_log() {
    let outcomes = [
        Ok(CausalEffect::value(7)),
        Ok(CausalEffect::none()),
        Ok(CausalEffect::relay_to(4, CausalEffect::value(7))),
        Err(CausalityError::MissingContext()),
    ];
    for outcome in outcomes {
        let mut logs = EffectLog::new();
        logs.add_entry("one");
        logs.add_entry("two");
        let effect = PropagatingEffect::new(outcome.clone(), (), None, logs.clone());

        let process = PropagatingProcess::with_state(effect, 9_i64, Some("ctx"));

        assert_eq!(
            process,
            PropagatingProcess::new(outcome, 9, Some("ctx"), logs)
        );
    }
}

/// The value accessors yield the scalar only for a value effect; the effect accessors lend whatever
/// the success channel holds.
#[test]
fn test_accessors_on_every_outcome() {
    let process = |outcome| PropagatingEffect::<i32>::new(outcome, (), None, EffectLog::new());
    let relay = CausalEffect::relay_to(4, CausalEffect::value(7));

    let cases = [
        (Ok(CausalEffect::value(7)), Some(7), None),
        (Ok(CausalEffect::none()), None, None),
        (Ok(relay), None, Some(4)),
        (Err(CausalityError::MissingContext()), None, None),
    ];
    for (outcome, value, target) in cases {
        let p = process(outcome.clone());
        assert_eq!(p.value(), value.as_ref());
        assert_eq!(p.value_cloned(), value);
        assert_eq!(p.command_target(), target);
        assert_eq!(p.effect(), outcome.as_ref().ok());
        assert_eq!(p.error(), outcome.as_ref().err());
        assert_eq!(p.is_ok(), outcome.is_ok());
        assert_eq!(p.is_err(), outcome.is_err());
        assert_eq!(p.into_value(), value);
    }
}
