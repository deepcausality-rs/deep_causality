/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The error type: each variant keeps its payload, prints it, and is told apart from the other.

use deep_causality_homology::{HomologyError, HomologyErrorEnum};
use deep_causality_linear::LinearError;
use std::error::Error;

#[test]
fn test_the_linear_algebra_variant_carries_and_prints_its_message() {
    let err = HomologyError::LinearAlgebraError("rank overflowed");
    assert_eq!(
        err.0,
        HomologyErrorEnum::LinearAlgebraError("rank overflowed".to_string())
    );
    assert_eq!(err.to_string(), "Linear algebra error: rank overflowed");
}

#[test]
fn test_the_chain_group_variant_carries_and_prints_its_message() {
    let err = HomologyError::ChainGroupMismatch("C_1 against C_2");
    assert_eq!(
        err.0,
        HomologyErrorEnum::ChainGroupMismatch("C_1 against C_2".to_string())
    );
    assert_eq!(err.to_string(), "Chain group mismatch: C_1 against C_2");
}

/// Equality reads the variant and the payload.
#[test]
fn test_errors_differ_by_variant_and_by_message() {
    let a = HomologyError::LinearAlgebraError("x");
    assert_ne!(a, HomologyError::ChainGroupMismatch("x"));
    assert_ne!(a, HomologyError::LinearAlgebraError("y"));
}

/// The conversion keeps the text of the linear-algebra error, numbers included.
#[test]
fn test_a_linear_error_converts_with_its_message() {
    let source = LinearError::NotSquare((2, 7));
    let text = source.to_string();
    assert!(text.contains('2') && text.contains('7'), "{text}");
    assert_eq!(
        HomologyError::from(source),
        HomologyError::LinearAlgebraError(text)
    );
}

/// The error is usable behind `dyn Error`, and reports no source.
#[test]
fn test_the_error_is_a_standard_error() {
    let boxed: Box<dyn Error> = Box::new(HomologyError::ChainGroupMismatch("m"));
    assert_eq!(boxed.to_string(), "Chain group mismatch: m");
    assert!(boxed.source().is_none());
}
