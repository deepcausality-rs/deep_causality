/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algorithms::surd::{MaxOrder, surd_states_cdl};
use deep_causality_tensor::{CausalTensor, CausalTensorError};

#[test]
fn test_uniform_table_has_no_information_at_any_order_cdl() {
    let p_raw = CausalTensor::new(vec![Some(0.125_f64); 8], vec![2, 2, 2]).unwrap();
    for order in [MaxOrder::Min, MaxOrder::Some(2), MaxOrder::Max] {
        let result = surd_states_cdl(&p_raw, order).unwrap();
        assert_eq!(result.mutual_info().len(), 3, "{order}");
        assert!(result.mutual_info().values().all(|mi| mi.abs() < 1e-12));
        assert!(result.redundant_info().is_empty(), "{order}");
        assert!(result.synergistic_info().is_empty(), "{order}");
        assert!((result.info_leak() - 1.0).abs() < 1e-12, "{order}");
    }
}

#[test]
fn test_a_table_without_mass_is_refused_before_the_order_is_checked_cdl() {
    let data: Vec<Option<f64>> = vec![None; 8];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    for order in [MaxOrder::Some(1), MaxOrder::Min, MaxOrder::Max] {
        let result = surd_states_cdl(&p_raw, order);
        assert!(matches!(result, Err(CausalTensorError::InvalidOperation)));
    }
}

#[test]
fn test_invalid_max_order_cdl() {
    let p_raw = CausalTensor::new(vec![Some(0.125); 8], vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Some(3)); // k=3 > n_vars=2
    assert!(matches!(
        result,
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

/// A uniform 2x2x2x2 table without the cells (T=0, S=101) and (T=1, S=011). All three sources
/// decide T on 2 of the 14 cells, so they carry 1/7 bit; a pair carries 3/7 (1 - H(1/3)) bits. The
/// increments add up to the information of the highest order computed.
#[test]
fn test_the_order_caps_the_information_decomposed_cdl() {
    let mut data = vec![Some(0.1_f64); 16];
    data[0b0101] = None;
    data[0b1011] = None;
    let p_raw = CausalTensor::new(data, vec![2, 2, 2, 2]).unwrap();
    let pairs = 0.035_016_071_119_504_47;
    for (order, combinations, total) in [
        (MaxOrder::Min, 6, pairs),
        (MaxOrder::Some(2), 6, pairs),
        (MaxOrder::Some(3), 7, 1.0 / 7.0),
        (MaxOrder::Max, 7, 1.0 / 7.0),
    ] {
        let result = surd_states_cdl(&p_raw, order).unwrap();
        assert_eq!(result.mutual_info().len(), combinations, "{order}");
        let parts: f64 = result
            .redundant_info()
            .values()
            .chain(result.synergistic_info().values())
            .sum();
        assert!((parts - total).abs() < 1e-12, "{order}: {parts}");
    }
}
