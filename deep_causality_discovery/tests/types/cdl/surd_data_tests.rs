/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    BinningStrategy, CDL, CdlBuilder, CdlConfigBuilder, CdlError, ColumnSelector, DataCleaner,
    DataCleaningError, DataDiscretizer, MaxOrder, OptionNoneDataCleaner, PreprocessConfig,
    SurdAnalyzeConfig, SurdData,
};
use deep_causality_tempfile::NamedTempFile;
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};
use std::io::Write;

/// A `DataCleaner` that always fails, to drive the `clean_data` error branch.
struct FailingCleaner;
impl DataCleaner<f64> for FailingCleaner {
    fn process(
        &self,
        _tensor: CausalTensor<f64>,
    ) -> Result<CausalTensor<Option<f64>>, DataCleaningError> {
        Err(DataCleaningError::TensorError(
            CausalTensorError::DimensionMismatch,
        ))
    }
}

fn write_csv(content: &str) -> NamedTempFile {
    let mut f = NamedTempFile::with_suffix(".csv").unwrap();
    f.write_all(content.as_bytes()).unwrap();
    f
}

fn config(path: &str) -> deep_causality_discovery::SurdLoaderConfig<f64> {
    CdlConfigBuilder::build_surd_config::<f64>()
        .with_path(path)
        .with_target_index(3)
        .with_num_features(3)
        .with_num_bins(4)
        .with_max_order(MaxOrder::Max)
        .with_analyze(SurdAnalyzeConfig::new(0.01, 0.01, 0.01))
        .build()
        .expect("file exists")
}

const DATA: &str =
    "s1,s2,s3,target\n1.0,2.0,3.0,1.5\n2.0,4.1,6.0,3.6\n3.0,6.2,9.0,5.4\n4.0,8.1,12.0,7.6";

#[test]
fn test_clean_data() {
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .clean_data(OptionNoneDataCleaner);
    assert!(effect.inner.is_ok());
    let cdl = effect.inner.unwrap();
    assert_eq!(cdl.state.records_count, 4);
    assert_eq!(cdl.state.tensor.shape(), &[4, 4]);
}

#[test]
fn test_filter_cohort_keeps_matching_rows() {
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .filter_cohort(|row| row[0] >= 2.0); // keeps rows with s1 >= 2.0 (3 of 4)
    assert!(effect.inner.is_ok());
    let cdl = effect.inner.unwrap();
    assert_eq!(cdl.state.records_count, 3);
    assert_eq!(cdl.state.tensor.shape(), &[3, 4]);
    assert_eq!(
        cdl.state.tensor.as_slice(),
        &[2.0, 4.1, 6.0, 3.6, 3.0, 6.2, 9.0, 5.4, 4.0, 8.1, 12.0, 7.6]
    );
}

#[test]
fn test_filter_cohort_reads_a_permuted_view_by_its_axes() {
    let file = write_csv(DATA);
    // Rows (1, 4), (2, 5), (3, 6) as a view on a `2 x 3` buffer.
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    let cdl = CDL {
        state: SurdData {
            column_names: Vec::new(),
            tensor,
            records_count: 3,
            config: config(file.path().to_str().unwrap()),
        },
    };
    let kept = cdl.filter_cohort(|row| row[1] != 5.0).inner.unwrap();
    assert_eq!(kept.state.tensor.as_slice(), &[1.0, 4.0, 3.0, 6.0]);
}

#[test]
fn test_preprocess_discretizes() {
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let pp = PreprocessConfig::new(BinningStrategy::EqualWidth, 2, ColumnSelector::All);
    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .preprocess(DataDiscretizer, &pp);
    assert!(effect.inner.is_ok());
    let cdl = effect.inner.unwrap();
    assert_eq!(cdl.state.tensor.shape(), &[4, 4]);
    // The midpoints are 2.5, 5.05, 7.5 and 4.55, so each column splits after its second row.
    let bins: Vec<f64> = [0.0, 0.0, 1.0, 1.0].iter().flat_map(|&b| [b; 4]).collect();
    assert_eq!(cdl.state.tensor.as_slice(), bins);
    assert_eq!(cdl.state.records_count, 4);
}

#[test]
fn test_preprocess_invalid_column_errors() {
    // A column index that does not exist surfaces as a CdlError::PreprocessError
    // (covers the preprocess error branch).
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let pp = PreprocessConfig::new(
        BinningStrategy::EqualWidth,
        2,
        ColumnSelector::ByIndex(vec![99]),
    );
    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .preprocess(DataDiscretizer, &pp);
    assert!(matches!(effect.inner, Err(CdlError::PreprocessError(_))));
}

#[test]
fn test_clean_data_surfaces_a_cleaner_error() {
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .clean_data(FailingCleaner);
    assert!(matches!(
        effect.inner,
        Err(CdlError::CleanDataError(DataCleaningError::TensorError(
            CausalTensorError::DimensionMismatch
        )))
    ));
}

#[test]
fn test_filter_cohort_rejects_a_non_2d_tensor() {
    // `filter_cohort` is only defined for a 2-D matrix; a rank-1 tensor must error rather than
    // panic on the `shape[1]` index.
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let tensor = CausalTensor::new(vec![1.0_f64, 2.0, 3.0], vec![3]).unwrap(); // rank 1
    let cdl = CDL {
        state: SurdData {
            column_names: Vec::new(),
            tensor,
            records_count: 3,
            config: cfg,
        },
    };
    let effect = cdl.filter_cohort(|_row| true);
    assert!(matches!(
        effect.inner,
        Err(CdlError::CausalDiscoveryError(_))
    ));
}

#[test]
fn test_filter_cohort_keeping_no_rows_yields_an_empty_dataset() {
    let file = write_csv(DATA);
    let cfg = config(file.path().to_str().unwrap());
    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .filter_cohort(|_row| false); // keep nothing
    assert!(effect.inner.is_ok());
    assert_eq!(effect.inner.unwrap().state.records_count, 0);
}

#[test]
fn test_feature_select_numbers_columns_without_a_name() {
    let file = write_csv(DATA);
    let effect = CdlBuilder::build_surd(&config(file.path().to_str().unwrap()))
        .surd_load_input()
        .clean_data(OptionNoneDataCleaner);
    let mut cdl = effect.inner.unwrap();
    cdl.state.column_names.clear();
    let mut variables = cdl.feature_select().inner.unwrap().state.variables;
    assert_eq!(variables[0], "column 3");
    // The order of the features is that of the selection.
    variables.sort();
    assert_eq!(variables, ["column 0", "column 1", "column 2", "column 3"]);
}
