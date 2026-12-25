/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::{Causable, CausalState, Identifiable, PropagatingEffect, UncertainParameter};
use deep_causality_context::BaseContext;

use deep_causality::utils_test::test_utils;
use std::sync::Arc;

#[test]
fn test_new() {
    let causaloid = test_utils::get_test_causaloid_deterministic(1);
    assert!(causaloid.is_singleton());
    assert_eq!(1, causaloid.id());
    assert_eq!(
        "tests whether data exceeds threshold of 0.55".to_string(),
        causaloid.description()
    );

    let id = 42;
    let version = 1;
    // CausalState now takes an PropagatingEffect enum.
    let data = PropagatingEffect::from_value(0.23f64);
    let cs = CausalState::new(id, version, data, causaloid, None);

    assert_eq!(cs.id(), id);
    assert_eq!(cs.version(), version);
}

#[test]
fn test_eval() {
    let id = 42;
    let version = 1;
    let causaloid = test_utils::get_test_causaloid_deterministic(1);

    // Case 1: Evaluation results in Boolean(false)
    let data_fail = PropagatingEffect::from_value(0.23f64);
    let cs1 = CausalState::new(id, version, data_fail, causaloid.clone(), None);

    let res = cs1.eval();
    assert!(res.is_ok());
    // The result is a PropagatingEffect, not a bool.
    let res = res.unwrap();
    assert!(!res.value_cloned().unwrap());

    // Case 2: Evaluation results in Boolean(true)
    let data_success = PropagatingEffect::from_value(0.93f64);
    let cs2 = CausalState::new(id, version, data_success, causaloid, None);

    let res = cs2.eval();
    assert!(res.is_ok());
    let res = res.unwrap();
    assert!(res.value_cloned().unwrap());
}

#[test]
fn eval_with_data() {
    let id = 42;
    let version = 1;
    // The initial data in the state is often just a default.
    let initial_data = PropagatingEffect::none();
    let causaloid = test_utils::get_test_causaloid_deterministic(1);
    let cs = CausalState::new(id, version, initial_data, causaloid, None);

    // Evaluating with internal data (None) should fail the causaloid's check.
    let res = cs.eval();
    dbg!(&res);
    assert!(res.is_ok());
    assert!(res.unwrap().error().is_some());

    // Now evaluate with external data.
    // Case 1: Fails evaluation
    let external_data_fail = PropagatingEffect::from_value(0.11f64);
    let res = cs.eval_with_data(&external_data_fail);
    assert!(res.is_ok());
    let res = res.unwrap();
    assert!(!res.value_cloned().unwrap());

    // Case 2: Succeeds evaluation
    let external_data_success = PropagatingEffect::from_value(0.89f64);
    let res = cs.eval_with_data(&external_data_success);
    assert!(res.is_ok());
    let res = res.unwrap();
    assert!(res.value_cloned().unwrap());
}

#[test]
fn test_to_string() {
    let causaloid = test_utils::get_test_causaloid_deterministic(1);
    assert!(causaloid.is_singleton());
    assert_eq!(1, causaloid.id());
    assert_eq!(
        "tests whether data exceeds threshold of 0.55".to_string(),
        causaloid.description()
    );

    let id = 42;
    let version = 1;
    let data = PropagatingEffect::from_value(0.23f64);
    let cs = CausalState::new(id, version, data, causaloid, None);

    let actual = cs.to_string();
    assert!(actual.contains("CausalState: id: 42 version: 1 data"));
}

#[test]
fn test_context_getter() {
    let id = 42;
    let version = 1;
    // Causaloid with context expects bool input, so we must provide bool data
    let data = PropagatingEffect::from_value(true);

    // Case 1: Causaloid has a context.
    let context = BaseContext::with_capacity(101, "test_context", 1);
    let context_arc = Arc::new(context.clone());
    let causaloid_with_context = test_utils::get_test_causaloid_deterministic_with_context(context);

    let cs_with_context = CausalState::new(id, version, data.clone(), causaloid_with_context, None);

    // context() returns &C and panics if missing, so we get a reference directly
    let retrieved_context_arc = cs_with_context.context();
    let retrieved_context = retrieved_context_arc.read().unwrap();
    assert_eq!(retrieved_context.id(), context_arc.id());
    assert_eq!(retrieved_context.name(), context_arc.name());
}

#[test]
#[should_panic(expected = "Context is required for CausalState but was None")]
fn test_context_getter_panics_without_a_context() {
    let causaloid = test_utils::get_test_causaloid_deterministic(1);
    let cs = CausalState::new(42, 1, PropagatingEffect::from_value(0.23), causaloid, None);
    let _ = cs.context();
}

#[test]
fn test_causaloid_getter() {
    let id = 42;
    let version = 1;
    // Causaloid with context expects bool input
    let data = PropagatingEffect::from_value(true);

    // Case 1: Causaloid has a context.
    let context = BaseContext::with_capacity(101, "test_context", 1);
    let causaloid_with_context = test_utils::get_test_causaloid_deterministic_with_context(context);

    let cs = CausalState::new(
        id,
        version,
        data.clone(),
        causaloid_with_context.clone(),
        None,
    );

    let get_causaloid = cs.causaloid();
    assert_eq!(get_causaloid.id(), causaloid_with_context.id());
}

#[test]
fn test_data_getter() {
    let id = 42;
    let version = 1;
    // Causaloid with context expects bool input
    let data = PropagatingEffect::from_value(true);

    // Case 1: Causaloid has a context.
    let context = BaseContext::with_capacity(101, "test_context", 1);
    let causaloid_with_context = test_utils::get_test_causaloid_deterministic_with_context(context);

    let cs = CausalState::new(
        id,
        version,
        data.clone(),
        causaloid_with_context.clone(),
        None,
    );

    assert_eq!(cs.data(), &data);
}

#[test]
fn test_uncertain_parameter_getter() {
    let state = |parameter| {
        let causaloid = test_utils::get_test_causaloid_deterministic(1);
        CausalState::new(
            1,
            1,
            PropagatingEffect::from_value(0.23),
            causaloid,
            parameter,
        )
    };
    let parameter = Some(UncertainParameter::new(0.6, 0.9, 0.1, 64));

    assert_eq!(state(parameter.clone()).uncertain_parameter(), &parameter);
    assert_eq!(state(None).uncertain_parameter(), &None);
}
