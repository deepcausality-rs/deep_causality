/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::*;

#[derive(Clone, Debug, PartialEq)]
struct Cfg {
    threshold: i32,
}

#[test]
fn test_propagating_process_alternate_context_replaces_only_context() {
    let initial = PropagatingProcess::pure(42_i32);
    let process = PropagatingProcess::with_state(initial, "running", Some(Cfg { threshold: 10 }));

    assert_eq!(*process.state(), "running");
    assert_eq!(process.context().clone().unwrap(), Cfg { threshold: 10 });

    let new_cfg = Cfg { threshold: 99 };
    let alternated = process.alternate_context(new_cfg.clone());

    // Context must change.
    assert_eq!(alternated.context().clone().unwrap(), new_cfg);
    // Value must be preserved.
    if let Some(v) = alternated.value() {
        assert_eq!(*v, 42);
    } else {
        panic!("Expected Value(42)");
    }
    // State must be preserved.
    assert_eq!(*alternated.state(), "running");
    // No error must be introduced.
    assert!(alternated.is_ok());
}

#[test]
fn test_alternate_context_with_error_is_noop() {
    let err = CausalityError::new(CausalityErrorEnum::Custom("upstream failure".into()));
    let process = PropagatingProcess::<i32, &'static str, Cfg>::from_error(err);

    let alternated = process.alternate_context(Cfg { threshold: 99 });

    // Error must propagate, context must not change to the new value.
    assert_eq!(
        alternated.error(),
        Some(&CausalityError::Custom("upstream failure"))
    );
    assert!(alternated.context().is_none());
}

#[test]
fn test_alternate_context_appends_log_marker() {
    let initial = PropagatingProcess::pure(1_i32);
    let process = PropagatingProcess::with_state(initial, (), Some(Cfg { threshold: 0 }));
    let alternated = process.alternate_context(Cfg { threshold: 1 });
    assert_eq!(
        alternated.logs().messages().collect::<Vec<_>>(),
        ["!!ContextAlternation!!: context replaced"]
    );
}

#[test]
fn test_clear_context_sets_none_and_logs() {
    let initial = PropagatingProcess::pure(42_i32);
    let process = PropagatingProcess::with_state(initial, "running", Some(Cfg { threshold: 10 }));
    assert!(process.context().is_some());

    let cleared = process.clear_context();

    // Context is cleared to None (the capability `alternate_context` lacked).
    assert!(cleared.context().is_none());
    // Value and state preserved; no error introduced.
    assert_eq!(cleared.value(), Some(&42));
    assert_eq!(*cleared.state(), "running");
    assert!(cleared.is_ok());
    // The clear is recorded in the audit log.
    assert_eq!(
        cleared.logs().messages().collect::<Vec<_>>(),
        ["!!ContextCleared!!: context cleared"]
    );
}

#[test]
fn test_clear_context_on_error_is_noop() {
    let err = CausalityError::new(CausalityErrorEnum::Custom("upstream failure".into()));
    let process = PropagatingProcess::<i32, &'static str, Cfg>::new(
        Err(err),
        "running",
        Some(Cfg { threshold: 10 }),
        EffectLog::from("upstream"),
    );
    // A no-op on an errored carrier: every channel is preserved.
    assert_eq!(process.clone().clear_context(), process);
}

#[test]
fn test_alternate_context_on_propagating_effect_is_unit_only() {
    // Documented behaviour: PropagatingEffect (Context = ()) accepts the
    // call but only the audit log changes.
    let effect = PropagatingEffect::pure(7_i32);
    let alternated = effect.alternate_context(());
    assert_eq!(alternated.value(), Some(&7));
    assert_eq!(
        alternated.logs().messages().collect::<Vec<_>>(),
        ["!!ContextAlternation!!: context replaced"]
    );
}
