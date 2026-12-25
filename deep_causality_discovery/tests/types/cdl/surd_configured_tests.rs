/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    CdlBuilder, CdlConfigBuilder, CdlError, CsvConfig, DataLoadingError, MaxOrder, Precision,
    SurdAnalyzeConfig,
};
use deep_causality_tempfile::NamedTempFile;
use std::io::Write;

fn write_csv(content: &str) -> NamedTempFile {
    let mut f = NamedTempFile::with_suffix(".csv").unwrap();
    f.write_all(content.as_bytes()).unwrap();
    f
}

fn surd_config(path: &str) -> deep_causality_discovery::SurdLoaderConfig<f64> {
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

#[test]
fn test_surd_load_input_loads_dataset() {
    let file = write_csv(
        "s1,s2,s3,target\n1.0,2.0,3.0,1.5\n2.0,4.1,6.0,3.6\n3.0,6.2,9.0,5.4\n4.0,8.1,12.0,7.6",
    );
    let config = surd_config(file.path().to_str().unwrap());

    let effect = CdlBuilder::build_surd(&config).surd_load_input();

    assert!(effect.inner.is_ok());
    let cdl = effect.inner.unwrap();
    assert_eq!(cdl.state.records_count, 4);
    assert_eq!(cdl.state.tensor.shape(), &[4, 4]);
}

#[test]
fn test_surd_load_input_parse_error_surfaces() {
    // Non-numeric field triggers a load error inside the pipeline.
    let file = write_csv("a,b\n1.0,oops\n");
    let config = CdlConfigBuilder::build_surd_config::<f64>()
        .with_path(file.path().to_str().unwrap())
        .with_target_index(1)
        .with_num_features(1)
        .with_num_bins(4)
        .with_max_order(MaxOrder::Max)
        .with_analyze(SurdAnalyzeConfig::new(0.01, 0.01, 0.01))
        .build()
        .expect("file exists");

    let effect = CdlBuilder::build_surd(&config).surd_load_input();
    assert!(matches!(
        effect.inner,
        Err(CdlError::ReadDataError(DataLoadingError::OsError(m))) if m.contains("data row 0, column 1")
    ));
}

#[test]
fn test_surd_load_input_leaves_out_columns_excluded_by_either_config() {
    let file = write_csv("a,b,c,d\n1,2,3,4\n5,6,7,8\n");
    let config = CdlConfigBuilder::build_surd_config::<f64>()
        .with_path(file.path().to_str().unwrap())
        .with_target_index(1)
        .with_num_features(1)
        .with_num_bins(4)
        .with_max_order(MaxOrder::Max)
        .with_analyze(SurdAnalyzeConfig::default())
        .with_exclude_indices(vec![2])
        .with_csv(CsvConfig::new(true, b',', 0, None, None, None, vec![0]))
        .build()
        .expect("file exists");
    let cdl = CdlBuilder::build_surd(&config)
        .surd_load_input()
        .inner
        .unwrap();
    assert_eq!(cdl.state.tensor.shape(), &[2, 2]);
    assert_eq!(cdl.state.tensor.as_slice(), &[2.0, 4.0, 6.0, 8.0]);
}

#[test]
fn test_surd_load_input_refuses_a_value_outside_the_precision() {
    let file = write_csv("a,b\nNaN,2\n1e300,4\n");
    fn load<T: Precision>(path: &str) -> Result<Vec<T>, CdlError> {
        let config = CdlConfigBuilder::build_surd_config::<T>()
            .with_path(path)
            .with_target_index(1)
            .with_num_features(1)
            .with_num_bins(4)
            .with_max_order(MaxOrder::Max)
            .with_analyze(SurdAnalyzeConfig::default())
            .build()?;
        let loaded = CdlBuilder::build_surd(&config).surd_load_input().inner?;
        Ok(loaded.state.tensor.into_vec())
    }
    let path = file.path().to_str().unwrap();
    let wide = load::<f64>(path).unwrap();
    assert!(wide[0].is_nan());
    assert_eq!(wide[1..], [2.0, 1e300, 4.0]);
    match load::<f32>(path) {
        Err(CdlError::ReadDataError(DataLoadingError::CsvError(m))) => {
            assert!(
                m.contains("data row 1, loaded column 0") && !m.contains("e300"),
                "{m}"
            )
        }
        other => panic!("expected a CsvError, got {other:?}"),
    }
}

#[test]
fn test_surd_load_input_names_the_loaded_columns() {
    let names = |content: &str| {
        let file = write_csv(content);
        let config = CdlConfigBuilder::build_surd_config::<f64>()
            .with_path(file.path().to_str().unwrap())
            .with_target_index(0)
            .with_num_features(1)
            .with_num_bins(2)
            .with_max_order(MaxOrder::Max)
            .with_analyze(SurdAnalyzeConfig::default())
            .with_exclude_indices(vec![1])
            .build()
            .expect("file exists");
        let loaded = CdlBuilder::build_surd(&config).surd_load_input().inner;
        loaded.unwrap().state.column_names
    };
    // The second column is excluded and the third has no name.
    assert_eq!(
        names("flow,speed, ,valve\n1,2,3,4\n"),
        ["flow", "column 2", "valve"]
    );
    // A file without rows has no columns.
    assert!(names("flow,speed\n").is_empty());
}
