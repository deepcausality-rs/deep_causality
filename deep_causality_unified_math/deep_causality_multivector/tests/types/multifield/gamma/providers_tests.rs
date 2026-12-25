/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The gamma tensors hold the same values at every scalar precision.

use deep_causality_metric::Metric;
use deep_causality_multivector::{get_basis_gammas, get_dual_basis_gammas, get_gammas};
use deep_causality_tensor::CausalTensor;

fn assert_same_values(narrow: CausalTensor<f32>, wide: CausalTensor<f64>) {
    assert_eq!(narrow.shape(), wide.shape());
    let widened: Vec<f64> = narrow.as_slice().iter().map(|&x| f64::from(x)).collect();
    assert_eq!(widened, wide.as_slice());
}

#[test]
fn test_gammas_agree_across_precisions() {
    let metric = Metric::from_signature(3, 0, 0);
    assert_same_values(get_gammas(&metric).unwrap(), get_gammas(&metric).unwrap());
}

#[test]
fn test_basis_gammas_agree_across_precisions() {
    let metric = Metric::from_signature(3, 0, 0);
    assert_same_values(
        get_basis_gammas(&metric).unwrap(),
        get_basis_gammas(&metric).unwrap(),
    );
}

#[test]
fn test_dual_basis_gammas_agree_across_precisions() {
    let metric = Metric::from_signature(3, 0, 0);
    assert_same_values(
        get_dual_basis_gammas(&metric).unwrap(),
        get_dual_basis_gammas(&metric).unwrap(),
    );
}
