/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algorithms::surd::{MaxOrder, surd_states_cdl};
use deep_causality_tensor::CausalTensor;
const TOLERANCE: f64 = 1e-10;

#[test]
fn test_info_leak_zero_cdl() {
    // T is fully determined by S1 and S2, no Nones
    let data: Vec<Option<f64>> = vec![
        Some(0.25),
        Some(0.0),
        Some(0.0),
        Some(0.25),
        Some(0.0),
        Some(0.25),
        Some(0.25),
        Some(0.0),
    ]; // XOR-like
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert!(result.info_leak().abs() < TOLERANCE);
}

#[test]
fn test_info_leak_with_nones_cdl() {
    // Four equally likely cells; only the source state 00 leaves T undecided, on half the mass.
    let data: Vec<Option<f64>> = vec![
        Some(0.25),
        Some(0.25), // T=0, S1=0
        None,
        Some(0.25), // T=0, S1=1
        Some(0.25),
        None, // T=1, S1=0
        None,
        None, // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).expect("Failed to build tensor");
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).expect("Failed to run SURD");

    // H(T | S) / H(T) = (1/2) / H(1/4)
    assert!((result.info_leak() - 0.616_311_453_403_655_7).abs() < TOLERANCE);
}

#[test]
fn test_info_leak_partial_cdl() {
    // Six equally likely cells; T is undecided on the four that share a source state.
    let data: Vec<Option<f64>> = vec![
        Some(0.1),
        Some(0.1),
        None,
        Some(0.1),
        Some(0.1),
        None,
        Some(0.1),
        Some(0.1),
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert!((result.info_leak() - 2.0 / 3.0).abs() < TOLERANCE);
}

#[test]
fn test_info_leak_zero_some_nones_cdl() {
    // T is fully determined by S1 and S2, with some Nones
    let data: Vec<Option<f64>> = vec![
        Some(0.25),
        None,
        None,
        Some(0.25),
        None,
        Some(0.25),
        Some(0.25),
        None,
    ]; // XOR-like with Nones
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert!(result.info_leak().abs() < TOLERANCE);
}
