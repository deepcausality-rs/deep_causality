/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    DataLoader, DataLoaderConfig, DataLoadingError, ParquetConfig, ParquetDataLoader,
};
use deep_causality_tempfile::NamedTempFile;
use std::fs;
use std::path::Path;

use deep_causality_tensor::CausalTensor;
use parquet::basic::{ConvertedType, Type as PhysicalType};
use parquet::column::writer::ColumnWriter;
use parquet::data_type::ByteArray;
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::record::Field;
use parquet::schema::types::Type as SchemaType;
use std::sync::Arc;

// Helper function to create a test Parquet file
fn create_test_parquet_file(
    file_path: &Path,
    schema: Arc<SchemaType>,
    data: Vec<Vec<Field>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let props = Arc::new(WriterProperties::builder().build());
    let file = fs::File::create(file_path)?;
    let mut writer = SerializedFileWriter::new(file, schema.clone(), props)?;

    if data.is_empty() {
        writer.close()?;
        return Ok(());
    }

    let mut row_group_writer = writer.next_row_group()?;

    for (col_idx, column_schema) in schema.get_fields().iter().enumerate() {
        let mut column_writer = row_group_writer.next_column()?.unwrap();
        match column_writer.untyped() {
            ColumnWriter::BoolColumnWriter(typed_writer) => {
                let mut bool_data = Vec::new();
                for row in &data {
                    if let Field::Bool(b) = row[col_idx] {
                        bool_data.push(b);
                    }
                }
                let def_levels = vec![1i16; bool_data.len()];
                typed_writer.write_batch(&bool_data, Some(&def_levels), None)?;
            }
            ColumnWriter::Int32ColumnWriter(typed_writer) => {
                let mut int_data = Vec::new();
                for row in &data {
                    match row[col_idx] {
                        Field::Int(i) => int_data.push(i),
                        Field::Byte(b) => int_data.push(b as i32),
                        Field::Short(s) => int_data.push(s as i32),
                        Field::UByte(ub) => int_data.push(ub as i32),
                        Field::UShort(us) => int_data.push(us as i32),
                        Field::UInt(ui) => int_data.push(ui as i32),
                        _ => {
                            return Err(format!(
                                "Unexpected Field type for INT32 column: {:?}",
                                row[col_idx]
                            )
                            .into());
                        }
                    }
                }
                let def_levels = vec![1i16; int_data.len()];
                typed_writer.write_batch(&int_data, Some(&def_levels), None)?;
            }
            ColumnWriter::Int64ColumnWriter(typed_writer) => {
                let mut long_data = Vec::new();
                for row in &data {
                    match row[col_idx] {
                        Field::Long(l) => long_data.push(l),
                        Field::ULong(ul) => long_data.push(ul as i64),
                        _ => return Err("Unexpected Field type for INT64 column".into()),
                    }
                }
                let def_levels = vec![1i16; long_data.len()];
                typed_writer.write_batch(&long_data, Some(&def_levels), None)?;
            }
            ColumnWriter::FloatColumnWriter(typed_writer) => {
                let mut float_data = Vec::new();
                for row in &data {
                    if let Field::Float(f) = row[col_idx] {
                        float_data.push(f);
                    }
                }
                let def_levels = vec![1i16; float_data.len()];
                typed_writer.write_batch(&float_data, Some(&def_levels), None)?;
            }
            ColumnWriter::DoubleColumnWriter(typed_writer) => {
                let mut double_data = Vec::new();
                for row in &data {
                    if let Field::Double(d) = row[col_idx] {
                        double_data.push(d);
                    }
                }
                // A definition level of zero marks a null.
                let def_levels: Vec<i16> = data
                    .iter()
                    .map(|row| i16::from(!matches!(row[col_idx], Field::Null)))
                    .collect();
                typed_writer.write_batch(&double_data, Some(&def_levels), None)?;
            }
            ColumnWriter::ByteArrayColumnWriter(typed_writer) => {
                let mut byte_array_data = Vec::new();
                for row in &data {
                    if let Field::Bytes(b) = &row[col_idx] {
                        byte_array_data.push(b.clone());
                    }
                }
                let def_levels = vec![1i16; byte_array_data.len()];
                typed_writer.write_batch(&byte_array_data, Some(&def_levels), None)?;
            }
            _ => {
                return Err(format!(
                    "Unsupported column writer type for test: {:?}",
                    column_schema.get_physical_type()
                )
                .into());
            }
        }
        column_writer.close()?;
    }

    row_group_writer.close()?;
    writer.close()?;
    Ok(())
}

#[test]
fn test_parquet_data_loader_load_error_file_not_found() {
    let loader = ParquetDataLoader;
    let parquet_config = ParquetConfig::new(None, 1024, None, None, vec![]);
    let config = DataLoaderConfig::Parquet(parquet_config);

    let result = loader.load("non_existent_file.parquet", &config);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        DataLoadingError::FileNotFound("non_existent_file.parquet".to_string())
    );
}

#[test]
fn test_parquet_data_loader_load_error_invalid_config_type() {
    let temp_file = NamedTempFile::new().unwrap();
    let file_path = temp_file.path().to_str().unwrap();
    fs::write(file_path, "dummy content").unwrap();

    let loader = ParquetDataLoader;
    let csv_config =
        deep_causality_discovery::CsvConfig::new(false, b',', 0, None, None, None, vec![]);
    let config = DataLoaderConfig::Csv(csv_config);

    let result = loader.load(file_path, &config);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        DataLoadingError::OsError("Invalid config type for ParquetDataLoader".to_string())
    );
}

#[test]
fn test_parquet_data_loader_load_success_various_types() {
    let temp_file = NamedTempFile::new().unwrap();
    let file_path = temp_file.path().to_path_buf();

    let schema = Arc::new(
        SchemaType::group_type_builder("schema")
            .with_fields(vec![
                Arc::new(
                    SchemaType::primitive_type_builder("col_bool", PhysicalType::BOOLEAN)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_int", PhysicalType::INT32)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_long", PhysicalType::INT64)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_byte", PhysicalType::INT32)
                        .with_converted_type(ConvertedType::INT_8)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_short", PhysicalType::INT32)
                        .with_converted_type(ConvertedType::INT_16)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_ubyte", PhysicalType::INT32)
                        .with_converted_type(ConvertedType::UINT_8)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_ushort", PhysicalType::INT32)
                        .with_converted_type(ConvertedType::UINT_16)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_uint", PhysicalType::INT32)
                        .with_converted_type(ConvertedType::UINT_32)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_float", PhysicalType::FLOAT)
                        .build()
                        .unwrap(),
                ),
                Arc::new(
                    SchemaType::primitive_type_builder("col_double", PhysicalType::DOUBLE)
                        .build()
                        .unwrap(),
                ),
            ])
            .build()
            .unwrap(),
    );

    let data = vec![
        vec![
            Field::Bool(true),
            Field::Int(1),
            Field::Long(100),
            Field::Byte(-10),
            Field::Short(-20_000),
            Field::UByte(200),
            Field::UShort(60_000),
            Field::UInt(4_000_000_000),
            Field::Float(1.1),
            Field::Double(10.1),
        ],
        vec![
            Field::Bool(false),
            Field::Int(2),
            Field::Long(200),
            Field::Byte(11),
            Field::Short(21),
            Field::UByte(31),
            Field::UShort(41),
            Field::UInt(51),
            Field::Float(2.2),
            Field::Double(20.2),
        ],
        vec![
            Field::Bool(true),
            Field::Int(3),
            Field::Long(300),
            Field::Byte(12),
            Field::Short(22),
            Field::UByte(32),
            Field::UShort(42),
            Field::UInt(52),
            Field::Float(3.3),
            Field::Double(30.3),
        ],
    ];

    create_test_parquet_file(&file_path, schema, data.clone()).unwrap();

    let loader = ParquetDataLoader;
    let parquet_config = ParquetConfig::new(None, 1024, None, None, vec![]);
    let config = DataLoaderConfig::Parquet(parquet_config);

    let result = loader.load(file_path.to_str().unwrap(), &config).unwrap();

    let expected_data = vec![
        1.0,
        1.0,
        100.0,
        -10.0,
        -20_000.0,
        200.0,
        60_000.0,
        4_000_000_000.0,
        1.1f32 as f64,
        10.1,
        0.0,
        2.0,
        200.0,
        11.0,
        21.0,
        31.0,
        41.0,
        51.0,
        2.2f32 as f64,
        20.2,
        1.0,
        3.0,
        300.0,
        12.0,
        22.0,
        32.0,
        42.0,
        52.0,
        3.3f32 as f64,
        30.3,
    ];
    let expected_shape = vec![3, 10];
    let expected_tensor = CausalTensor::new(expected_data.clone(), expected_shape).unwrap();

    let epsilon = 1e-9; // Define a small tolerance for floating-point comparisons

    // Compare data values with a tolerance for floating-point numbers
    for (i, (&expected_val, &actual_val)) in expected_data
        .iter()
        .zip(result.as_slice().iter())
        .enumerate()
    {
        if expected_val.is_nan() {
            assert!(actual_val.is_nan(), "NaN mismatch at index {}", i);
        } else {
            assert!(
                (actual_val - expected_val).abs() < epsilon,
                "Value mismatch at index {}: expected {}, got {}",
                i,
                expected_val,
                actual_val
            );
        }
    }
    // Compare shapes directly as they are integer-based
    assert_eq!(result.shape(), expected_tensor.shape());
}

#[test]
fn test_parquet_data_loader_load_empty_file() {
    let temp_file = NamedTempFile::new().unwrap();
    let file_path = temp_file.path().to_path_buf();

    let schema = Arc::new(
        SchemaType::group_type_builder("schema")
            .with_fields(vec![Arc::new(
                SchemaType::primitive_type_builder("col_int", PhysicalType::INT32)
                    .build()
                    .unwrap(),
            )])
            .build()
            .unwrap(),
    );

    // Create an empty Parquet file (schema only, no rows)
    create_test_parquet_file(&file_path, schema, vec![]).unwrap();

    let loader = ParquetDataLoader;
    let parquet_config = ParquetConfig::new(None, 1024, None, None, vec![]);
    let config = DataLoaderConfig::Parquet(parquet_config);

    let result = loader.load(file_path.to_str().unwrap(), &config).unwrap();
    let expected = CausalTensor::new(Vec::<f64>::new(), vec![0, 0]).unwrap();

    assert_eq!(result.as_slice(), expected.as_slice());
    assert_eq!(result.shape(), expected.shape());
}

#[test]
fn test_parquet_data_loader_load_error_unsupported_type() {
    let temp_file = NamedTempFile::new().unwrap();
    let file_path = temp_file.path().to_path_buf();

    let schema = Arc::new(
        SchemaType::group_type_builder("schema")
            .with_fields(vec![Arc::new(
                SchemaType::primitive_type_builder("col_byte_array", PhysicalType::BYTE_ARRAY)
                    .build()
                    .unwrap(),
            )])
            .build()
            .unwrap(),
    );

    let data = vec![vec![Field::Bytes(ByteArray::from(vec![1, 2, 3]))]];

    create_test_parquet_file(&file_path, schema, data).unwrap();

    let loader = ParquetDataLoader;
    let parquet_config = ParquetConfig::new(None, 1024, None, None, vec![]);
    let config = DataLoaderConfig::Parquet(parquet_config);

    let result = loader.load(file_path.to_str().unwrap(), &config);
    assert!(result.is_err());
    if let Err(DataLoadingError::OsError(e)) = result {
        assert!(e.contains("Unsupported data type"));
    } else {
        panic!(
            "Expected DataError::OsError for unsupported type, got {:?}",
            result
        );
    }
}

/// A file with three `DOUBLE` columns `a`, `b`, `c`; `b` holds a null in the second row.
fn three_columns() -> NamedTempFile {
    let column = |name| {
        Arc::new(
            SchemaType::primitive_type_builder(name, PhysicalType::DOUBLE)
                .build()
                .unwrap(),
        )
    };
    let schema = SchemaType::group_type_builder("schema")
        .with_fields(vec![column("a"), column("b"), column("c")])
        .build()
        .unwrap();
    let rows = vec![
        vec![Field::Double(1.0), Field::Double(2.0), Field::Double(3.0)],
        vec![Field::Double(4.0), Field::Null, Field::Double(6.0)],
    ];
    let file = NamedTempFile::new().unwrap();
    create_test_parquet_file(file.path(), Arc::new(schema), rows).unwrap();
    file
}

fn load_three_columns(
    columns: Option<&[&str]>,
    excluded: Vec<usize>,
) -> Result<CausalTensor<f64>, DataLoadingError> {
    let columns = columns.map(|c| c.iter().map(|n| n.to_string()).collect());
    let config = ParquetConfig::new(columns, 1024, None, None, excluded);
    let file = three_columns();
    ParquetDataLoader.load(
        file.path().to_str().unwrap(),
        &DataLoaderConfig::Parquet(config),
    )
}

#[test]
fn test_parquet_null_becomes_nan() {
    let loaded = load_three_columns(None, vec![]).unwrap();
    assert_eq!(loaded.shape(), &[2, 3]);
    let values = loaded.as_slice();
    assert_eq!(values[..4], [1.0, 2.0, 3.0, 4.0]);
    assert!(values[4].is_nan());
    assert_eq!(values[5], 6.0);
}

#[test]
fn test_parquet_column_selection_and_exclusion() {
    let selected = load_three_columns(Some(&["c", "a"]), vec![]).unwrap();
    assert_eq!(selected.shape(), &[2, 2]);
    assert_eq!(selected.as_slice(), &[1.0, 3.0, 4.0, 6.0]);

    let excluded = load_three_columns(None, vec![0, 1]).unwrap();
    assert_eq!(excluded.shape(), &[2, 1]);
    assert_eq!(excluded.as_slice(), &[3.0, 6.0]);
}

#[test]
fn test_parquet_refuses_a_column_filter_the_file_cannot_satisfy() {
    for (columns, excluded, part) in [
        (None, vec![3], "index 3 is out of range for 3"),
        (Some(&["a", "x"][..]), vec![], "named 'x'"),
        (Some(&["a"][..]), vec![0], "no column remains"),
    ] {
        match load_three_columns(columns, excluded) {
            Err(DataLoadingError::ParquetError(m)) => assert!(m.contains(part), "{m}"),
            other => panic!("expected a ParquetError with '{part}', got {other:?}"),
        }
    }
}

#[test]
fn test_parquet_unsigned_long_above_the_signed_range() {
    let schema = SchemaType::group_type_builder("schema")
        .with_fields(vec![Arc::new(
            SchemaType::primitive_type_builder("u", PhysicalType::INT64)
                .with_converted_type(ConvertedType::UINT_64)
                .build()
                .unwrap(),
        )])
        .build()
        .unwrap();
    let file = NamedTempFile::new().unwrap();
    let rows = vec![vec![Field::ULong(1 << 63)], vec![Field::ULong(5)]];
    create_test_parquet_file(file.path(), Arc::new(schema), rows).unwrap();
    let config = DataLoaderConfig::Parquet(ParquetConfig::default());
    let loaded = ParquetDataLoader
        .load(file.path().to_str().unwrap(), &config)
        .unwrap();
    // 2^63 is exact in f64.
    assert_eq!(loaded.as_slice(), &[9_223_372_036_854_775_808.0, 5.0]);
}
