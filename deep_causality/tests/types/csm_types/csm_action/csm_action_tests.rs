/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::{ActionError, CausalAction};
use std::sync::atomic::{AtomicUsize, Ordering};

fn hello_state() -> Result<(), ActionError> {
    println!("Hello State");

    Ok(())
}

fn get_test_action() -> CausalAction {
    let func = hello_state;
    let descr = "Test action that prints Hello State";
    let version = 1;

    CausalAction::new(func, descr, version)
}

#[test]
fn test_new() {
    let ca = get_test_action();

    assert_eq!(ca.description(), "Test action that prints Hello State");
    assert_eq!(ca.version(), 1);
}

#[test]
fn test_action_getter() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    fn count() -> Result<(), ActionError> {
        CALLS.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    let ca = CausalAction::new(count, "count", 1);

    // The getter returns the stored function without running it.
    let func = ca.action();
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    assert!(func().is_ok());
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
}

#[test]
fn test_fire() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    fn fail_after_first() -> Result<(), ActionError> {
        match CALLS.fetch_add(1, Ordering::SeqCst) {
            0 => Ok(()),
            n => Err(ActionError(format!("call {n}"))),
        }
    }
    let ca = CausalAction::new(fail_after_first, "fail after first", 1);
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);

    // Each call runs the function once and returns what it returns.
    assert!(ca.fire().is_ok());
    assert!(matches!(ca.fire(), Err(ActionError(m)) if m == "call 1"));
    assert_eq!(CALLS.load(Ordering::SeqCst), 2);
}

#[test]
fn test_display() {
    let func = hello_state;
    let descr = "Test action that prints Hello State";
    let version = 1;

    let ca = CausalAction::new(func, descr, version);
    let expected =
        "CausalAction { descr: \"Test action that prints Hello State\", version: 1 }".to_string();
    assert_eq!(ca.to_string(), expected);
}
#[test]
fn test_clone_keeps_function_description_and_version() {
    fn fail() -> Result<(), ActionError> {
        Err(ActionError("original".to_string()))
    }
    let action = CausalAction::new(fail, "Test Action", 3);

    let clone = action.clone();
    assert_eq!(clone.description(), "Test Action");
    assert_eq!(clone.version(), 3);
    assert!(matches!(clone.fire(), Err(ActionError(m)) if m == "original"));
    assert_eq!(format!("{clone:?}"), format!("{action:?}"));
}
