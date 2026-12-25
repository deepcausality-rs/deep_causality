/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    BinningStrategy, ColumnSelector, DataDiscretizer, DataPreprocessor, PreprocessConfig,
    PreprocessError,
};

use deep_causality_tensor::{CausalTensor, Tensor};

#[test]
fn test_data_discretizer_2d_tensor_check() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap(); // 1D tensor
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 2, ColumnSelector::All);

    let result = discretizer.process(tensor, &config);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        PreprocessError::BinningError("Tensor must be 2-dimensional".to_string())
    );
}

#[test]
fn test_data_discretizer_by_name_not_implemented() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let config = PreprocessConfig::new(
        BinningStrategy::EqualWidth,
        2,
        ColumnSelector::ByName(vec!["col1".to_string()]),
    );

    let result = discretizer.process(tensor, &config);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        PreprocessError::ConfigError("ByName column selection is not yet implemented".to_string())
    );
}

#[test]
fn test_data_discretizer_invalid_column_index() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap(); // 2 columns
    let config = PreprocessConfig::new(
        BinningStrategy::EqualWidth,
        2,
        ColumnSelector::ByIndex(vec![0, 2]), // Column index 2 is out of bounds
    );

    let result = discretizer.process(tensor, &config);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        PreprocessError::InvalidColumnIdentifier(
            "Column index 2 is out of bounds for tensor with 2 columns".to_string()
        )
    );
}

#[test]
fn test_data_discretizer_equal_width_strategy_all_columns() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(
        vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
        vec![5, 2],
    )
    .unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 2, ColumnSelector::All);

    let result = discretizer.process(tensor, &config).unwrap();
    let expected = CausalTensor::new(
        vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        vec![5, 2],
    )
    .unwrap();
    assert_eq!(result.as_slice(), expected.as_slice());
}

#[test]
fn test_data_discretizer_equal_width_strategy_by_index() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(
        vec![1.0, 10.0, 2.0, 9.0, 3.0, 8.0, 4.0, 7.0, 5.0, 6.0],
        vec![5, 2],
    )
    .unwrap();
    let config = PreprocessConfig::new(
        BinningStrategy::EqualWidth,
        2,
        ColumnSelector::ByIndex(vec![0]), // Only discretize the first column
    );

    let result = discretizer.process(tensor, &config).unwrap();
    let expected = CausalTensor::new(
        vec![0.0, 10.0, 0.0, 9.0, 1.0, 8.0, 1.0, 7.0, 1.0, 6.0],
        vec![5, 2],
    )
    .unwrap();
    assert_eq!(result.as_slice(), expected.as_slice());
}

#[test]
fn test_data_discretizer_equal_width_strategy_single_value_column() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![5.0, 5.0, 5.0, 5.0], vec![2, 2]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 2, ColumnSelector::All);

    let result = discretizer.process(tensor, &config).unwrap();
    let expected = CausalTensor::new(vec![0.0, 0.0, 0.0, 0.0], vec![2, 2]).unwrap();
    assert_eq!(result.as_slice(), expected.as_slice());
}

#[test]
fn test_data_discretizer_equal_width_strategy_less_than_two_bins() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 1, ColumnSelector::All); // Less than 2 bins

    let result = discretizer.process(tensor, &config);
    // The variant is the contract; the wording now comes from `deep_causality_stats`, so pinning
    // the exact string would assert which crate phrased the refusal rather than what it refuses.
    assert!(
        matches!(result, Err(PreprocessError::ConfigError(_))),
        "a bin count below two is a configuration error, got {result:?}"
    );
}

#[test]
fn test_data_discretizer_equal_frequency_strategy_all_columns() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(
        vec![1.0, 10.0, 2.0, 9.0, 3.0, 8.0, 4.0, 7.0, 5.0, 6.0],
        vec![5, 2],
    )
    .unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualFrequency, 2, ColumnSelector::All);

    let result = discretizer.process(tensor, &config).unwrap();
    // Expected values for equal frequency binning (2 bins)
    // Column 0: [1.0, 2.0, 3.0, 4.0, 5.0] -> [0.0, 0.0, 1.0, 1.0, 1.0] (approx)
    // Column 1: [10.0, 9.0, 8.0, 7.0, 6.0] -> [1.0, 1.0, 0.0, 0.0, 0.0] (approx)
    let expected = CausalTensor::new(
        vec![0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0],
        vec![5, 2],
    )
    .unwrap();
    assert_eq!(result.as_slice(), expected.as_slice());
}

#[test]
fn test_data_discretizer_equal_frequency_strategy_by_index() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(
        vec![1.0, 10.0, 2.0, 9.0, 3.0, 8.0, 4.0, 7.0, 5.0, 6.0],
        vec![5, 2],
    )
    .unwrap();
    let config = PreprocessConfig::new(
        BinningStrategy::EqualFrequency,
        2,
        ColumnSelector::ByIndex(vec![1]), // Only discretize the second column
    );

    let result = discretizer.process(tensor, &config).unwrap();
    // Column 0 remains unchanged: [1.0, 2.0, 3.0, 4.0, 5.0]
    // Column 1: [10.0, 9.0, 8.0, 7.0, 6.0] -> [1.0, 1.0, 0.0, 0.0, 0.0] (approx)
    let expected = CausalTensor::new(
        vec![1.0, 1.0, 2.0, 1.0, 3.0, 0.0, 4.0, 0.0, 5.0, 0.0],
        vec![5, 2],
    )
    .unwrap();
    assert_eq!(result.as_slice(), expected.as_slice());
}

#[test]
fn test_data_discretizer_equal_frequency_strategy_empty_data() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(Vec::<f64>::new(), vec![0, 0]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualFrequency, 2, ColumnSelector::All);

    let result = discretizer.process(tensor, &config).unwrap();
    let expected = CausalTensor::new(Vec::<f64>::new(), vec![0, 0]).unwrap();
    assert_eq!(result.as_slice(), expected.as_slice());
}

#[test]
fn test_data_discretizer_equal_frequency_strategy_less_than_two_bins() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualFrequency, 1, ColumnSelector::All); // Less than 2 bins

    let result = discretizer.process(tensor, &config);
    // The variant is the contract; the wording now comes from `deep_causality_stats`, so pinning
    // the exact string would assert which crate phrased the refusal rather than what it refuses.
    assert!(
        matches!(result, Err(PreprocessError::ConfigError(_))),
        "a bin count below two is a configuration error, got {result:?}"
    );
}

#[test]
fn test_data_discretizer_equal_width_more_bins_than_observations() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3, 1]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 5, ColumnSelector::All);

    // The refusal is shared with equal frequency, and it reaches the equal-width path too. Only
    // the equal-frequency side of it carried a test, so the equal-width side read as untested
    // rather than as decided.
    let result = discretizer.process(tensor, &config);
    assert!(
        matches!(result, Err(PreprocessError::ConfigError(_))),
        "more bins than observations is a configuration error, got {result:?}"
    );
}

#[test]
fn test_data_discretizer_equal_width_value_just_below_an_edge_stays_under_it() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![0.0, 0.7, 2.1], vec![3, 1]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 3, ColumnSelector::All);

    // `0.7` is written as the first edge of three bins over `[0, 2.1]`, but the double nearest to
    // it lies just below that edge:
    //
    //   fl(0.7) = 3152519739159347 / 2^52,  fl(2.1) = 4728779608739021 / 2^51
    //   3 · fl(0.7) = 9457559217478041 / 2^52  <  9457559217478042 / 2^52 = fl(2.1)
    //
    // The quotient `fl(0.7) / fl(2.1)` times three rounds up to 1.0, so its floor alone would
    // answer bin 1. The observation belongs in bin 0.
    let result = discretizer.process(tensor, &config).unwrap();
    assert_eq!(result.as_slice(), &[0.0, 0.0, 2.0]);
}

#[test]
fn test_data_discretizer_equal_width_range_below_epsilon_is_not_a_constant_column() {
    let discretizer = DataDiscretizer;
    let tensor = CausalTensor::new(vec![0.0, 1e-17], vec![2, 1]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 2, ColumnSelector::All);

    // The column is not constant, so the two observations occupy different bins: the minimum
    // opens bin 0 and the maximum closes the last one, which holds for any strictly increasing
    // pair regardless of how small the range is. The replaced implementation collapsed a range
    // below `f64::EPSILON` to a single bin, so it answered `[0, 0]` here.
    let result = discretizer.process(tensor, &config).unwrap();
    assert_eq!(result.as_slice(), &[0.0, 1.0]);
}

/// The transpose of a `2 x 3` matrix: a strided view whose buffer is not in row-major order.
fn transposed(data: [f64; 6]) -> CausalTensor<f64> {
    CausalTensor::new(data.to_vec(), vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap()
}

#[test]
fn test_data_discretizer_reads_a_permuted_view_by_its_axes() {
    // Rows (0, 9), (1, 8), (4, 0); the untouched column must survive as well.
    let tensor = transposed([0.0, 1.0, 4.0, 9.0, 8.0, 0.0]);
    let config = PreprocessConfig::new(
        BinningStrategy::EqualWidth,
        2,
        ColumnSelector::ByIndex(vec![0]),
    );
    let result = DataDiscretizer.process(tensor, &config).unwrap();
    assert_eq!(result.shape(), &[3, 2]);
    assert_eq!(result.as_slice(), &[0.0, 9.0, 0.0, 8.0, 1.0, 0.0]);
}

#[test]
fn test_data_discretizer_bin_edges() {
    // Four bins over [0, 8] have the edges 2, 4 and 6: an edge opens the bin above it, and the
    // maximum belongs to the last bin.
    let column = [0.0_f32, 1.9, 2.0, 3.9, 4.0, 6.0, 7.9, 8.0];
    let tensor = CausalTensor::new(column.to_vec(), vec![8, 1]).unwrap();
    let config = PreprocessConfig::new(BinningStrategy::EqualWidth, 4, ColumnSelector::All);
    let result = DataDiscretizer.process(tensor, &config).unwrap();
    assert_eq!(result.as_slice(), &[0.0, 0.0, 1.0, 1.0, 2.0, 3.0, 3.0, 3.0]);
}

#[test]
fn test_data_discretizer_refuses_non_finite_values() {
    for strategy in [BinningStrategy::EqualWidth, BinningStrategy::EqualFrequency] {
        for bad in [f64::NAN, f64::INFINITY] {
            let tensor = CausalTensor::new(vec![1.0, bad, 3.0], vec![3, 1]).unwrap();
            let config = PreprocessConfig::new(strategy.clone(), 2, ColumnSelector::All);
            let result = DataDiscretizer.process(tensor, &config);
            assert!(matches!(result, Err(PreprocessError::BinningError(_))));
        }
    }
}
