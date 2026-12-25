/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality::utils_test::test_utils;
use deep_causality::{
    Assumable, AssumptionError, Model, NumericalValue, PropagatingEffect, Transferable,
};
use std::sync::{Arc, RwLock};

#[test]
fn test_assumptions_no_assumptions_err() {
    let id = 1;
    let author = "John Doe";
    let description = "This is a test model";
    let assumptions = None;
    let causaloid = Arc::new(test_utils::get_test_causaloid_deterministic(32));
    let context = Some(Arc::new(RwLock::new(test_utils::get_test_context())));

    let model = Model::new(id, author, description, assumptions, causaloid, context);

    assert_eq!(model.id(), id);
    assert_eq!(model.author(), author);
    assert_eq!(model.description(), description);
    assert!(model.assumptions().is_none());

    let data: Vec<PropagatingEffect<NumericalValue>> = test_utils::get_test_num_array()
        .iter()
        .map(|&x| PropagatingEffect::from_value(x))
        .collect();

    // AssumptionError::NoAssumptionsDefined
    let res = model.verify_assumptions(&data);
    assert!(res.is_err());

    let err = res.unwrap_err();
    assert_eq!(err, AssumptionError::NoAssumptionsDefined)
}

#[test]
fn test_assumptions_no_data_err() {
    let id = 1;
    let author = "John Doe";
    let description = "This is a test model";
    let assumptions = Some(Arc::new(vec![test_utils::get_test_assumption()]));
    let causaloid = Arc::new(test_utils::get_test_causaloid_deterministic(23));
    let context = Some(Arc::new(RwLock::new(test_utils::get_test_context())));

    let model = Model::new(
        id,
        author,
        description,
        assumptions,
        causaloid.clone(),
        context,
    );

    assert_eq!(model.id(), id);
    assert_eq!(model.author(), author);
    assert_eq!(model.description(), description);
    assert!(model.assumptions().is_some());
    assert_eq!(*model.causaloid(), causaloid);

    // AssumptionError::NoDataToTestDefined
    let res = model.verify_assumptions(&[]);
    assert!(res.is_err());

    let err = res.unwrap_err();
    assert_eq!(err, AssumptionError::NoDataToTestDefined);
}

#[test]
fn test_assumptions_assumption_err() {
    let id = 1;
    let author = "John Doe";
    let description = "This is a test model";
    let assumptions = Some(Arc::new(vec![test_utils::get_test_assumption_error()]));
    let causaloid = Arc::new(test_utils::get_test_causaloid_deterministic(54));
    let context = None;

    let model = Model::new(
        id,
        author,
        description,
        assumptions,
        causaloid.clone(),
        context,
    );

    assert_eq!(model.id(), id);
    assert_eq!(model.author(), author);
    assert_eq!(model.description(), description);
    assert!(model.assumptions().is_some());
    assert_eq!(*model.causaloid(), causaloid);

    let data: Vec<PropagatingEffect<NumericalValue>> = test_utils::get_test_num_array()
        .iter()
        .map(|&x| PropagatingEffect::from_value(x))
        .collect();

    // The error of the assumption function comes back unchanged.
    let res = model.verify_assumptions(&data);
    assert_eq!(
        res,
        Err(AssumptionError::AssumptionFailed("Test error".to_string()))
    );
}

#[test]
fn test_verify_assumptions_failed() {
    let id = 1;
    let author = "John Doe";
    let description = "This is a test model";
    let assumptions = Some(Arc::new(vec![test_utils::get_test_assumption_false()]));
    let causaloid = Arc::new(test_utils::get_test_causaloid_deterministic(12));
    let context = Some(Arc::new(RwLock::new(test_utils::get_test_context())));

    let model = Model::new(
        id,
        author,
        description,
        assumptions,
        causaloid.clone(),
        context,
    );

    assert_eq!(model.id(), id);
    assert_eq!(model.author(), author);
    assert_eq!(model.description(), description);
    assert!(model.assumptions().is_some());
    assert_eq!(*model.causaloid(), causaloid);

    let data: Vec<PropagatingEffect<NumericalValue>> = test_utils::get_test_num_array()
        .iter()
        .map(|&x| PropagatingEffect::from_value(x))
        .collect();

    // The error names the assumption that does not hold.
    let res = model.verify_assumptions(&data);
    let expected = "Assumption: id: 2, description: Test assumption that is always false, \
                    assumption_tested: true, assumption_valid: false";
    assert_eq!(
        res,
        Err(AssumptionError::AssumptionFailed(expected.to_string()))
    );
}

#[test]
fn test_verify_assumptions_success() {
    let id = 1;
    let author = "John Doe";
    let description = "This is a test model";
    let assumptions = Some(Arc::new(vec![test_utils::get_test_assumption()]));
    let causaloid = Arc::new(test_utils::get_test_causaloid_deterministic(53));
    let context = Some(Arc::new(RwLock::new(test_utils::get_test_context())));

    let model = Model::new(
        id,
        author,
        description,
        assumptions,
        causaloid.clone(),
        context,
    );

    assert_eq!(model.id(), id);
    assert_eq!(model.author(), author);
    assert_eq!(model.description(), description);
    assert!(model.assumptions().is_some());
    assert_eq!(*model.causaloid(), causaloid);

    let data: Vec<PropagatingEffect<NumericalValue>> = test_utils::get_test_num_array()
        .iter()
        .map(|&x| PropagatingEffect::from_value(x))
        .collect();

    let res = model.verify_assumptions(&data);
    assert!(res.is_ok());
}

/// A model that carries an empty list has no assumptions, like a model that carries none.
#[test]
fn test_verify_assumptions_empty_list_err() {
    let model = Model::new(
        1,
        "John Doe",
        "This is a test model",
        Some(Arc::new(vec![])),
        Arc::new(test_utils::get_test_causaloid_deterministic(53)),
        None,
    );

    let res = model.verify_assumptions(&[PropagatingEffect::from_value(1.0)]);
    assert_eq!(res, Err(AssumptionError::NoAssumptionsDefined));
}

/// Verification stops at the first assumption that does not hold.
#[test]
fn test_verify_assumptions_stops_at_the_first_failure() {
    let assumptions = Arc::new(vec![
        test_utils::get_test_assumption(),
        test_utils::get_test_assumption_false(),
        test_utils::get_test_assumption(),
    ]);
    let model = Model::new(
        1,
        "John Doe",
        "This is a test model",
        Some(assumptions.clone()),
        Arc::new(test_utils::get_test_causaloid_deterministic(53)),
        None,
    );

    let res = model.verify_assumptions(&[PropagatingEffect::from_value(1.0)]);
    assert!(matches!(res, Err(AssumptionError::AssumptionFailed(_))));
    let tested: Vec<bool> = assumptions.iter().map(|a| a.assumption_tested()).collect();
    assert_eq!(tested, [true, true, false]);
}
