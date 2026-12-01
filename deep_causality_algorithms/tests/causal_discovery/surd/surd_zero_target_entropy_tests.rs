/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! A constant target: the target marginal is concentrated in a single state, so `H(target)` is
//! zero. The information-leak ratio `H(target | sources) / H(target)` is then not formed and the
//! leak is reported as zero. The XOR-style "info-leak-zero" fixtures elsewhere keep `H(target)`
//! positive and reach zero through `H(target | sources) == 0`.

use deep_causality_algorithms::surd::{MaxOrder, surd_states, surd_states_cdl};
use deep_causality_tensor::CausalTensor;

const TOLERANCE: f64 = 1e-10;

/// Probability table on shape `[2, 2, 2]` whose entire mass sits on target
/// state `T = 0`. The target marginal is therefore `[1, 0]`, giving
/// `H(target) = 0`.
fn constant_target_table() -> Vec<f64> {
    let mut data = vec![0.0_f64; 8];
    let idx = |t: usize, s1: usize, s2: usize| (t * 2 + s1) * 2 + s2;
    // All mass on T = 0, spread across the source states so the sources are
    // still varied (only the *target* is constant).
    data[idx(0, 0, 0)] = 0.25;
    data[idx(0, 0, 1)] = 0.25;
    data[idx(0, 1, 0)] = 0.25;
    data[idx(0, 1, 1)] = 0.25;
    data
}

#[test]
fn test_info_leak_zero_when_target_entropy_zero() {
    let p_raw: CausalTensor<f64> =
        CausalTensor::new(constant_target_table(), vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();
    assert!(result.info_leak().abs() < TOLERANCE);
    // The target state that never occurs has probability zero and contributes nothing.
    assert!(result.redundant_info().is_empty());
    assert!(result.synergistic_info().is_empty());
}

#[test]
fn test_info_leak_zero_when_target_entropy_zero_cdl() {
    let opt: Vec<Option<f64>> = constant_target_table().into_iter().map(Some).collect();
    let p_raw = CausalTensor::new(opt, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert!(result.info_leak().abs() < TOLERANCE);
}
