/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::errors::DataLoadingError;
use crate::traits::data_loader::DataLoader;
use crate::types::config::DataLoaderConfig;
use crate::types::data_loader::{column_filter::kept_columns, open_data_file};
use deep_causality_tensor::CausalTensor;

/// A concrete implementation of `DataLoader` for reading numeric data from CSV files.
///
/// Every loaded field must parse as an `f64`; an empty field is an error, `NaN` marks a missing
/// value. A file without data rows yields a tensor of shape `[0, 0]`.
pub struct CsvDataLoader;

impl DataLoader for CsvDataLoader {
    fn load(
        &self,
        path: &str,
        config: &DataLoaderConfig,
    ) -> Result<CausalTensor<f64>, DataLoadingError> {
        if let DataLoaderConfig::Csv(csv_config) = config {
            let file = open_data_file(path)?;
            // Row lengths are checked below, so that a skipped row may have any length.
            let mut rdr = csv::ReaderBuilder::new()
                .has_headers(csv_config.has_headers())
                .delimiter(csv_config.delimiter())
                .flexible(true)
                .from_reader(file);

            // Column names need not be UTF-8: a file in another encoding still loads.
            let mut header: Vec<String> = Vec::new();
            if csv_config.has_headers() {
                let names = rdr.byte_headers()?.iter();
                header.extend(names.map(|n| String::from_utf8_lossy(n).into_owned()));
            }
            let names: Option<Vec<&str>> =
                (!header.is_empty()).then(|| header.iter().map(String::as_str).collect());

            let layout_for = |width: usize| {
                kept_columns(
                    names.as_deref(),
                    width,
                    csv_config.columns().as_deref(),
                    csv_config.exclude_indices(),
                )
                .map(|kept| (width, kept))
                .map_err(DataLoadingError::CsvError)
            };

            // Without a header, a selection by name is refused even if no row follows.
            if names.is_none() && csv_config.columns().is_some() {
                layout_for(0)?;
            }
            // The header sets the row length; without one, the first loaded row does.
            let mut layout = names.as_ref().map(|n| layout_for(n.len())).transpose()?;
            let mut data = Vec::new();
            for (row, result) in rdr.records().skip(csv_config.skip_rows()).enumerate() {
                let record = result?;
                let (width, kept) = match &layout {
                    Some(layout) => layout,
                    None => layout.insert(layout_for(record.len())?),
                };
                if record.len() != *width {
                    return Err(DataLoadingError::CsvError(format!(
                        "data row {row} has {} fields, expected {width}",
                        record.len()
                    )));
                }
                for &i in kept {
                    data.push(record[i].parse::<f64>().map_err(|e| {
                        DataLoadingError::OsError(format!("data row {row}, column {i}: {e}"))
                    })?);
                }
            }

            let shape = match layout {
                Some((_, kept)) if !data.is_empty() => vec![data.len() / kept.len(), kept.len()],
                _ => vec![0, 0],
            };
            CausalTensor::new(data, shape).map_err(|e| DataLoadingError::OsError(e.to_string()))
        } else {
            Err(DataLoadingError::OsError(
                "Invalid config type for CsvDataLoader".to_string(),
            ))
        }
    }
}
