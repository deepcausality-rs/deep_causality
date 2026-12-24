/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the array fixtures.

use deep_causality_num::{BFloat16, Float106};
use deep_causality_stats::utils_tests::{lift_array, uniform};

#[test]
fn lift_array_crosses_each_element_in_order() {
    assert_eq!(lift_array::<f32>(&[0.1, -2.0]), [0.1f32, -2.0]);
    assert_eq!(lift_array::<BFloat16>(&[0.1])[0].to_f64(), 0.10009765625);
    assert!(lift_array::<f64>(&[]).is_empty());
}

#[test]
fn uniform_is_n_entries_of_one_over_n() {
    assert_eq!(uniform::<f64>(4), [0.25; 4]);
    assert_eq!(uniform::<f64>(1), [1.0]);
    // The quotient is formed at f64 at every scalar.
    assert_eq!(uniform::<Float106>(3), [Float106::from(1.0 / 3.0); 3]);
}
