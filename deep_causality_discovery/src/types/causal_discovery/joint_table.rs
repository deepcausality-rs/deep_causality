/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::types::data_preprocessor::data_discretizer::bin_equal_width;
use crate::{Precision, PreprocessError};
use deep_causality_tensor::CausalTensor;

/// The largest joint table that is allocated: 2^24 cells.
const MAX_CELLS: usize = 1 << 24;

/// The joint distribution of discretized columns.
#[derive(Debug)]
pub(crate) struct JointTable<T> {
    /// Relative frequencies. Axis `i` holds the states of column `i`, in ascending order.
    pub table: CausalTensor<Option<T>>,
    /// The number of rows counted. A row with a missing value in any column is not counted.
    pub rows: usize,
}

/// Discretizes each column into at most `num_bins` states and counts how often each combination
/// of states occurs.
///
/// A column with at most `num_bins` distinct values keeps them as its states. Any other column is
/// divided into `num_bins` bins of equal width. A state that no row takes has no place on its axis.
///
/// # Errors
/// [`PreprocessError::BinningError`] if no row is complete, a value is infinite, or the table
/// exceeds 2^24 cells.
pub(crate) fn joint_table<T: Precision>(
    columns: &[Vec<Option<T>>],
    num_bins: usize,
) -> Result<JointTable<T>, PreprocessError> {
    let n_rows = columns.iter().map(Vec::len).min().unwrap_or(0);
    let complete: Vec<usize> = (0..n_rows)
        .filter(|&r| columns.iter().all(|column| column[r].is_some()))
        .collect();
    if complete.is_empty() {
        return Err(PreprocessError::BinningError(
            "no row has a value in the target and in every selected feature".to_string(),
        ));
    }

    let mut shape = Vec::with_capacity(columns.len());
    let mut cell_of_row = vec![0usize; complete.len()];
    let mut n_cells = 1usize;
    for column in columns {
        let values: Vec<T> = complete.iter().filter_map(|&r| column[r]).collect();
        let (states, n_states) = states_of(&values, num_bins)?;
        n_cells = n_cells
            .checked_mul(n_states)
            .filter(|&cells| cells <= MAX_CELLS)
            .ok_or_else(|| {
                PreprocessError::BinningError(format!(
                    "the joint table exceeds {MAX_CELLS} cells; use fewer bins or features"
                ))
            })?;
        for (cell, state) in cell_of_row.iter_mut().zip(states) {
            *cell = *cell * n_states + state;
        }
        shape.push(n_states);
    }

    let mut counts = vec![0usize; n_cells];
    for cell in cell_of_row {
        counts[cell] += 1;
    }
    let scalar =
        |n: usize| T::from_usize(n).expect("every RealField precision converts a row count");
    let total = scalar(complete.len());
    let cells = counts.iter().map(|&n| Some(scalar(n) / total)).collect();
    let table = CausalTensor::new(cells, shape)
        .map_err(|e| PreprocessError::BinningError(e.to_string()))?;
    Ok(JointTable {
        table,
        rows: complete.len(),
    })
}

/// Returns the state of each value and the number of states.
fn states_of<T: Precision>(
    values: &[T],
    num_bins: usize,
) -> Result<(Vec<usize>, usize), PreprocessError> {
    if values.iter().any(|v| !v.is_finite()) {
        return Err(PreprocessError::BinningError(
            "an infinite value has no bin".to_string(),
        ));
    }
    let levels = distinct(values);
    if levels.len() <= num_bins {
        return Ok((ranks(values, &levels), levels.len()));
    }
    let bins = bin_equal_width(values, num_bins)?;
    let levels = distinct(&bins);
    Ok((ranks(&bins, &levels), levels.len()))
}

/// The distinct values in ascending order.
fn distinct<T: Precision>(values: &[T]) -> Vec<T> {
    let mut levels = values.to_vec();
    levels.sort_by(|a, b| a.partial_cmp(b).expect("the values are finite"));
    levels.dedup();
    levels
}

/// The position of each value in the ascending `levels`.
fn ranks<T: Precision>(values: &[T], levels: &[T]) -> Vec<usize> {
    values
        .iter()
        .map(|v| levels.partition_point(|level| level < v))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{MAX_CELLS, joint_table};

    #[test]
    fn test_joint_table_refuses_more_cells_than_the_limit() {
        // Every column has 256 states: three of them fill the limit, a fourth exceeds it.
        let column: Vec<Option<f64>> = (0..256).map(|i| Some(f64::from(i))).collect();
        let three = joint_table(&vec![column.clone(); 3], 256).unwrap();
        assert_eq!(three.table.shape().iter().product::<usize>(), MAX_CELLS);
        assert!(joint_table(&vec![column; 4], 256).is_err());
    }

    #[test]
    fn test_the_cells_are_the_shares_of_the_rows() {
        let column = vec![Some(0.0), Some(1.0), Some(1.0), Some(1.0)];
        let joint = joint_table(&[column], 2).unwrap();
        assert_eq!(joint.table.as_slice(), [Some(0.25), Some(0.75)]);
    }
}
