/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::MetricError;

#[test]
fn test_sign_convention_mismatch_display() {
    let error = MetricError::sign_convention_mismatch("expected East Coast, got West Coast");
    let msg = format!("{}", error);
    assert!(msg.contains("Sign convention mismatch"));
    assert!(msg.contains("expected East Coast"));
}

#[test]
fn test_invalid_dimension_display() {
    let error = MetricError::invalid_dimension("dimension cannot be zero");
    let msg = format!("{}", error);
    assert!(msg.contains("Invalid dimension"));
    assert!(msg.contains("cannot be zero"));
}

#[test]
fn test_validation_failed_display() {
    let error = MetricError::validation_failed("sign must be +1, -1, or 0");
    let msg = format!("{}", error);
    assert!(msg.contains("validation failed"));
    assert!(msg.contains("sign must be"));
}

#[test]
fn test_conversion_error_display() {
    let error = MetricError::conversion_error("cannot convert non-Lorentzian metric");
    let msg = format!("{}", error);
    assert!(msg.contains("Conversion error"));
    assert!(msg.contains("non-Lorentzian"));
}

#[test]
fn test_error_equality() {
    let e1 = MetricError::invalid_dimension("test");
    let e2 = MetricError::invalid_dimension("test");
    let e3 = MetricError::invalid_dimension("other");

    assert_eq!(e1, e2);
    assert_ne!(e1, e3);
}

#[test]
fn test_error_variants_with_equal_messages_are_distinct() {
    let errors = [
        MetricError::sign_convention_mismatch("test"),
        MetricError::invalid_dimension("test"),
        MetricError::validation_failed("test"),
        MetricError::conversion_error("test"),
    ];
    for (i, a) in errors.iter().enumerate() {
        for (j, b) in errors.iter().enumerate() {
            assert_eq!(a == b, i == j, "{:?} against {:?}", a, b);
        }
    }
}

#[test]
fn test_error_debug() {
    let error = MetricError::validation_failed("test");
    let debug = format!("{:?}", error);
    assert!(debug.contains("ValidationFailed"));
}
