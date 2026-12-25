/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

pub(crate) mod brcd;
pub(crate) mod cast;
pub(crate) mod column_filter;
pub(crate) mod cpdag_cache;
pub mod cpdag_csv;
pub mod csv;
pub mod parquet;

use crate::DataLoadingError;
use std::fs::File;

/// Opens a data file; a missing file is a [`DataLoadingError::FileNotFound`].
pub(crate) fn open_data_file(path: &str) -> Result<File, DataLoadingError> {
    File::open(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            DataLoadingError::FileNotFound(path.to_string())
        } else {
            DataLoadingError::OsError(e.to_string())
        }
    })
}
