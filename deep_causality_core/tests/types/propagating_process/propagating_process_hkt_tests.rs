/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{
    CausalEffect, CausalEffectPropagationProcess, CausalityError, CausalityErrorEnum, EffectLog,
    PropagatingProcess, PropagatingProcessWitness,
};
use deep_causality_haft::{Applicative, Functor, LogAddEntry, LogSize, Pure};

#[derive(Clone, Default, Debug, PartialEq)]
struct TestState(u32);

#[derive(Clone, Debug, PartialEq)]
struct TestContext(String);

type Witness = PropagatingProcessWitness<TestState, TestContext>;

fn messages(process: &PropagatingProcess<i32, TestState, TestContext>) -> Vec<&str> {
    process.logs().messages().collect()
}

// --- Functor Trait Tests ---

#[test]
fn test_fmap_success() {
    let initial_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(5)),
        TestState(1),
        Some(TestContext("initial".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Initial log");
            log
        },
    );

    let fmapped_process = <PropagatingProcessWitness<TestState, TestContext> as Functor<_>>::fmap(
        initial_process,
        |x| x * 2,
    );

    assert_eq!(fmapped_process.value(), Some(&10));
    assert_eq!(*fmapped_process.state(), TestState(1));
    assert_eq!(
        *fmapped_process.context(),
        Some(TestContext("initial".to_string()))
    );
    assert!(fmapped_process.error().is_none());
    assert_eq!(messages(&fmapped_process), ["Initial log"]);
}

#[test]
fn test_fmap_on_error() {
    let initial_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Err(CausalityError::InternalLogicError("test invariant")),
        TestState(1),
        Some(TestContext("initial".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Error log");
            log
        },
    );

    let fmapped_process = <PropagatingProcessWitness<TestState, TestContext> as Functor<_>>::fmap(
        initial_process,
        |x| x * 2,
    );

    // Function should not be applied; error, state, context, and logs preserved
    assert!(fmapped_process.is_err());
    assert_eq!(fmapped_process.value(), None);
    assert_eq!(*fmapped_process.state(), TestState(1));
    assert_eq!(
        *fmapped_process.context(),
        Some(TestContext("initial".to_string()))
    );
    assert_eq!(
        fmapped_process.error(),
        Some(&CausalityError::InternalLogicError("test invariant"))
    );
    assert_eq!(messages(&fmapped_process), ["Error log"]);
}

#[test]
fn test_fmap_on_none_value_passes_through() {
    let initial_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::none()), // No value, no error
        TestState(1),
        Some(TestContext("initial".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("None value log");
            log
        },
    );

    let fmapped_process = <PropagatingProcessWitness<TestState, TestContext> as Functor<_>>::fmap(
        initial_process,
        |x| x * 2,
    );

    // Totality invariant: a `None` effect passes through unchanged — no value, no fabricated error.
    // State, context, and logs are preserved.
    assert!(fmapped_process.is_ok());
    assert_eq!(fmapped_process.value(), None);
    assert!(fmapped_process.effect().unwrap().is_none());
    assert_eq!(*fmapped_process.state(), TestState(1));
    assert_eq!(
        *fmapped_process.context(),
        Some(TestContext("initial".to_string()))
    );
    assert!(fmapped_process.error().is_none());
    assert_eq!(messages(&fmapped_process), ["None value log"]);
}

// --- Applicative Trait Tests ---
//
// `apply` keeps the function's state. The tests record that behaviour, not a law: `pure` holds the
// default state, so `apply(pure(id), v) == v` fails for a `v` with another state.

#[test]
fn test_applicative_pure() {
    let process: PropagatingProcess<i32, TestState, TestContext> = Witness::pure(100);

    assert_eq!(process.value(), Some(&100));
    assert_eq!(*process.state(), TestState::default());
    assert_eq!(*process.context(), None);
    assert_eq!(process.logs().len(), 0);
}

/// The context comes from the function carrier, or from the argument when the function has none.
#[test]
fn test_applicative_apply_context_precedence() {
    let context = |name: Option<&str>| name.map(|n| TestContext(n.to_string()));
    for (func, arg, expected) in [
        (Some("func"), Some("arg"), Some("func")),
        (Some("func"), None, Some("func")),
        (None, Some("arg"), Some("arg")),
        (None, None, None),
    ] {
        let f_process = PropagatingProcess::new(
            Ok(CausalEffect::value(|x: i32| x + 1)),
            TestState(10),
            context(func),
            EffectLog::new(),
        );
        let a_process = PropagatingProcess::new(
            Ok(CausalEffect::value(5)),
            TestState(20),
            context(arg),
            EffectLog::new(),
        );
        let result = Witness::apply(f_process, a_process);
        assert_eq!(result.value(), Some(&6));
        assert_eq!(*result.context(), context(expected));
    }
}

#[test]
fn test_applicative_apply_success() {
    let f_process: CausalEffectPropagationProcess<
        fn(i32) -> i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(|x| x + 1)),
        TestState(10),
        Some(TestContext("func_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Func process log");
            log
        },
    );

    let a_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(5)),
        TestState(20), // Should be ignored, f_ab's state takes precedence
        Some(TestContext("val_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Value process log");
            log
        },
    );

    let result_process =
        <PropagatingProcessWitness<TestState, TestContext> as Applicative<_>>::apply(
            f_process, a_process,
        );

    assert_eq!(result_process.value(), Some(&6));
    assert_eq!(*result_process.state(), TestState(10)); // State from f_ab is carried over
    assert_eq!(
        *result_process.context(),
        Some(TestContext("func_ctx".to_string()))
    ); // Context from f_ab
    assert!(result_process.error().is_none());
    assert_eq!(
        messages(&result_process),
        ["Func process log", "Value process log"]
    );
}

#[test]
fn test_applicative_apply_with_func_error() {
    let f_process: CausalEffectPropagationProcess<
        fn(i32) -> i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Err(CausalityError::TypeConversionError("test conversion")),
        TestState(10),
        Some(TestContext("func_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Func process error log");
            log
        },
    );

    let a_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(5)),
        TestState(20),
        Some(TestContext("val_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Value process log");
            log
        },
    );

    let result_process =
        <PropagatingProcessWitness<TestState, TestContext> as Applicative<_>>::apply(
            f_process, a_process,
        );

    // The function carrier's error short-circuits; no value is produced
    assert!(result_process.is_err());
    assert_eq!(result_process.value(), None);
    assert_eq!(*result_process.state(), TestState(10));
    assert_eq!(
        *result_process.context(),
        Some(TestContext("func_ctx".to_string()))
    );
    assert_eq!(
        result_process.error(),
        Some(&CausalityError::new(
            CausalityErrorEnum::TypeConversionError("test conversion".to_string())
        ))
    );
    assert_eq!(
        messages(&result_process),
        ["Func process error log", "Value process log"]
    );
}

#[test]
fn test_applicative_apply_with_value_error() {
    let f_process: CausalEffectPropagationProcess<
        fn(i32) -> i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(|x| x + 1)),
        TestState(10),
        Some(TestContext("func_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Func process log");
            log
        },
    );

    let a_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Err(CausalityError::new(CausalityErrorEnum::MaxStepsExceeded)),
        TestState(20),
        Some(TestContext("val_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Value process error log");
            log
        },
    );

    let result_process =
        <PropagatingProcessWitness<TestState, TestContext> as Applicative<_>>::apply(
            f_process, a_process,
        );

    // The value carrier's error short-circuits; the function is not applied
    assert!(result_process.is_err());
    assert_eq!(result_process.value(), None);
    assert_eq!(*result_process.state(), TestState(10));
    assert_eq!(
        *result_process.context(),
        Some(TestContext("func_ctx".to_string()))
    );
    assert_eq!(
        result_process.error(),
        Some(&CausalityError::new(CausalityErrorEnum::MaxStepsExceeded))
    );
    assert_eq!(
        messages(&result_process),
        ["Func process log", "Value process error log"]
    );
}

#[test]
fn test_applicative_apply_with_both_errors() {
    let f_process: CausalEffectPropagationProcess<
        fn(i32) -> i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Err(CausalityError::TypeConversionError("test conversion")),
        TestState(10),
        Some(TestContext("func_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Func process error log");
            log
        },
    );

    let a_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Err(CausalityError::new(CausalityErrorEnum::MaxStepsExceeded)),
        TestState(20),
        Some(TestContext("val_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Value process error log");
            log
        },
    );

    let result_process =
        <PropagatingProcessWitness<TestState, TestContext> as Applicative<_>>::apply(
            f_process, a_process,
        );

    assert!(result_process.is_err());
    assert_eq!(result_process.value(), None);
    assert_eq!(*result_process.state(), TestState(10));
    assert_eq!(
        *result_process.context(),
        Some(TestContext("func_ctx".to_string()))
    );
    // Should prioritize f_ab's error
    assert_eq!(
        result_process.error(),
        Some(&CausalityError::new(
            CausalityErrorEnum::TypeConversionError("test conversion".to_string())
        ))
    );
    assert_eq!(
        messages(&result_process),
        ["Func process error log", "Value process error log"]
    );
}

#[test]
fn test_applicative_apply_with_func_none_value_yields_none() {
    let f_process: CausalEffectPropagationProcess<
        fn(i32) -> i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::none()), // No function
        TestState(10),
        Some(TestContext("func_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Func process log");
            log
        },
    );

    let a_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(5)),
        TestState(20),
        Some(TestContext("val_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Value process log");
            log
        },
    );

    let result_process =
        <PropagatingProcessWitness<TestState, TestContext> as Applicative<_>>::apply(
            f_process, a_process,
        );

    // Totality invariant: a value-less function operand yields absence (`none()`), not an error.
    assert!(result_process.is_ok());
    assert_eq!(result_process.value(), None);
    assert!(result_process.effect().unwrap().is_none());
    assert_eq!(*result_process.state(), TestState(10));
    assert_eq!(
        *result_process.context(),
        Some(TestContext("func_ctx".to_string()))
    );
    assert!(result_process.error().is_none());
    assert_eq!(
        messages(&result_process),
        ["Func process log", "Value process log"]
    );
}

#[test]
fn test_applicative_apply_with_value_none_value_yields_none() {
    let f_process: CausalEffectPropagationProcess<
        fn(i32) -> i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(|x| x + 1)),
        TestState(10),
        Some(TestContext("func_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Func process log");
            log
        },
    );

    let a_process: CausalEffectPropagationProcess<
        i32,
        TestState,
        TestContext,
        CausalityError,
        EffectLog,
    > = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::none()), // No value
        TestState(20),
        Some(TestContext("val_ctx".to_string())),
        {
            let mut log = EffectLog::new();
            log.add_entry("Value process log");
            log
        },
    );

    let result_process =
        <PropagatingProcessWitness<TestState, TestContext> as Applicative<_>>::apply(
            f_process, a_process,
        );

    // Totality invariant: a value-less argument operand yields absence (`none()`), not an error.
    assert!(result_process.is_ok());
    assert_eq!(result_process.value(), None);
    assert!(result_process.effect().unwrap().is_none());
    assert_eq!(*result_process.state(), TestState(10));
    assert_eq!(
        *result_process.context(),
        Some(TestContext("func_ctx".to_string()))
    );
    assert!(result_process.error().is_none());
    assert_eq!(
        messages(&result_process),
        ["Func process log", "Value process log"]
    );
}
