/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, CausalMultiVectorError, Metric};

#[test]
fn test_new_valid() {
    let m = Metric::Euclidean(2); // dim 2 -> size 4
    let data = vec![1.0, 2.0, 3.0, 4.0];
    let mv = CausalMultiVector::new(data.clone(), m).unwrap();
    assert_eq!(mv.data(), &data);
    assert_eq!(mv.metric(), m);
}

#[test]
fn test_new_invalid_length() {
    let m = Metric::Euclidean(2); // dim 2 -> size 4
    for len in [0, 3, 5] {
        assert_eq!(
            CausalMultiVector::new(vec![1.0; len], m).unwrap_err(),
            CausalMultiVectorError::data_length_mismatch(4, len)
        );
    }
}

/// `2^dim` coefficients are not addressable from the pointer width on; no data length fits.
#[test]
fn test_new_rejects_a_dimension_beyond_the_pointer_width() {
    let bits = usize::BITS as usize;
    for dim in [bits, bits + 1, 2 * bits] {
        assert_eq!(
            CausalMultiVector::new(vec![1.0], Metric::Euclidean(dim)).unwrap_err(),
            CausalMultiVectorError::dimension_mismatch(bits - 1, dim)
        );
    }
    assert_eq!(
        CausalMultiVector::new(vec![1.0], Metric::Euclidean(bits - 1)).unwrap_err(),
        CausalMultiVectorError::data_length_mismatch(1 << (bits - 1), 1)
    );
}

#[test]
fn test_scalar_constructor() {
    let m = Metric::Euclidean(2);
    let mv = CausalMultiVector::scalar(5.0, m);
    assert_eq!(mv.data(), &[5.0, 0.0, 0.0, 0.0]);
}

#[test]
fn test_pseudoscalar() {
    let m = Metric::Euclidean(2);
    let mv: CausalMultiVector<f64> = CausalMultiVector::pseudoscalar(m);
    assert_eq!(mv.data(), &[0.0, 0.0, 0.0, 1.0]); // Index 3 is e1^e2 (11 binary)
}

#[test]
fn test_get() {
    let m = Metric::Euclidean(2);
    let mv: CausalMultiVector<f64> = CausalMultiVector::pseudoscalar(m);
    assert_eq!(mv.get(3), Some(&1.0)); // Index 3 is e1^e2 (11 binary)
    assert_eq!(mv.get(0), Some(&0.0));
    assert_eq!(mv.get(4), None);
}

#[test]
fn test_data_getter() {
    let metric = Metric::Euclidean(2);
    let data = vec![1.0, 2.0, 3.0, 4.0];
    let mv = CausalMultiVector::new(data.clone(), metric).unwrap();

    assert_eq!(mv.data(), &data);
}

#[test]
fn test_metric_getter() {
    let metric = Metric::Euclidean(3);
    let data = vec![1.0; 8];
    let mv = CausalMultiVector::new(data, metric).unwrap();

    assert_eq!(mv.metric(), metric);
}
