/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use alloc::{string::ToString, vec, vec::Vec};
use core::cmp::Ordering;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_stats::{EntropyConfig, StatsError, entropy};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

pub(crate) mod surd_utils_cdl;
#[cfg(test)]
mod surd_utils_tests;

/// Computes the difference of every element of a slice to the one before it.
///
/// The first element is measured against zero, as in NumPy's `np.diff(arr, prepend=0)`, so the
/// output is as long as the input.
pub(crate) fn diff<T: RealField>(slice: &[T]) -> Vec<T> {
    let mut result = Vec::new();
    if slice.is_empty() {
        return result;
    }

    result.push(slice[0]);

    for i in 1..slice.len() {
        result.push(slice[i] - slice[i - 1]);
    }
    result
}

/// Stable argsort that ranks values on a grid of resolution `tol`.
///
/// Each value is quantized to the nearest multiple of `tol` (`(v / tol).round()`)
/// before comparison, so two values that fall in the same grid cell compare equal
/// and — because the sort is stable — keep their original relative order. The SURD
/// decomposition (martínezsánchez2025, Fig. S2) ranks the specific informations and
/// takes consecutive increments; the paper is tie-robust because equal informations
/// yield a zero increment regardless of their order. Plain value sorting breaks that
/// invariant under any sub-resolution perturbation: differences far below numerical
/// resolution (e.g. Miri's deliberate few-ULP fuzzing of `log2`) reorder
/// would-be-tied terms, which then pair with a different neighbour in the hierarchy
/// and produce a different (and target-state-inconsistent) decomposition. Quantizing
/// the rank key makes the ranking invariant to perturbations far below `tol`, except
/// where a value lies on the boundary between two grid cells.
///
/// The quantized keys are finite, non-NaN floats, so the comparator is a genuine
/// total order (no `sort_by` total-order violation).
pub(crate) fn arg_sort_stable<T: RealField>(slice: &[T], tol: T) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..slice.len()).collect();
    indices.sort_by(|&a_index, &b_index| {
        let a_key = (slice[a_index] / tol).round();
        let b_key = (slice[b_index] / tol).round();
        a_key.partial_cmp(&b_key).unwrap_or(Ordering::Equal)
    });
    indices
}

/// Total mass of a joint table.
///
/// # Errors
/// `InvalidParameter` when the table has no target axis, when an axis has more than `1 / epsilon`
/// states, over which a running sum can stop growing, when a cell is negative or not finite, and
/// when the sum is not finite. `InvalidOperation` when the sum is below `1e-14`.
pub(crate) fn table_mass<T: RealField + FromPrimitive + Default>(
    table: &CausalTensor<T>,
) -> Result<T, CausalTensorError> {
    let invalid = |message: &str| CausalTensorError::InvalidParameter(message.to_string());
    if table.num_dim() == 0 {
        return Err(invalid("A joint table needs a target axis."));
    }
    if table
        .shape()
        .iter()
        .any(|&states| from_f64::<T>(states as f64) * T::epsilon() > T::one())
    {
        return Err(invalid(
            "An axis of the joint table has more states than the scalar type resolves.",
        ));
    }
    if table
        .as_slice()
        .iter()
        .any(|&cell| !cell.is_finite() || cell < T::zero())
    {
        return Err(invalid(
            "Every cell of a joint table must be finite and non-negative.",
        ));
    }
    let mass = marginal(table, &[])?.as_slice()[0];
    if !mass.is_finite() {
        return Err(invalid(
            "The cells of the joint table sum past the scalar range.",
        ));
    }
    if mass < from_f64(1e-14) {
        return Err(CausalTensorError::InvalidOperation);
    }
    Ok(mass)
}

/// The information leak `H(T | sources) / H(T)`, clamped to `[0, 1]`.
///
/// It is zero for a constant target: when `H(T)` is at most `1e-14` bits, or when a single entry
/// of the target marginal carries mass. The second test covers scalars whose rounding leaves
/// `H(T)` above that floor.
pub(crate) fn leak_fraction<T: RealField + FromPrimitive>(
    h_target: T,
    h_conditional: T,
    target_marginal: &CausalTensor<T>,
) -> T {
    let occupied = target_marginal
        .as_slice()
        .iter()
        .filter(|&&p| p > T::zero())
        .count();
    if occupied > 1 && h_target > from_f64(1e-14) {
        (h_conditional / h_target).clamp(T::zero(), T::one())
    } else {
        T::zero()
    }
}

/// Element-wise `joint / marginal` with broadcasting, where a zero marginal gives zero.
///
/// A marginal is zero only when every joint cell under it is, so the quotient there is `0 / 0`.
/// `CausalTensorMathExt::safe_div` also treats every marginal below the scalar's epsilon as zero,
/// which drops occupied states of a fine table at low precision.
pub(crate) fn div_or_zero<T: RealField + Default>(
    joint: &CausalTensor<T>,
    marginal: &CausalTensor<T>,
) -> Result<CausalTensor<T>, CausalTensorError> {
    let divisor = marginal
        .as_slice()
        .iter()
        .map(|&m| if m == T::zero() { T::one() } else { m })
        .collect();
    Ok(joint / &CausalTensor::new(divisor, marginal.shape().to_vec())?)
}

/// The smallest difference in information, in bits, that `T` resolves in a term weighted by
/// `weight`: `floor`, or sixteen epsilons of `T` times `weight` where that is larger.
pub(crate) fn resolution<T: RealField + FromPrimitive>(floor: f64, weight: T) -> T {
    let floor = from_f64(floor);
    let rounding = from_f64::<T>(16.0) * T::epsilon() * weight;
    if rounding > floor { rounding } else { floor }
}

fn from_f64<T: FromPrimitive>(value: f64) -> T {
    T::from_f64(value).expect("the constant is representable in every real scalar")
}

/// Sums out every axis of `p` that is not listed in `keep`.
///
/// The kept axes retain their relative order. When `keep` lists every axis the tensor is
/// returned unchanged; `sum_axes(&[])` would instead sum all elements into a scalar.
///
/// The axes are summed out one at a time, so the rounding error grows with the sum of their
/// extents. Summing them in one pass lets it grow with the product.
pub(crate) fn marginal<T: RealField + Default>(
    p: &CausalTensor<T>,
    keep: &[usize],
) -> Result<CausalTensor<T>, CausalTensorError> {
    let mut result = p.clone();
    // Last axis first, so the remaining axes keep their positions.
    for axis in (0..p.num_dim()).rev().filter(|axis| !keep.contains(axis)) {
        result = result.sum_axes(&[axis])?;
    }
    Ok(result)
}

/// Generates all unique combinations of `r` elements from a given `pool`.
///
/// This is a Rust implementation of the logic found in Python's `itertools.combinations`.
///
/// # Panics
/// Panics if `r` is greater than the number of items in `pool`.
pub(crate) fn combinations<T: Copy>(pool: &[T], r: usize) -> Vec<Vec<T>> {
    if r > pool.len() {
        panic!("Cannot choose r elements from a pool smaller than r.");
    }
    if r == 0 {
        return vec![vec![]];
    }

    let mut result = Vec::new();
    let mut indices: Vec<usize> = (0..r).collect();

    loop {
        result.push(indices.iter().map(|&i| pool[i]).collect());

        let mut i = r - 1;
        loop {
            indices[i] += 1;
            if indices[i] < pool.len() - (r - 1 - i) {
                for j in (i + 1)..r {
                    indices[j] = indices[j - 1] + 1;
                }
                break;
            }
            if i == 0 {
                return result;
            }
            i -= 1;
        }
    }
}

/// Calculates the Shannon entropy H(X) over a set of variables.
///
/// The input tensor `p` is assumed to be a joint probability distribution.
/// This function computes the entropy of the marginal distribution over the specified `axes`.
pub fn entropy_nvars<T: RealField + FromPrimitive + Default>(
    p: &CausalTensor<T>,
    axes: &[usize],
) -> Result<T, CausalTensorError> {
    let marginal = marginal(p, axes)?;
    entropy(marginal.as_slice(), &EntropyConfig::bits()).map_err(stats_error)
}

fn stats_error(error: StatsError) -> CausalTensorError {
    CausalTensorError::InvalidParameter(error.to_string())
}

/// Calculates the conditional Shannon entropy H(X | Y).
///
/// Uses the formula: H(X | Y) = H(X, Y) - H(Y).
pub fn cond_entropy<T: RealField + FromPrimitive + Default>(
    p: &CausalTensor<T>,
    target_axes: &[usize],
    cond_axes: &[usize],
) -> Result<T, CausalTensorError> {
    let mut joint_axes = target_axes.to_vec();
    joint_axes.extend_from_slice(cond_axes);
    joint_axes.sort();
    joint_axes.dedup();

    let h_xy = entropy_nvars(p, &joint_axes)?;
    let h_y = entropy_nvars(p, cond_axes)?;

    Ok(h_xy - h_y)
}
