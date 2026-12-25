/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algorithms::surd::{MaxOrder, surd_states_cdl};
use deep_causality_tensor::{CausalTensor, CausalTensorError};

#[test]
fn test_mi_calculation_with_all_nones_cdl() {
    let data: Vec<Option<f64>> = vec![None; 8];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max);
    assert!(matches!(result, Err(CausalTensorError::InvalidOperation)));
}

/// Six equally likely cells. The source states 00 and 11 occur with both target states, 01 and 10
/// with one.
#[test]
fn test_some_none_cells_cdl() {
    let data: Vec<Option<f64>> = vec![
        Some(0.1),
        Some(0.1), // T=0, S1=0
        None,
        Some(0.1), // T=0, S1=1
        Some(0.1),
        None, // T=1, S1=0
        Some(0.1),
        Some(0.1), // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).expect("Failed to build tensor");
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).expect("Failed to run SURD");

    // T is undecided on four of the six cells. Each source alone gives odds 2 : 1.
    let single = 5.0 / 3.0 - 3.0_f64.log2();
    assert!((result.info_leak() - 2.0 / 3.0).abs() < 1e-12);
    assert!((result.mutual_info()[&vec![1]] - single).abs() < 1e-12);
    assert!((result.mutual_info()[&vec![2]] - single).abs() < 1e-12);
    assert!((result.mutual_info()[&vec![1, 2]] - 1.0 / 3.0).abs() < 1e-12);

    // Both sources say equally much, so all of it is shared and nothing is unique.
    assert_eq!(result.redundant_info().len(), 1);
    assert!((result.redundant_info()[&vec![1, 2]] - single).abs() < 1e-12);
    assert!((result.synergistic_info()[&vec![1, 2]] - (1.0 / 3.0 - single)).abs() < 1e-12);
    assert!(result.causal_unique_states().is_empty());
}
