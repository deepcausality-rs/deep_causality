/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::errors::DataLoadingError;
use crate::traits::data_loader::DataLoader;
use crate::types::config::DataLoaderConfig;
use crate::types::data_loader::{column_filter::kept_columns, open_data_file};
use deep_causality_tensor::CausalTensor;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::Field;

/// A concrete implementation of `DataLoader` for reading numeric data from Parquet files.
///
/// A null becomes `NaN`. A file without rows yields a tensor of shape `[0, 0]`.
pub struct ParquetDataLoader;

impl DataLoader for ParquetDataLoader {
    fn load(
        &self,
        path: &str,
        config: &DataLoaderConfig,
    ) -> Result<CausalTensor<f64>, DataLoadingError> {
        if let DataLoaderConfig::Parquet(parquet_config) = config {
            let file = open_data_file(path)?;
            let reader = SerializedFileReader::new(file)?;

            let schema = reader.metadata().file_metadata().schema();
            let names: Vec<&str> = schema.get_fields().iter().map(|f| f.name()).collect();
            let kept = kept_columns(
                Some(&names),
                names.len(),
                parquet_config.columns().as_deref(),
                parquet_config.exclude_indices(),
            )
            .map_err(DataLoadingError::ParquetError)?;
            let mut is_kept = vec![false; names.len()];
            for &i in &kept {
                is_kept[i] = true;
            }

            let mut data = Vec::new();
            for record_result in reader.get_row_iter(None)? {
                let record = record_result?;
                for (i, (name, field)) in record.get_column_iter().enumerate() {
                    if !is_kept[i] {
                        continue;
                    }

                    let val = match field {
                        Field::Bool(v) => {
                            if *v {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        Field::Byte(v) => *v as f64,
                        Field::Short(v) => *v as f64,
                        Field::Int(v) => *v as f64,
                        Field::Long(v) => *v as f64,
                        Field::UByte(v) => *v as f64,
                        Field::UShort(v) => *v as f64,
                        Field::UInt(v) => *v as f64,
                        Field::ULong(v) => *v as f64,
                        Field::Float(v) => *v as f64,
                        Field::Double(v) => *v,
                        Field::Null => f64::NAN, // Explicitly handle Null as NaN
                        _ => {
                            return Err(DataLoadingError::OsError(format!(
                                "Unsupported data type in column '{}' (index {}): {:?}",
                                name, i, field
                            )));
                        }
                    };
                    data.push(val);
                }
            }

            if data.is_empty() {
                return CausalTensor::new(data, vec![0, 0])
                    .map_err(|e| DataLoadingError::OsError(e.to_string()));
            }

            let width = kept.len();
            let height = data.len() / width;
            CausalTensor::new(data, vec![height, width])
                .map_err(|e| DataLoadingError::OsError(e.to_string()))
        } else {
            Err(DataLoadingError::OsError(
                "Invalid config type for ParquetDataLoader".to_string(),
            ))
        }
    }
}
