/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::surd::MaxOrder;
use deep_causality_discovery::{
    CausalDiscovery, CausalDiscoveryConfig, CausalDiscoveryError, SurdCausalDiscovery, SurdConfig,
};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};
use std::collections::BTreeMap;

#[test]
fn test_surd_causal_discovery_success() {
    let data = vec![
        Some(0.1),
        Some(0.2), // P(T=0, S1=0, S2=0), P(T=0, S1=0, S2=1)
        Some(0.0),
        Some(0.2), // P(T=0, S1=1, S2=0), P(T=0, S1=1, S2=1)
        Some(0.3),
        Some(0.0), // P(T=1, S1=0, S2=0), P(T=1, S1=0, S2=1)
        Some(0.1),
        Some(0.1), // P(T=1, S1=1, S2=0), P(T=1, S1=1, S2=1)
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();

    let surd_config = SurdConfig::new(MaxOrder::Max, 0); // Target column 0
    let config = CausalDiscoveryConfig::Surd(surd_config);

    let discoverer = SurdCausalDiscovery;
    let result = discoverer.discover(p_raw, &config).unwrap();

    // I(T; S1) from the marginals p(t, s1) = [[0.3, 0.2], [0.3, 0.2]] is zero, since T and S1 are
    // independent. I(T; S2) follows from p(t, s2) = [[0.1, 0.4], [0.4, 0.1]], a symmetric channel
    // with error rate 1/5: 1 - H(1/5) bits.
    let binary_entropy = |p: f64| -p * p.log2() - (1.0 - p) * (1.0 - p).log2();
    let shared: &BTreeMap<Vec<usize>, f64> = result.mutual_info();
    assert!(shared[&vec![1]].abs() < 1e-12);
    assert!((shared[&vec![2]] - (1.0 - binary_entropy(0.2))).abs() < 1e-12);
    // The leak is H(T | S1, S2) / H(T) with H(T) = 1 bit and the cells (0.1, 0.3), (0.2, 0),
    // (0, 0.1), (0.2, 0.1).
    let leak = 0.4 * binary_entropy(0.25) + 0.3 * binary_entropy(1.0 / 3.0);
    assert!((result.info_leak() - leak).abs() < 1e-12);
}

#[test]
fn test_surd_causal_discovery_moves_the_target_axis_to_the_front() {
    // An asymmetric table with three different extents, so that no two axes can be confused.
    let table = CausalTensor::from_shape_fn(&[2, 3, 4], |i| {
        Some((1 + (7 * i[0] + 5 * i[1] * i[1] + 3 * i[2] * i[0] + i[1] * i[2]) % 11) as f64)
    });
    let run = |table: CausalTensor<Option<f64>>, target| {
        let config = CausalDiscoveryConfig::Surd(SurdConfig::new(MaxOrder::Max, target));
        SurdCausalDiscovery.discover(table, &config).unwrap()
    };
    let expected = run(table.clone(), 0);
    assert!(expected.mutual_info()[&vec![1]] > 0.0);
    // The target sits at `target`; the sources keep their order.
    for (target, axes) in [(1, [1, 0, 2]), (2, [1, 2, 0])] {
        let moved = run(table.permute_axes(&axes).unwrap(), target);
        assert_eq!(moved.mutual_info(), expected.mutual_info());
        assert_eq!(moved.redundant_info(), expected.redundant_info());
        assert_eq!(moved.synergistic_info(), expected.synergistic_info());
        assert_eq!(moved.info_leak(), expected.info_leak());
    }
}

#[test]
fn test_surd_causal_discovery_refuses_a_target_beyond_the_axes() {
    let table = CausalTensor::new(vec![Some(0.125); 8], vec![2, 2, 2]).unwrap();
    let config = CausalDiscoveryConfig::Surd(SurdConfig::new(MaxOrder::Max, 3));
    match SurdCausalDiscovery.discover(table, &config) {
        Err(CausalDiscoveryError::TensorError(CausalTensorError::InvalidParameter(m))) => {
            assert!(m.contains("target_col 3"), "{m}")
        }
        other => panic!("expected InvalidParameter, got {other:?}"),
    }
}

#[test]
fn test_surd_causal_discovery_error_empty_tensor() {
    let p_raw: CausalTensor<Option<f64>> = CausalTensor::new(vec![], vec![0]).unwrap();

    let surd_config = SurdConfig::new(MaxOrder::Max, 0);
    let config = CausalDiscoveryConfig::Surd(surd_config);

    let discoverer = SurdCausalDiscovery;
    let result = discoverer.discover(p_raw, &config);

    assert!(result.is_err());
    if let Err(CausalDiscoveryError::TensorError(e)) = result {
        assert_eq!(e, CausalTensorError::EmptyTensor);
    } else {
        panic!(
            "Expected CausalDiscoveryError::TensorError, got {:?}",
            result
        );
    }
}

#[test]
fn test_surd_causal_discovery_error_invalid_parameter() {
    let p_raw = CausalTensor::new(vec![Some(0.125); 8], vec![2, 2, 2]).unwrap();

    // MaxOrder::Some(3) where n_vars = 2, should cause InvalidParameter
    let surd_config = SurdConfig::new(MaxOrder::Some(3), 0);
    let config = CausalDiscoveryConfig::Surd(surd_config);

    let discoverer = SurdCausalDiscovery;
    let result = discoverer.discover(p_raw, &config);

    assert!(result.is_err());
    if let Err(CausalDiscoveryError::TensorError(e)) = result {
        assert!(matches!(e, CausalTensorError::InvalidParameter(_)));
    } else {
        panic!(
            "Expected CausalDiscoveryError::TensorError(InvalidParameter), got {:?}",
            result
        );
    }
}
