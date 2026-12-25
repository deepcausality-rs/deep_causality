/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Column-to-row projection, tensor shape and discrete binning shared by the BRCD driver and the
//! BOSS bootstrap.
//!
//! **Kept out of `deep_causality_linear`** (unified-math-next task 6.10). The names say transpose,
//! but these select a subset of columns and gather them into rows — an index projection over a
//! column store, with no arithmetic at all. There is no linear algebra here to move, so the
//! de-duplication lands *inside* `algorithms`: `brcd_algo.rs` and `brcd_boss_bootstrap.rs` each
//! carried a verbatim copy of both functions, and both now call these.

use crate::brcd::{BrcdError, BrcdErrorEnum};
use deep_causality_algebra::RealField;
use deep_causality_tensor::CausalTensor;

/// Builds `n` parent feature rows from the chosen continuous columns.
pub(super) fn transpose<T: RealField>(columns: &[Vec<T>], idxs: &[usize], n: usize) -> Vec<Vec<T>> {
    if idxs.is_empty() {
        return Vec::new();
    }
    (0..n)
        .map(|i| idxs.iter().map(|&c| columns[c][i]).collect())
        .collect()
}

/// Builds `n` parent configuration rows from the chosen integer columns.
pub(super) fn transpose_int(columns: &[Vec<usize>], idxs: &[usize], n: usize) -> Vec<Vec<usize>> {
    if idxs.is_empty() {
        return Vec::new();
    }
    (0..n)
        .map(|i| idxs.iter().map(|&c| columns[c][i]).collect())
        .collect()
}

/// Returns `(rows, cols)` for a 2-D tensor, else `DimensionMismatch`.
pub(super) fn shape_2d<T>(t: &CausalTensor<T>) -> Result<(usize, usize), BrcdError> {
    match t.shape() {
        [rows, cols] => Ok((*rows, *cols)),
        _ => Err(BrcdError(BrcdErrorEnum::DimensionMismatch)),
    }
}

/// The element in row `i` and column `j`. `as_slice` holds the elements in physical order, which
/// differs from the order of the shape after `permute_axes`.
pub(super) fn cell<T: RealField>(t: &CausalTensor<T>, i: usize, j: usize) -> T {
    *t.get(&[i, j]).expect("the index is within the shape")
}

/// Extracts the `p` columns of an `n × p` tensor.
pub(super) fn columns_of<T: RealField>(t: &CausalTensor<T>, n: usize, p: usize) -> Vec<Vec<T>> {
    (0..p)
        .map(|j| (0..n).map(|i| cell(t, i, j)).collect())
        .collect()
}

/// Rounds each column to non-negative integer states and infers each column's
/// cardinality `K = max_state + 1`.
pub(super) fn build_discrete<T: RealField>(
    columns: &[Vec<T>],
) -> Result<(Vec<Vec<usize>>, Vec<usize>), BrcdError> {
    let out_of_range = || BrcdError(BrcdErrorEnum::StateOutOfRange);
    let mut ints = Vec::with_capacity(columns.len());
    let mut cards = Vec::with_capacity(columns.len());
    for col in columns {
        let mut ic = Vec::with_capacity(col.len());
        let mut max_state = 0usize;
        for &v in col {
            let rounded = v.round();
            if rounded < T::zero() {
                return Err(out_of_range());
            }
            let s = rounded.to_usize().ok_or_else(out_of_range)?;
            max_state = max_state.max(s);
            ic.push(s);
        }
        ints.push(ic);
        cards.push(max_state.checked_add(1).ok_or_else(out_of_range)?);
    }
    Ok((ints, cards))
}
