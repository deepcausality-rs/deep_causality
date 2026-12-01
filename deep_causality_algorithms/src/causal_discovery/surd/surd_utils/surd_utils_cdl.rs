/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use alloc::{vec, vec::Vec};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_stats::{EntropyConfig, Normalisation, ZeroPolicy, entropy};
use deep_causality_tensor::{CausalTensor, CausalTensorError};

/// Helper function to unravel a flat index into multi-dimensional coordinates.
///
/// This function converts a single linear index into its corresponding multi-dimensional
/// coordinates based on the provided shape. It is used internally for tensor operations.
///
/// # Arguments
/// * `flat_index` - The linear index to unravel.
/// * `shape` - A slice representing the dimensions of the tensor.
///
/// # Returns
/// A `Result` containing a `Vec<usize>` representing the multi-dimensional coordinates,
/// or a `CausalTensorError` if the operation fails.
fn unravel_index_option(
    flat_index: usize,
    shape: &[usize],
) -> Result<Vec<usize>, CausalTensorError> {
    let mut coords = vec![0; shape.len()];
    let mut remainder = flat_index;
    for i in 0..shape.len() {
        let stride: usize = shape[i + 1..].iter().product();
        coords[i] = remainder / stride;
        remainder %= stride;
    }
    Ok(coords)
}

/// Helper function to ravel multi-dimensional coordinates into a flat index.
///
/// This function converts multi-dimensional coordinates into a single linear index based on
/// the provided shape. It is used internally for tensor operations.
///
/// # Arguments
/// * `coords` - A slice representing the multi-dimensional coordinates.
/// * `shape` - A slice representing the dimensions of the tensor.
///
/// # Returns
/// A `Result` containing a `usize` representing the linear index,
/// or a `CausalTensorError` if the coordinates are out of bounds or dimensions mismatch.
pub(super) fn ravel_index_from_coords_option(
    coords: &[usize],
    shape: &[usize],
) -> Result<usize, CausalTensorError> {
    if coords.len() != shape.len() {
        return Err(CausalTensorError::DimensionMismatch);
    }

    let mut flat_index = 0;
    for i in 0..coords.len() {
        if coords[i] >= shape[i] {
            return Err(CausalTensorError::AxisOutOfBounds);
        }
        flat_index = flat_index * shape[i] + coords[i];
    }
    Ok(flat_index)
}

/// Sums elements along specified axes for a `CausalTensor<Option<T>>`, ignoring `None`s.
///
/// `None` values in the input tensor are **ignored** during summation: they do not contribute
/// `0` to the sum, nor do they force the sum to `None` unless all contributing values are `None`.
/// If all values contributing to a particular output element are `None`, that output element is `None`.
///
/// # Arguments
/// * `tensor` - The input `CausalTensor<Option<T>>`.
/// * `axes_to_sum_out` - A slice of `usize` representing the axes to sum over.
///
/// # Returns
/// A `Result` containing a new `CausalTensor<Option<T>>` with the specified axes summed out,
/// or a `CausalTensorError` if the operation fails.
pub fn sum_axes_option_f64<T: RealField + Default>(
    tensor: &CausalTensor<Option<T>>,
    axes_to_sum_out: &[usize],
) -> Result<CausalTensor<Option<T>>, CausalTensorError> {
    let input_shape = tensor.shape();
    let input_data = tensor.as_slice();
    let num_dims = input_shape.len();

    // Determine the output shape
    let mut output_shape = Vec::with_capacity(num_dims - axes_to_sum_out.len());
    for (i, &dim_size) in input_shape.iter().enumerate() {
        if !axes_to_sum_out.contains(&i) {
            output_shape.push(dim_size);
        }
    }

    let output_size: usize = output_shape.iter().product();
    // Initialize with None, as we only sum Some values
    let mut output_data: Vec<Option<T>> = vec![None; output_size];

    // Iterate through the input tensor
    for (flat_idx, &val_option) in input_data.iter().enumerate() {
        if let Some(val) = val_option {
            let input_coords = unravel_index_option(flat_idx, input_shape)?;

            // Map input coordinates to output coordinates
            let mut output_coords = Vec::with_capacity(output_shape.len());
            for (i, &coord_val) in input_coords.iter().enumerate() {
                if !axes_to_sum_out.contains(&i) {
                    output_coords.push(coord_val);
                }
            }

            let output_flat_idx = ravel_index_from_coords_option(&output_coords, &output_shape)?;
            // Sum only Some values. If output_data[output_flat_idx] is None, initialize with val.
            // Otherwise, add val to the existing Some value.
            output_data[output_flat_idx] = match output_data[output_flat_idx] {
                Some(existing_val) => Some(existing_val + val),
                None => Some(val),
            };
        }
    }

    CausalTensor::new(output_data, output_shape)
}

/// Calculates the Shannon entropy H(X) over a set of variables for `CausalTensor<Option<T>>`.
///
/// `None` values are **ignored** during marginalization and during the entropy sum. If the sum of
/// all `Some` marginal probabilities is effectively zero, the entropy is returned as `0`.
///
/// # Arguments
/// * `p` - The input `CausalTensor<Option<T>>` representing the joint probability distribution.
/// * `axes` - A slice of `usize` representing the axes for which to calculate the entropy.
///
/// # Returns
/// A `Result` containing a `T` representing the calculated entropy, or a `CausalTensorError`
/// if the operation fails.
pub(crate) fn entropy_nvars_cdl<T: RealField + FromPrimitive + Default>(
    p: &CausalTensor<Option<T>>,
    axes: &[usize],
) -> Result<T, CausalTensorError> {
    let all_axes: Vec<_> = (0..p.num_dim()).collect();
    let axes_to_sum_out: Vec<_> = all_axes
        .into_iter()
        .filter(|ax| !axes.contains(ax))
        .collect();

    let marginal = sum_axes_option_f64(p, &axes_to_sum_out)?;

    let present: Vec<T> = marginal
        .as_slice()
        .iter()
        .filter_map(|&value| value)
        .collect();
    if present.is_empty() {
        // Every entry is absent, so there is no distribution to take the entropy of. That is
        // `EmptyInput`, not zero: an entropy of zero asserts a certain outcome, which is a
        // different claim from having observed nothing at all. The empty slice is handed to the
        // shipped `entropy` rather than short-circuited, so the refusal has one definition.
        return entropy(&present, &EntropyConfig::bits()).map_err(super::stats_error);
    }
    // Validate before the low-mass fallback so invalid entries cannot cancel or disappear.
    if present
        .iter()
        .any(|value| !value.is_finite() || *value < T::zero())
    {
        return entropy(&present, &EntropyConfig::bits()).map_err(super::stats_error);
    }
    let mass = present.iter().fold(T::zero(), |sum, &value| sum + value);
    if mass < T::epsilon() {
        return Ok(T::zero());
    }
    let config = EntropyConfig::bits()
        .with_normalisation(Normalisation::BySum { floor: T::zero() })
        .with_zero_policy(ZeroPolicy::SkipBelow(T::epsilon()));
    entropy(&present, &config).map_err(super::stats_error)
}

/// Calculates the conditional Shannon entropy H(X | Y) for `CausalTensor<Option<T>>`.
///
/// Uses the formula: H(X | Y) = H(X, Y) - H(Y). `None` values are handled implicitly by
/// `entropy_nvars_cdl`, which ignores them during marginalization and entropy calculation.
///
/// # Arguments
/// * `p` - The input `CausalTensor<Option<T>>` representing the joint probability distribution.
/// * `target_axes` - A slice of `usize` representing the axes of the target variable (X).
/// * `cond_axes` - A slice of `usize` representing the axes of the conditioning variable (Y).
///
/// # Returns
/// A `Result` containing a `T` representing the calculated conditional entropy,
/// or a `CausalTensorError` if the operation fails.
pub(crate) fn cond_entropy_cdl<T: RealField + FromPrimitive + Default>(
    p: &CausalTensor<Option<T>>,
    target_axes: &[usize],
    cond_axes: &[usize],
) -> Result<T, CausalTensorError> {
    let mut joint_axes = target_axes.to_vec();
    joint_axes.extend_from_slice(cond_axes);
    joint_axes.sort();
    joint_axes.dedup();

    let h_xy = entropy_nvars_cdl(p, &joint_axes)?;
    let h_y = entropy_nvars_cdl(p, cond_axes)?;

    Ok(h_xy - h_y)
}
