/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::Precision;
use crate::errors::PreprocessError;
use deep_causality_stats::MeanAccumulator;
use deep_causality_tensor::{CausalTensor, Tensor};

/// A pre-processor for handling missing numerical data in a `CausalTensor`.
///
/// This struct provides static methods to perform imputation. It is intended to be used
/// within a CDL pipeline but can also be used as a standalone utility.
pub struct MissingValueImputer;

impl MissingValueImputer {
    /// Imputes missing values (NaN) in a 2D tensor with the mean of their respective columns.
    /// A column without any present value is filled with zero.
    ///
    /// # Arguments
    ///
    /// * `tensor` - The input `CausalTensor<T>` which may contain NaN values.
    ///
    /// # Returns
    ///
    /// A `Result` containing a new `CausalTensor<T>` with missing values imputed, or a `PreprocessError`.
    ///
    /// # Errors
    ///
    /// `PreprocessError::ImputeError` if the tensor is not 2-dimensional, or if a column with a
    /// missing value has no finite mean, as when it holds an infinity.
    pub fn impute_mean<T: Precision>(
        tensor: CausalTensor<T>,
    ) -> Result<CausalTensor<T>, PreprocessError> {
        let shape = tensor.shape().to_vec();
        if shape.len() != 2 {
            return Err(PreprocessError::ImputeError(
                "Tensor must be 2-dimensional for column-wise imputation".to_string(),
            ));
        }

        let n_rows = shape[0];
        let n_cols = shape[1];

        let mut data = tensor.ravel().into_vec();

        for c in 0..n_cols {
            // `MeanAccumulator` rather than `mean` over a slice: the present values are found in
            // the same pass that records the missing ones, and a column is not contiguous in a
            // row-major matrix, so a slice would have to be built to be thrown away.
            let mut present = MeanAccumulator::<T>::new();
            let mut missing_indices = Vec::new();

            // First pass: find missing values and accumulate the non-missing.
            for r in 0..n_rows {
                let index = r * n_cols + c;
                if data[index].is_nan() {
                    missing_indices.push(index);
                } else {
                    present.push(data[index]);
                }
            }

            // If there are missing values in this column, impute them.
            if !missing_indices.is_empty() {
                let mean = if missing_indices.len() == n_rows {
                    T::zero()
                } else {
                    present
                        .mean()
                        .map_err(|e| PreprocessError::ImputeError(e.to_string()))?
                };
                if !mean.is_finite() {
                    return Err(PreprocessError::ImputeError(format!(
                        "the present values of column {c} have no finite mean"
                    )));
                }
                for index in missing_indices {
                    data[index] = mean;
                }
            }
        }

        CausalTensor::new(data, shape).map_err(|e| PreprocessError::ImputeError(e.to_string()))
    }
}
