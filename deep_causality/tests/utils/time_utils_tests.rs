/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::time_utils;

/// The closure runs once and its result comes back.
#[test]
fn test_time_execution() {
    let mut calls = 0;
    let res = time_utils::time_execution(
        || {
            calls += 1;
            42
        },
        "run",
    );
    assert_eq!(res, 42);
    assert_eq!(calls, 1);
}
