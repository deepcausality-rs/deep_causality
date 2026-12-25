/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::causal_discovery::surd::surd_algo::surd_decompose;
use crate::causal_discovery::surd::surd_utils::surd_utils_cdl;
use crate::causal_discovery::surd::{MaxOrder, SurdResult};
use alloc::vec::Vec;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

/// Decomposes mutual information into its Synergistic, Unique, and Redundant components
/// for each state of the target variable, based on the SURD-states algorithm, for a joint table
/// whose cells are `Option<T>`.
///
/// It is generic over the precision type `T: RealField`, so it runs at any supported precision
/// (`f32`, `f64`, `Float106`, …) without code change.
///
/// The algorithm follows these main steps:
/// 1.  **Pre-processing**: The `Some` cells are normalized to sum to one.
/// 2.  **Information Leak Calculation**: The causality leak, representing the influence of unobserved
///     variables, is calculated as `H(Q_f|Q) / H(Q_f)` over the `Some` cells.
/// 3.  **Decomposition**: The table is decomposed exactly as in [`surd_states`], which documents
///     the steps and the shape of the state maps.
///
/// [`surd_states`]: crate::causal_discovery::surd::surd_states
///
/// # None Value Handling
/// A `None` cell carries no probability mass: it is left out of the normalization and of every
/// marginal, and it contributes nothing to any information term. A table without `None` cells
/// yields the same result as [`surd_states`] on the same values.
///
/// # Arguments
/// * `p_raw` - A `CausalTensor<Option<T>>` representing the joint probability distribution.
///   **Crucially, this must be a joint probability distribution of discrete, binned data.**
///   The first dimension (axis 0) must correspond to the target variable.
/// * `max_order` - An enum specifying the maximum order of interactions to compute.
///
/// # Returns
/// A `Result` containing a `SurdResult` struct with the full decomposition, including
/// separate causal (positive) and non-causal (negative) state-dependent maps.
///
/// # Examples
///
/// ```
/// use deep_causality_algorithms::causal_discovery::surd::{surd_states_cdl, MaxOrder};
/// use deep_causality_tensor::CausalTensor;
///
/// // Create a joint probability distribution for a target and 2 source variables with missing data.
/// // Shape: [target_states, source1_states, source2_states] = [2, 2, 2]
/// let data = vec![
///     Some(0.1), Some(0.2), // P(T=0, S1=0, S2=0), P(T=0, S1=0, S2=1)
///     None,      Some(0.2), // P(T=0, S1=1, S2=0) is missing, P(T=0, S1=1, S2=1)
///     Some(0.3), None,      // P(T=1, S1=0, S2=0), P(T=1, S1=0, S2=1) is missing
///     Some(0.1), Some(0.1), // P(T=1, S1=1, S2=0), P(T=1, S1=1, S2=1)
/// ];
/// let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
///
/// // Perform a full decomposition (k=N=2)
/// let full_result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
///
/// // Check some results (synergistic info for pair {1, 2})
/// assert!(full_result.synergistic_info().get(&vec![1, 2]).is_some());
///
/// // Perform a partial, pairwise decomposition (k=2)
/// // This is equivalent to MaxOrder::Max for N=2, but demonstrates the API.
/// let partial_result = surd_states_cdl(&p_raw, MaxOrder::Min).unwrap();
/// assert!(partial_result.synergistic_info().get(&vec![1, 2]).is_some());
/// ```
pub fn surd_states_cdl<T>(
    p_raw: &CausalTensor<Option<T>>,
    max_order: MaxOrder,
) -> Result<SurdResult<T>, CausalTensorError>
where
    T: RealField + FromPrimitive + Default + Send + Sync,
{
    if p_raw.is_empty() {
        return Err(CausalTensorError::EmptyTensor);
    }

    let zero = T::zero();
    let one = T::one();
    let eps = <T as FromPrimitive>::from_f64(1e-14).expect("1e-14 is representable in RealField");

    // --- 1. Pre-processing: Normalize the probability distribution ---
    // `ravel` reads through the strides, so a permuted view keeps its axes, and its entries are
    // summed in the order of its shape.
    let cells = p_raw.clone().ravel().into_vec();
    // Sum only Some values for normalization
    let total_sum: T = cells.iter().filter_map(|&x| x).fold(zero, |acc, v| acc + v);
    if total_sum.abs() < eps {
        return Err(CausalTensorError::InvalidOperation);
    }

    let p_data: Vec<Option<T>> = cells
        .into_iter()
        .map(|x| x.map(|val| val / total_sum))
        .collect();
    let p = CausalTensor::new(p_data, p_raw.shape().to_vec())?;

    let n_total_dims = p.num_dim();
    let n_vars = n_total_dims - 1;
    let agent_indices: Vec<usize> = (1..n_total_dims).collect();
    let k = max_order.get_k_max_order(n_vars)?;

    // --- 2. Calculate Information Leak ---
    let h = surd_utils_cdl::entropy_nvars_cdl(&p, &[0])?;
    let hc = surd_utils_cdl::cond_entropy_cdl(&p, &[0], &agent_indices)?;

    let info_leak = if h > eps {
        (hc / h).clamp(zero, one)
    } else {
        zero
    };

    // --- 3. Decompose ---
    // A `None` cell carries no probability mass, so the decomposition runs on the same table
    // with every `None` at zero.
    let dense: Vec<T> = p
        .as_slice()
        .iter()
        .map(|cell| cell.unwrap_or(zero))
        .collect();
    let dense = CausalTensor::new(dense, p.shape().to_vec())?;

    surd_decompose(&dense, k, info_leak)
}
