/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{Free, FreeWitness, OptionWitness, Pure, ResultWitness, VecWitness};

#[test]
fn test_pure_option() {
    let val = OptionWitness::pure(42);
    assert_eq!(val, Some(42));

    let val_str = OptionWitness::pure("hello");
    assert_eq!(val_str, Some("hello"));
}

#[test]
fn test_pure_result() {
    let val: Result<i32, &str> = ResultWitness::pure(42);
    assert_eq!(val, Ok(42));
}

#[test]
fn test_pure_vec() {
    let val = VecWitness::pure(10);
    assert_eq!(val, vec![10]);
}

#[test]
fn test_pure_free_is_a_leaf() {
    let program = FreeWitness::<OptionWitness>::pure(7);
    assert_eq!(program, Free::Pure(7));
}
