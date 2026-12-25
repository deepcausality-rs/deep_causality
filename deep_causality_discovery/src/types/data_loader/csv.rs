/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::errors::DataLoadingError;
use crate::traits::data_loader::DataLoader;
use crate::types::config::{CsvConfig, DataLoaderConfig};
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
        match config {
            DataLoaderConfig::Csv(csv_config) => Ok(load_csv(path, csv_config)?.0),
            _ => Err(DataLoadingError::OsError(
                "Invalid config type for CsvDataLoader".to_string(),
            )),
        }
    }
}

/// Loads a CSV file and the names of the loaded columns.
///
/// A column without a name in the header is called `column i`, where `i` counts the columns of the
/// file.
pub(crate) fn load_csv(
    path: &str,
    csv_config: &CsvConfig,
) -> Result<(CausalTensor<f64>, Vec<String>), DataLoadingError> {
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

    // Without a row the table has no column, so there is no name either.
    let kept = layout
        .filter(|_| !data.is_empty())
        .map(|(_, kept)| kept)
        .unwrap_or_default();
    let shape = if data.is_empty() {
        vec![0, 0]
    } else {
        vec![data.len() / kept.len(), kept.len()]
    };
    let table =
        CausalTensor::new(data, shape).map_err(|e| DataLoadingError::OsError(e.to_string()))?;
    let column_names = kept
        .iter()
        .map(|&i| match header.get(i).map(|name| name.trim()) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => format!("column {i}"),
        })
        .collect();
    Ok((table, column_names))
}
