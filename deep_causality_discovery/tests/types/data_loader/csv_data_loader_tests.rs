/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    CsvConfig, CsvDataLoader, DataLoader, DataLoaderConfig, DataLoadingError,
};
use deep_causality_tempfile::NamedTempFile;
use deep_causality_tensor::CausalTensor;
use std::io::Write;

fn create_temp_csv(content: &str) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(content.as_bytes()).unwrap();
    file
}

#[test]
fn test_csv_data_loader_load_success_no_headers() {
    let csv_content = "1.0,2.0\n3.0,4.0\n5.0,6.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(false, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config).unwrap();
    let expected = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![3, 2]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

#[test]
fn test_csv_data_loader_load_success_with_headers() {
    let csv_content = "col1,col2\n1.0,2.0\n3.0,4.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(true, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config).unwrap();
    let expected = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

#[test]
fn test_csv_data_loader_load_success_with_delimiter() {
    let csv_content = "1.0;2.0\n3.0;4.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(false, b';', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config).unwrap();
    let expected = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

#[test]
fn test_csv_data_loader_load_success_with_skip_rows() {
    let csv_content = "header1,header2\nskip_this_row\n1.0,2.0\n3.0,4.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(true, b',', 1, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config).unwrap();
    let expected = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

#[test]
fn test_csv_data_loader_load_error_file_not_found() {
    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(false, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load("non_existent_file.csv", &config);
    assert!(result.is_err());
    if let Err(DataLoadingError::FileNotFound(path)) = result {
        assert_eq!(path, "non_existent_file.csv");
    } else {
        panic!("Expected FileNotFoundError, got {:?}", result);
    }
}

#[test]
fn test_csv_data_loader_load_error_invalid_data_format() {
    let csv_content = "1.0,abc\n3.0,4.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(false, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config);
    assert!(result.is_err());
    if let Err(DataLoadingError::OsError(e)) = result {
        assert!(e.contains("invalid float literal"));
    } else {
        panic!("Expected OsError with parse error, got {:?}", result);
    }
}

#[test]
fn test_csv_data_loader_load_error_invalid_config_type() {
    let csv_content = "1.0,2.0\n3.0,4.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    // Provide a ParquetConfig instead of CsvConfig
    let parquet_config =
        deep_causality_discovery::ParquetConfig::new(None, 1024, None, None, vec![]);
    let config = DataLoaderConfig::Parquet(parquet_config);

    let result = loader.load(path, &config);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        DataLoadingError::OsError("Invalid config type for CsvDataLoader".to_string())
    );
}

#[test]
fn test_csv_data_loader_load_empty_file() {
    let csv_content = "";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(false, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config).unwrap();
    let expected = CausalTensor::new(Vec::<f64>::new(), vec![0, 0]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

#[test]
fn test_csv_data_loader_load_single_row_single_column() {
    let csv_content = "10.0";
    let temp_file = create_temp_csv(csv_content);
    let path = temp_file.path().to_str().unwrap();

    let loader = CsvDataLoader;
    let csv_config = CsvConfig::new(false, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(path, &config).unwrap();
    let expected = CausalTensor::new(vec![10.0], vec![1, 1]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

fn load(content: &str, config: CsvConfig) -> Result<CausalTensor<f64>, DataLoadingError> {
    let file = create_temp_csv(content);
    CsvDataLoader.load(
        file.path().to_str().unwrap(),
        &DataLoaderConfig::Csv(config),
    )
}

fn names(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|n| n.to_string()).collect())
}

fn assert_csv_error(result: Result<CausalTensor<f64>, DataLoadingError>, part: &str) {
    match result {
        Err(DataLoadingError::CsvError(m)) => assert!(m.contains(part), "{m}"),
        other => panic!("expected a CsvError with '{part}', got {other:?}"),
    }
}

const TABLE: &str = "a,b,c,d\n1,2,3,4\n5,6,7,8\n9,10,11,12";

#[test]
fn test_csv_selects_columns_by_name_in_file_order() {
    let config = CsvConfig::new(true, b',', 0, names(&["d", "b"]), None, None, vec![]);
    let loaded = load(TABLE, config).unwrap();
    assert_eq!(loaded.shape(), &[3, 2]);
    assert_eq!(loaded.as_slice(), &[2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
}

#[test]
fn test_csv_exclusion_counts_file_columns_and_wins_over_selection() {
    let config = CsvConfig::new(true, b',', 1, names(&["d", "b", "a"]), None, None, vec![0]);
    let loaded = load(TABLE, config).unwrap();
    assert_eq!(loaded.shape(), &[2, 2]);
    assert_eq!(loaded.as_slice(), &[6.0, 8.0, 10.0, 12.0]);
}

#[test]
fn test_csv_refuses_a_column_filter_the_file_cannot_satisfy() {
    let filter = |header, columns, excluded| {
        let config = CsvConfig::new(header, b',', 0, columns, None, None, excluded);
        load(TABLE, config)
    };
    assert_csv_error(filter(true, None, vec![4]), "index 4 is out of range for 4");
    assert_csv_error(filter(true, names(&["a", "x"]), vec![]), "named 'x'");
    assert_csv_error(filter(true, None, vec![0, 1, 2, 3]), "no column remains");
    assert_csv_error(filter(true, names(&[]), vec![]), "no column remains");
    assert_csv_error(filter(false, names(&["a"]), vec![]), "needs a header row");
    // The same without any row to load.
    let config = CsvConfig::new(false, b',', 0, names(&["a"]), None, None, vec![0]);
    assert_csv_error(load("", config), "needs a header row");
}

#[test]
fn test_csv_refuses_rows_of_unequal_length() {
    for (header, content) in [
        (true, "a,b\n1,2\n3"),
        (true, "a,b\n1,2\n3,4,5"),
        (false, "1,2\n3,4,5"),
        // The header sets the length, not the first data row.
        (true, "a,b\n1,2,3\n4,5,6"),
    ] {
        let config = CsvConfig::new(header, b',', 0, None, None, None, vec![]);
        assert_csv_error(load(content, config), "fields, expected 2");
    }
}

#[test]
fn test_csv_skipped_rows_may_have_any_length() {
    let config = CsvConfig::new(false, b',', 2, None, None, None, vec![]);
    let loaded = load("recorded 2026\nunits: m;s,kg,K\n1,2\n3,4", config).unwrap();
    assert_eq!(loaded.shape(), &[2, 2]);
    assert_eq!(loaded.as_slice(), &[1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn test_csv_header_in_another_encoding_loads() {
    // The first name is "t °C" in Latin-1, which is not valid UTF-8.
    let mut file = NamedTempFile::with_suffix(".csv").unwrap();
    file.write_all(b"t \xb0C,b\n1,2\n3,4\n").unwrap();
    let load = |columns| {
        let config = CsvConfig::new(true, b',', 0, columns, None, None, vec![]);
        CsvDataLoader
            .load(
                file.path().to_str().unwrap(),
                &DataLoaderConfig::Csv(config),
            )
            .unwrap()
    };
    assert_eq!(load(None).as_slice(), &[1.0, 2.0, 3.0, 4.0]);
    assert_eq!(load(names(&["b"])).as_slice(), &[2.0, 4.0]);
}

#[test]
fn test_csv_header_without_rows_is_an_empty_table() {
    let loaded = load("a,b\n", CsvConfig::default()).unwrap();
    assert_eq!(loaded.shape(), &[0, 0]);
    // The column filter is checked although there is no row to apply it to.
    let config = CsvConfig::new(true, b',', 0, None, None, None, vec![2]);
    assert_csv_error(load("a,b\n", config), "index 2 is out of range for 2");
}

#[test]
fn test_csv_missing_values() {
    let loaded = load("a,b\n1,NaN\n2,3", CsvConfig::default()).unwrap();
    assert!(loaded.as_slice()[1].is_nan());
    // An empty field is not a number. The message locates a bad field and does not repeat it.
    match load("a,b\n1,secret\n", CsvConfig::default()) {
        Err(DataLoadingError::OsError(m)) => {
            assert!(
                m.contains("data row 0, column 1") && !m.contains("secret"),
                "{m}"
            )
        }
        other => panic!("expected an OsError, got {other:?}"),
    }
    match load("a,b\n1,2\n3,", CsvConfig::default()) {
        Err(DataLoadingError::OsError(m)) => assert!(m.contains("data row 1, column 1"), "{m}"),
        other => panic!("expected an OsError, got {other:?}"),
    }
}
