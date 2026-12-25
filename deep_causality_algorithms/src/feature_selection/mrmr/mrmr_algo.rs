/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::feature_selection::mrmr::mrmr_error::MrmrError;
use crate::mrmr::mrmr_result::MrmrResult;
use crate::mrmr::mrmr_utils;
use alloc::{format, string::ToString, vec::Vec};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::CausalTensor;

#[cfg(feature = "parallel")]
use rayon::prelude::*;

/// Selects features using the mRMR (Maximum Relevance, Minimum Redundancy) algorithm.
///
/// This implementation uses the FCQ (F-statistic, Correlation, Quotient) variant, which aims
/// to find a subset of features that are maximally relevant to the target variable and minimally
/// redundant among themselves. The algorithm iteratively selects features based on a score
/// that balances relevance and redundancy.
///
/// When compiled with the `parallel` feature flag, the candidates of each selection step are scored in
/// parallel using `rayon`. The result is the same as without the feature.
///
/// Missing values in the input `CausalTensor` are handled by pairwise deletion. `NaN` values
/// in float types and `None` values in `Option<float>` types are treated as missing.
///
/// The algorithm iteratively selects features based on a score that balances relevance and redundancy.
/// The scoring mechanism is as follows:
/// 1. **First Feature**: The feature with the highest relevance (F-statistic) to the target variable is selected. Its score is this F-statistic.
/// 2. **Subsequent Features**: For the remaining features, an mRMR score is calculated as `Relevance / Redundancy`. The feature with the highest mRMR score is chosen. Its score is this mRMR value.
///
/// The scores are divided by the largest of them, so they lie between 0 and 1. A selection whose
/// scores are all zero is returned as it is.
///
/// Relevance and redundancy are both non-negative, so the score is non-negative. It quantifies the
/// strength of relevance and redundancy, not the direction of correlation between features.
///
/// # Note
///
/// If multiple features have the same maximum relevance score (for the first feature) or the
/// same maximum mRMR score (for subsequent features), the one with the lowest column index is
/// chosen. The other tied features are not dropped from consideration; increase the num_features parameter to capture more of them and use
/// subsequent processing i.e. with SURD to identify confounders.
///
/// # Arguments
///
/// * `tensor` - A reference to a 2-dimensional `CausalTensor<T>` containing the features and the target variable.
/// * `num_features` - The desired number of features to select.
/// * `target_col` - The column index of the target variable within the `tensor`.
///
/// # Returns
///
/// A `Result` containing:
/// * `Ok(MrmrResult)` - A struct containing the selected features and their corresponding mRMR scores, ranked by their selection order.
/// * `Err(MrmrError)` - An error if the input is invalid, sample size is too small, or other calculation issues occur.
///
/// # Errors
///
/// This function can return the following `MrmrError` variants:
/// * `MrmrError::InvalidInput` - If the tensor is not 2-dimensional, `num_features` is zero or greater than the number of columns other than the target, or `target_col` is out of bounds.
/// * `MrmrError::SampleTooSmall` - If the tensor has fewer than 3 rows, or if pairwise deletion leaves a feature fewer than 3 rows shared with the target or fewer than 2 shared with a selected feature.
/// * `MrmrError::CalculationError` - For numerical issues during statistical calculations, such as an infinite value in a compared column.
/// * `MrmrError::FeatureScoreError` - If an mRMR score is `NaN` or infinite, as for a feature uncorrelated with every feature selected so far.
///
/// # Examples
///
/// ```
/// use deep_causality_tensor::CausalTensor;
/// use deep_causality_algorithms::mrmr::mrmr_features_selector;
///
/// let data = vec![
///     1.0, 2.0, 3.0, 1.6,
///     2.0, 4.1, 6.0, 3.5,
///     3.0, 6.2, 9.0, 5.5,
///     4.0, 8.1, 12.0, 7.5,
/// ];
/// let tensor = CausalTensor::new(data, vec![4, 4]).unwrap();
///
/// // Select 2 features, with the target variable in column 3.
/// let selected_features_with_scores = mrmr_features_selector(&tensor, 2, 3).unwrap();
/// // The exact output may vary slightly based on floating-point precision and data, but for this example,
/// // it typically selects features 2 and 0 (indices of the original columns).
/// assert_eq!(selected_features_with_scores.len(), 2);
/// // assert_eq!(selected_features_with_scores.features()[0].0, 2); // Example expected output for index
/// // assert!(selected_features_with_scores.features()[0].1.is_finite()); // Example expected output for score
/// ```
pub fn mrmr_features_selector<T, F>(
    tensor: &CausalTensor<T>,
    num_features: usize,
    target_col: usize,
) -> Result<MrmrResult, MrmrError>
where
    // `MaybeParallel` because the `parallel` feature shares `&CausalTensor<T>` across rayon
    // workers. It resolves to `Send + Sync` only when that feature is on and is vacuous otherwise,
    // so a serial build is not made to prove thread-safety it never uses — which a bare `Sync`
    // would have demanded of every caller.
    T: Copy + Into<Option<F>> + MaybeParallel,
    F: RealField + FromPrimitive,
{
    let shape = tensor.shape();
    if shape.len() != 2 {
        return Err(MrmrError::InvalidInput(
            "Input tensor must be 2-dimensional".to_string(),
        ));
    }

    let n_rows = shape[0];
    let n_cols = shape[1];

    if n_rows < 3 {
        return Err(MrmrError::SampleTooSmall(3));
    }

    if num_features == 0 || num_features >= n_cols {
        return Err(MrmrError::InvalidInput(
            "Invalid number of features requested".to_string(),
        ));
    }

    if target_col >= n_cols {
        return Err(MrmrError::InvalidInput(
            "Target column index out of bounds".to_string(),
        ));
    }

    let mut candidates: Vec<usize> = (0..n_cols).filter(|&col| col != target_col).collect();
    let mut selected_features_with_scores: Vec<(usize, f64)> = Vec::with_capacity(num_features);

    while selected_features_with_scores.len() < num_features {
        let best = best_candidate(&candidates, |feature_idx| {
            score_candidate(
                tensor,
                feature_idx,
                target_col,
                &selected_features_with_scores,
            )
        })?;
        selected_features_with_scores.push(best);
        candidates.retain(|&feature_idx| feature_idx != best.0);
    }

    // Normalization step
    let max_score = selected_features_with_scores
        .iter()
        .map(|(_, score)| *score)
        .fold(f64::MIN, |acc, score| acc.max(score));

    if max_score > 0.0 {
        for (_, score) in &mut selected_features_with_scores {
            *score /= max_score;
        }
    }

    Ok(MrmrResult::new(selected_features_with_scores))
}

/// Scores every candidate and returns the one that outranks all others, with its score.
///
/// The scores are compared in candidate order in the serial and in the `parallel` build, so both
/// return the same feature, and the same error when several candidates fail.
fn best_candidate<S>(candidates: &[usize], score: S) -> Result<(usize, f64), MrmrError>
where
    S: Fn(usize) -> Result<f64, MrmrError> + MaybeParallel,
{
    #[cfg(feature = "parallel")]
    let scores: Vec<Result<f64, MrmrError>> =
        candidates.par_iter().map(|&idx| score(idx)).collect();
    #[cfg(not(feature = "parallel"))]
    let scores = candidates.iter().map(|&idx| score(idx));

    let mut best: Option<(usize, f64)> = None;
    for (&idx, score) in candidates.iter().zip(scores) {
        let candidate = (idx, score?);
        if best.is_none_or(|best| mrmr_utils::outranks(candidate, best)) {
            best = Some(candidate);
        }
    }
    best.ok_or(MrmrError::NotEnoughFeatures)
}

/// The score of one candidate: its F-statistic against the target, divided by its mean absolute
/// correlation with the features selected so far. The first feature is scored by its F-statistic
/// alone.
fn score_candidate<T, F>(
    tensor: &CausalTensor<T>,
    feature_idx: usize,
    target_col: usize,
    selected: &[(usize, f64)],
) -> Result<f64, MrmrError>
where
    T: Copy + Into<Option<F>>,
    F: RealField + FromPrimitive,
{
    let relevance = mrmr_utils::f_statistic(tensor, feature_idx, target_col)?;
    if selected.is_empty() {
        return Ok(relevance);
    }

    let mut redundancy = 0.0;
    for &(selected_idx, _) in selected {
        let (correlation, _) = mrmr_utils::pearson_correlation(tensor, feature_idx, selected_idx)?;
        redundancy += correlation.abs();
    }
    redundancy /= selected.len() as f64;

    let score = relevance / redundancy;
    if score.is_finite() {
        Ok(score)
    } else {
        Err(MrmrError::FeatureScoreError(format!(
            "mRMR score for feature {} is {} (relevance {} / redundancy {}).",
            feature_idx,
            if score.is_nan() { "NaN" } else { "infinite" },
            relevance,
            redundancy
        )))
    }
}
