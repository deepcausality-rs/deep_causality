/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::feature_selection::mrmr::MrmrError;
use deep_causality_algorithms::feature_selection::mrmr::mrmr_features_selector;
use deep_causality_tensor::CausalTensor;

#[test]
fn test_mrmr_features_selector_basic() {
    // Test case with some missing values (None)
    let data = vec![
        Some(1.0),
        Some(2.0),
        Some(3.0),
        Some(1.6),
        Some(2.0),
        Some(4.1),
        None,
        Some(3.5),
        Some(3.0),
        None,
        Some(9.0),
        Some(5.5),
        Some(4.0),
        Some(8.1),
        Some(12.0),
        Some(7.5),
    ];
    let tensor = CausalTensor::new(data, vec![4, 4]).unwrap();

    // Select 2 features, with the target variable in column 3.
    let result = mrmr_features_selector::<_, f64>(&tensor, 2, 3).unwrap();

    // Over the rows each pair of columns shares, F2 = 3 F0 exactly. F2 has the larger F (75625/3
    // over three rows against 38809/3 over four) and F0 follows with a redundancy of one.
    assert_eq!(result.features()[0], (2, 1.0));
    let (index, score) = result.features()[1];
    assert_eq!(index, 0);
    assert!((score - 38809.0 / 75625.0).abs() < 1e-9, "{score}");
}

#[test]
fn test_mrmr_features_selector_no_missing_values() {
    // Without missing values the result is that of the plain table.
    let data = vec![
        Some(1.0),
        Some(2.0),
        Some(3.0),
        Some(1.6),
        Some(2.0),
        Some(4.1),
        Some(6.0),
        Some(3.5),
        Some(3.0),
        Some(6.2),
        Some(9.0),
        Some(5.5),
        Some(4.0),
        Some(8.1),
        Some(12.0),
        Some(7.5),
    ];
    let tensor = CausalTensor::new(data, vec![4, 4]).unwrap();

    let plain: Vec<f64> = tensor.as_slice().iter().copied().flatten().collect();
    let plain = CausalTensor::new(plain, vec![4, 4]).unwrap();

    assert_eq!(
        mrmr_features_selector::<_, f64>(&tensor, 2, 3).unwrap(),
        mrmr_features_selector::<_, f64>(&plain, 2, 3).unwrap()
    );
}

#[test]
fn test_mrmr_features_selector_all_missing_in_column() {
    // Test case where a column is entirely missing
    let data = vec![
        Some(1.0),
        Some(2.0),
        None,
        Some(1.6),
        Some(2.0),
        Some(4.1),
        None,
        Some(3.5),
        Some(3.0),
        Some(6.2),
        None,
        Some(5.5),
        Some(4.0),
        Some(8.1),
        None,
        Some(7.5),
    ];
    let tensor = CausalTensor::new(data, vec![4, 4]).unwrap();

    // Feature 2 (index 2) is all None, so it shares no row with the target.
    let result = mrmr_features_selector::<_, f64>(&tensor, 2, 3);
    assert!(matches!(result, Err(MrmrError::SampleTooSmall(2))));
}

#[test]
fn test_mrmr_features_selector_invalid_input() {
    let data = vec![Some(1.0), Some(2.0), Some(3.0)];
    let tensor = CausalTensor::new(data, vec![3]).unwrap(); // 1D tensor

    let result = mrmr_features_selector::<_, f64>(&tensor, 1, 0);
    assert!(matches!(result, Err(MrmrError::InvalidInput(_))));
}

#[test]
fn test_mrmr_features_selector_sample_too_small() {
    let data = vec![
        Some(1.0),
        Some(2.0),
        Some(3.0),
        Some(1.6),
        Some(2.0),
        Some(4.1),
        Some(6.0),
        Some(3.5),
    ];
    let tensor = CausalTensor::new(data, vec![2, 4]).unwrap(); // 2 rows, requires 3

    let result = mrmr_features_selector::<_, f64>(&tensor, 1, 3);
    assert!(matches!(result, Err(MrmrError::SampleTooSmall(3))));
}

#[test]
fn test_mrmr_features_selector_mrmr_score_nan_zero_redundancy_zero_relevance() {
    // Feature 0: constant (0 relevance to target, 0 redundancy with selected)
    // Feature 1: target (selected first)
    // Feature 2: some values
    let data = vec![
        Some(1.0),
        Some(10.0),
        Some(1.0),
        Some(1.0),
        Some(20.0),
        Some(2.0),
        Some(1.0),
        Some(30.0),
        Some(3.0),
        Some(1.0),
        Some(40.0),
        Some(4.0),
    ];
    let tensor = CausalTensor::new(data, vec![4, 3]).unwrap();

    // Select 2 features, target_col=1
    // First feature selected will be feature 2 (highest relevance to target 1)
    // Then, when considering feature 0, its relevance to target 1 is 0 (constant column).
    // Its redundancy with feature 2 will also be 0 (constant vs increasing).
    // This should lead to 0/0 = NaN mRMR score.
    let result = mrmr_features_selector::<_, f64>(&tensor, 2, 1);
    assert!(matches!(result, Err(MrmrError::FeatureScoreError(_))));
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("mRMR score for feature 0 is NaN")
    );
}

#[test]
fn test_mrmr_features_selector_mrmr_score_infinite_zero_redundancy_positive_relevance() {
    // Feature 0 is selected first. Feature 1 is orthogonal to it and still correlated with the
    // target 2, so its relevance is divided by zero. The last row is dropped for its `None`.
    let data = vec![
        Some(1.0),
        Some(1.0),
        Some(3.0),
        Some(1.0),
        Some(-1.0),
        Some(1.0),
        Some(-1.0),
        Some(1.0),
        Some(-1.0),
        Some(-1.0),
        Some(-1.0),
        Some(-3.0),
        None,
        None,
        Some(50.0),
    ];
    let tensor = CausalTensor::new(data, vec![5, 3]).unwrap();

    let result = mrmr_features_selector::<_, f64>(&tensor, 2, 2);
    match result {
        Err(MrmrError::FeatureScoreError(message)) => {
            assert!(
                message.contains("mRMR score for feature 1 is infinite"),
                "{message}"
            );
        }
        other => panic!("expected FeatureScoreError, got {other:?}"),
    }
}
