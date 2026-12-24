/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::causal_discovery::surd::surd_utils;
use crate::causal_discovery::surd::{MaxOrder, SurdResult};
use alloc::collections::BTreeMap;
use alloc::{vec, vec::Vec};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensorError;
use deep_causality_tensor::CausalTensorMathExt;
use deep_causality_tensor::{CausalTensor, Tensor};

#[cfg(feature = "parallel")]
use rayon::prelude::*;

/// Decomposes mutual information into its Synergistic, Unique, and Redundant components
/// for each state of the target variable, based on the SURD-states algorithm.
///
/// The surd_states algorithm, being based on information theory, fundamentally operates on
/// probability distributions of discrete random variables. If the input data is continuous, it
/// must be discretized into bins to form the joint probability distribution that
/// the algorithm consumes. You may  employed a uniform partition based method on the values on the data.
///
/// This is a Rust port of the SURD-states algorithm described in the paper
/// "Observational causality by states and interaction type for scientific discovery"
/// (martínezsánchez2025). Equation numbers below refer to its Supplementary Materials.
///
/// The algorithm is generic over the precision type `T: RealField`, so it runs at any
/// supported precision (`f32`, `f64`, `Float106`, …) without code change.
///
/// The algorithm follows these main steps:
/// 1.  **Pre-processing**: The input table is normalized to sum to one.
/// 2.  **Information Leak Calculation**: The causality leak, representing the influence of unobserved
///     variables, is calculated as `H(Q_f|Q) / H(Q_f)`. It is zero when `H(Q_f)` is zero.
/// 3.  **Specific Mutual Information**: For every combination `i` of source variables and every
///     target state `t`, the specific mutual information
///     `ı̃_i(t) = Σ_{q_i} p(q_i|t) · log2( p(t|q_i) / p(t) )` is calculated (Eq. S6).
/// 4.  **Ordering**: For each target state `t`, the specific informations are sorted in ascending
///     order. A combination of order `M` whose value lies below the largest value of order `M-1`
///     adds no information and takes the value zero (Eq. S9), which places it at the start of the
///     order.
/// 5.  **Increments**: Consecutive differences of the sorted values, weighted by `p(t)`, are the
///     information increments. An increment at a single variable is redundant among the variables
///     at and above it in the order (Eq. S7), or unique when that variable is the last single one
///     (Eq. S8). An increment at a combination of two or more variables is synergistic (Eq. S9).
/// 6.  **State Maps**: Each non-zero increment is resolved over the source states. With `i` the
///     combination the increment belongs to and `k` its predecessor in the order, a source state
///     contributes `p(t, q) · log2( p(t|q_i) / p(t|q_k) )`, with `p(t)` in place of `p(t|q_k)`
///     when the increment has no predecessor. A positive log ratio is causal, a negative one
///     non-causal (Eqs. S17, S19, S22, S24, S27, S29).
/// 7.  **Aggregation**: Increments are summed over all target states (Eq. S10).
///
/// # State maps
/// Every state map has the shape `[target_states, states of v1, states of v2, ...]`, where
/// `v1 < v2 < ...` are the variables of the map's key. The key of a redundant map lists the
/// variables sharing the increment, the key of a unique map is the single variable, and the key
/// of a synergistic map is the combination. Source variables outside the key are summed out. A
/// target state with no increment for a key holds zeros.
///
/// For every key and every target state, the sum of the causal and the non-causal map over all
/// source states equals that target state's contribution to the aggregate increment.
///
/// # Performance
/// 1.  **Algorithmic Capping**: The `max_order` parameter limits the analysis to combinations of at
///     most `k` variables, changing the complexity from exponential `O(2^N)` to polynomial `O(N^k)`.
/// 2.  **Parallel Execution**: When compiled with the `parallel` feature flag, the per-target-state
///     decomposition runs in parallel using the `rayon` crate.
///
/// # Arguments
/// * `p_raw` - A `CausalTensor` representing the joint probability distribution.
///   **Crucially, this must be a joint probability distribution of discrete, binned data.**
///   The first dimension (axis 0) must correspond to the target variable. The target and the
///   sources may each have a different number of states.
/// * `max_order` - An enum specifying the maximum order of interactions to compute.
///
/// # Returns
/// A `Result` containing a `SurdResult` struct with the full decomposition, including
/// separate causal (positive) and non-causal (negative) state-dependent maps.
///
/// # Examples
///
/// ```
/// use deep_causality_algorithms::causal_discovery::surd::{surd_states, MaxOrder};
/// use deep_causality_tensor::CausalTensor;
///
/// // Create a joint probability distribution for a target and 2 source variables.
/// // Shape: [target_states, source1_states, source2_states] = [2, 2, 2]
/// let data = vec![
///     0.1, 0.2, // P(T=0, S1=0, S2=0), P(T=0, S1=0, S2=1)
///     0.0, 0.2, // P(T=0, S1=1, S2=0), P(T=0, S1=1, S2=1)
///     0.3, 0.0, // P(T=1, S1=0, S2=0), P(T=1, S1=0, S2=1)
///     0.1, 0.1, // P(T=1, S1=1, S2=0), P(T=1, S1=1, S2=1)
/// ];
/// let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
///
/// // Perform a full decomposition (k=N=2)
/// let full_result = surd_states(&p_raw, MaxOrder::Max).unwrap();
///
/// // Check some results (synergistic info for pair {1, 2})
/// assert!(full_result.synergistic_info().get(&vec![1, 2]).is_some());
///
/// // Perform a partial, pairwise decomposition (k=2)
/// // This is equivalent to MaxOrder::Max for N=2, but demonstrates the API.
/// let partial_result = surd_states(&p_raw, MaxOrder::Min).unwrap();
/// assert!(partial_result.synergistic_info().get(&vec![1, 2]).is_some());
/// ```
pub fn surd_states<T>(
    p_raw: &CausalTensor<T>,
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
    // `ravel` reads through the strides, so a permuted view keeps its axes.
    let mut p_data = p_raw.clone().ravel().into_vec();
    let total_sum: T = p_data.iter().copied().fold(zero, |acc, v| acc + v);
    if total_sum.abs() < eps {
        return Err(CausalTensorError::InvalidOperation);
    }
    p_data.iter_mut().for_each(|x| *x /= total_sum);
    let p = CausalTensor::new(p_data, p_raw.shape().to_vec())?;

    let n_total_dims = p.num_dim();
    let n_vars = n_total_dims - 1;
    let agent_indices: Vec<usize> = (1..n_total_dims).collect();
    let k = max_order.get_k_max_order(n_vars)?;

    // --- 2. Calculate Information Leak ---
    let h = surd_utils::entropy_nvars(&p, &[0])?;
    let hc = surd_utils::cond_entropy(&p, &[0], &agent_indices)?;

    let info_leak = if h > eps {
        (hc / h).clamp(zero, one)
    } else {
        zero
    };

    surd_decompose(&p, k, info_leak)
}

/// Decomposes a normalized joint distribution `p` into redundant, unique and synergistic
/// increments over combinations of at most `k` source variables.
///
/// `p` must sum to one, with the target variable on axis 0. `info_leak` is stored in the result
/// unchanged.
pub(super) fn surd_decompose<T>(
    p: &CausalTensor<T>,
    k: usize,
    info_leak: T,
) -> Result<SurdResult<T>, CausalTensorError>
where
    T: RealField + FromPrimitive + Default + Send + Sync,
{
    let zero = T::zero();
    let n_total_dims = p.num_dim();
    let n_vars = n_total_dims - 1;
    let n_target_states = p.shape()[0];
    let agent_indices: Vec<usize> = (1..n_total_dims).collect();

    // --- 3. Compute Specific and Mutual Information ---
    let mut combs: Vec<Vec<usize>> = Vec::new();
    for i in 1..=k.min(n_vars) {
        let combinations_for_i = surd_utils::combinations(&agent_indices, i);
        combs.extend(combinations_for_i);
    }

    let p_s = p.sum_axes(&agent_indices)?;
    let p_sources = p.sum_axes(&[0])?;
    let mut is_map: BTreeMap<Vec<usize>, CausalTensor<T>> = BTreeMap::new();
    // p(T | j) for every combination j, shape [n_target_states, ...states of j].
    let mut cond_map: BTreeMap<Vec<usize>, CausalTensor<T>> = BTreeMap::new();
    for j_comb in &combs {
        let noj: Vec<usize> = agent_indices
            .iter()
            .filter(|&ax| !j_comb.contains(ax))
            .cloned()
            .collect();

        // p(T, j) - marginal distribution of target and the current combination of sources
        let p_as = if noj.is_empty() {
            p.clone() // Workaround for CausalTensor::sum_axes(&[]) returning scalar
        } else {
            p.sum_axes(&noj)?
        };

        // p(j) - marginal distribution of the current combination of sources
        let noj_mapped: Vec<usize> = noj.iter().map(|ax| ax - 1).collect();

        let p_j = if noj_mapped.is_empty() {
            p_sources.clone() // Workaround for CausalTensor::sum_axes(&[]) returning scalar
        } else {
            p_sources.sum_axes(&noj_mapped)?
        };

        // p(T | j) = p(T, j) / p(j). The source axes are the trailing axes of p(T, j), so
        // trailing-aligned broadcasting pairs p(j) with them.
        let p_s_a = p_as.safe_div(&p_j)?;

        // p(T) as [n_target_states, 1, ..., 1]: broadcasting aligns trailing axes, so the
        // target axis has to be named explicitly to divide and subtract along axis 0.
        let mut broadcast_shape = vec![1; p_as.num_dim()];
        if !broadcast_shape.is_empty() {
            broadcast_shape[0] = p_s.shape()[0];
        }
        let p_s_reshaped = p_s.reshape(&broadcast_shape)?;

        // p(j | T) = p(T, j) / p(T)
        let p_a_s = p_as.safe_div(&p_s_reshaped)?;

        // surd_log2 returns 0.0 for inputs of 0.0, preventing NaN and Inf.
        let log_diff = p_s_a.surd_log2()? - p_s_reshaped.surd_log2()?;
        let specific_info_map = &p_a_s * &log_diff;

        // Sum over agent dimensions corresponding to j_comb.
        // The specific_info_map has shape [n_target_states, agent_dim1, agent_dim2, ...]
        // The dimensions corresponding to the variables in j_comb are now re-indexed from 1.
        let dims_to_sum_for_j_comb: Vec<usize> = (1..=j_comb.len()).collect();
        let sum_axes = specific_info_map.sum_axes(&dims_to_sum_for_j_comb)?;

        let ravel = sum_axes.ravel();
        is_map.insert(j_comb.clone(), ravel);
        cond_map.insert(j_comb.clone(), p_s_a);
    }

    let mi: BTreeMap<Vec<usize>, T> = is_map
        .iter()
        .map(|(key, v)| {
            let prod = v * &p_s;
            let sum = prod.as_slice().iter().copied().fold(zero, |acc, x| acc + x);
            Ok((key.clone(), sum))
        })
        .collect::<Result<_, CausalTensorError>>()?;

    // --- 4. Main Decomposition Loop ---
    let analyze =
        |t: usize| analyze_single_target_state(t, n_vars, &combs, &is_map, &cond_map, &p_s, p);
    let results_per_target: Vec<_> = {
        #[cfg(feature = "parallel")]
        {
            (0..n_target_states)
                .into_par_iter()
                .map(analyze)
                .collect::<Result<Vec<_>, _>>()?
        }
        #[cfg(not(feature = "parallel"))]
        {
            (0..n_target_states)
                .map(analyze)
                .collect::<Result<Vec<_>, _>>()?
        }
    };

    // --- 5. Merge results from all target states ---
    let mut i_r = BTreeMap::new();
    let mut i_s = BTreeMap::new();
    let mut rd_states = StateMapRows::new();
    let mut un_states = StateMapRows::new();
    let mut sy_states = StateMapRows::new();

    for (t, result) in results_per_target.into_iter().enumerate() {
        for (key, v) in result.i_r {
            *i_r.entry(key).or_insert(zero) += v;
        }
        for (key, v) in result.i_s {
            *i_s.entry(key).or_insert(zero) += v;
        }
        rd_states.place(t, n_target_states, result.rd_states);
        un_states.place(t, n_target_states, result.un_states);
        sy_states.place(t, n_target_states, result.sy_states);
    }

    // --- 6. Finalize State-Dependent Maps ---
    let (causal_redundant_states, non_causal_redundant_states) = rd_states.into_tensors(p)?;
    let (causal_unique_states, non_causal_unique_states) = un_states.into_tensors(p)?;
    let (causal_synergistic_states, non_causal_synergistic_states) = sy_states.into_tensors(p)?;

    Ok(SurdResult::new(
        i_r,
        i_s,
        mi,
        info_leak,
        causal_redundant_states,
        causal_unique_states,
        causal_synergistic_states,
        non_causal_redundant_states,
        non_causal_unique_states,
        non_causal_synergistic_states,
    ))
}

/// The state-resolved form of one information increment at one target state: row-major values
/// over the states of the variables in the map's key.
struct StateIncrements<T> {
    causal: Vec<T>,
    non_causal: Vec<T>,
}

/// Causal and non-causal state maps of one kind (redundant, unique or synergistic) while their
/// target-state rows are being collected. Each value holds `n_target_states` rows.
struct StateMapRows<T> {
    causal: BTreeMap<Vec<usize>, Vec<T>>,
    non_causal: BTreeMap<Vec<usize>, Vec<T>>,
}

impl<T> StateMapRows<T>
where
    T: RealField + Default,
{
    fn new() -> Self {
        Self {
            causal: BTreeMap::new(),
            non_causal: BTreeMap::new(),
        }
    }

    /// Writes the increments of target state `t` into row `t` of their maps. Rows never written
    /// stay zero.
    fn place(
        &mut self,
        t: usize,
        n_target_states: usize,
        increments: BTreeMap<Vec<usize>, StateIncrements<T>>,
    ) {
        for (key, increment) in increments {
            let row_len = increment.causal.len();
            let start = t * row_len;
            self.causal
                .entry(key.clone())
                .or_insert_with(|| vec![T::zero(); n_target_states * row_len])
                [start..start + row_len]
                .copy_from_slice(&increment.causal);
            self.non_causal
                .entry(key)
                .or_insert_with(|| vec![T::zero(); n_target_states * row_len])
                [start..start + row_len]
                .copy_from_slice(&increment.non_causal);
        }
    }

    /// Converts the collected rows into tensors of shape `[target_states, ...states of the key]`.
    #[allow(clippy::type_complexity)]
    fn into_tensors(
        self,
        p: &CausalTensor<T>,
    ) -> Result<
        (
            BTreeMap<Vec<usize>, CausalTensor<T>>,
            BTreeMap<Vec<usize>, CausalTensor<T>>,
        ),
        CausalTensorError,
    > {
        let to_tensors = |maps: BTreeMap<Vec<usize>, Vec<T>>| {
            maps.into_iter()
                .map(|(key, data)| {
                    let mut shape = Vec::with_capacity(key.len() + 1);
                    shape.push(p.shape()[0]);
                    shape.extend(key.iter().map(|&var| p.shape()[var]));
                    Ok((key, CausalTensor::new(data, shape)?))
                })
                .collect::<Result<BTreeMap<_, _>, CausalTensorError>>()
        };
        Ok((to_tensors(self.causal)?, to_tensors(self.non_causal)?))
    }
}

/// A private struct to hold the results of analyzing a single target state.
struct PerTargetStateResults<T> {
    i_r: BTreeMap<Vec<usize>, T>,
    i_s: BTreeMap<Vec<usize>, T>,
    rd_states: BTreeMap<Vec<usize>, StateIncrements<T>>,
    un_states: BTreeMap<Vec<usize>, StateIncrements<T>>,
    sy_states: BTreeMap<Vec<usize>, StateIncrements<T>>,
}

fn analyze_single_target_state<T>(
    t: usize,
    n_vars: usize,
    combs: &[Vec<usize>],
    is_map: &BTreeMap<Vec<usize>, CausalTensor<T>>,
    cond_map: &BTreeMap<Vec<usize>, CausalTensor<T>>,
    p_s: &CausalTensor<T>,
    p: &CausalTensor<T>,
) -> Result<PerTargetStateResults<T>, CausalTensorError>
where
    T: RealField + FromPrimitive + Default + Send + Sync,
{
    let zero = T::zero();
    // Numerical-zero floor for classifying information increments. The `info`
    // values are differenced `log2`-derived sums: under native f64 an exactly-zero
    // increment lands within 1e-14, so the tight floor correctly drops it. Miri
    // intentionally perturbs `log2` by a few ULP, drifting those zero increments
    // up to ~1e-13 and past the tight floor, which would misclassify them into a
    // state map. Relax the floor under Miri only; native precision is unchanged.
    #[cfg(not(miri))]
    let eps = <T as FromPrimitive>::from_f64(1e-14).expect("1e-14 is representable in RealField");
    #[cfg(miri)]
    let eps = <T as FromPrimitive>::from_f64(1e-9).expect("1e-9 is representable in RealField");

    // Resolution at which specific informations are ranked. Differences below
    // `rank_tol` are treated as ties (see `arg_sort_stable`), making the
    // redundant→unique→synergistic ordering invariant to sub-resolution noise.
    let rank_tol =
        <T as FromPrimitive>::from_f64(1e-9).expect("1e-9 is representable in RealField");

    let mut i_r = BTreeMap::new();
    let mut i_s = BTreeMap::new();
    let mut rd_states = BTreeMap::new();
    let mut un_states = BTreeMap::new();
    let mut sy_states = BTreeMap::new();

    let i1_values: Vec<T> = combs.iter().map(|c| is_map[c].as_slice()[t]).collect();
    let i1_sorted_indices = surd_utils::arg_sort_stable(&i1_values, rank_tol);

    let lab: Vec<&Vec<usize>> = i1_sorted_indices.iter().map(|&i| &combs[i]).collect();
    let mut i1_sorted: Vec<T> = i1_sorted_indices.iter().map(|&i| i1_values[i]).collect();
    let lens: Vec<usize> = lab.iter().map(|l| l.len()).collect();
    // Marks the combinations whose value was replaced by zero below.
    let mut excluded = vec![false; lab.len()];

    if let Some(&max_len) = lens.iter().max() {
        for l in 1..max_len {
            // Largest value among the entries whose label length is exactly `l`.
            let max_prev_level = i1_sorted
                .iter()
                .zip(&lens)
                .filter(|&(_, &len)| len == l)
                .map(|(&val, _)| val)
                .fold(None, |acc: Option<T>, v| match acc {
                    None => Some(v),
                    Some(a) => Some(if v > a { v } else { a }),
                });
            if let Some(max_prev_level) = max_prev_level {
                // A combination of order `l + 1` below the best combination of order `l`
                // contributes no increment (Eq. S9).
                i1_sorted
                    .iter_mut()
                    .zip(excluded.iter_mut())
                    .zip(&lens)
                    .filter(|&(_, &len)| len == l + 1)
                    .for_each(|((val, flag), _)| {
                        if *val < max_prev_level {
                            *val = zero;
                            *flag = true;
                        }
                    });
            }
        }
    }

    let new_sorted_indices = surd_utils::arg_sort_stable(&i1_sorted, rank_tol);
    let final_i1: Vec<T> = new_sorted_indices.iter().map(|&i| i1_sorted[i]).collect();
    let final_lab: Vec<&Vec<usize>> = new_sorted_indices.iter().map(|&i| lab[i]).collect();
    let final_excluded: Vec<bool> = new_sorted_indices.iter().map(|&i| excluded[i]).collect();
    let di_values = surd_utils::diff(&final_i1);

    // The single variables not yet passed in the order: an increment at a single variable is
    // shared by exactly these.
    let mut red_vars: Vec<usize> = (1..=n_vars).collect();

    for (i, ll) in final_lab.iter().enumerate() {
        let p_target = p_s.as_slice()[t];
        let info = di_values[i] * p_target;

        let red_key = red_vars.clone();
        if ll.len() == 1 {
            // The variable leaves the shared set whether or not its increment is recorded.
            red_vars.retain(|&v| v != ll[0]);
        }

        if info.abs() < eps {
            continue;
        }

        // The increment is measured against the preceding entry of the order. An excluded entry
        // stands at value zero, the same level as no entry at all, so the baseline is p(t).
        let prev_ll: Option<&[usize]> = if i == 0 || final_excluded[i - 1] {
            None
        } else {
            Some(final_lab[i - 1].as_slice())
        };

        if ll.len() > 1 {
            // Synergistic states
            let increments = state_increments(p, cond_map, p_target, t, ll, prev_ll, ll)?;
            sy_states.insert((*ll).clone(), increments);
            *i_s.entry((*ll).clone()).or_insert(zero) += info;
        } else {
            let increments = state_increments(p, cond_map, p_target, t, ll, prev_ll, &red_key)?;
            if red_key.len() == 1 {
                // The last single variable of the order: its increment is UNIQUE.
                un_states.insert(red_key.clone(), increments);
            } else {
                // Lower-ordered single variables: the increment is REDUNDANT among `red_key`.
                rd_states.insert(red_key.clone(), increments);
            }
            // Aggregate calculation for I_R
            *i_r.entry(red_key).or_insert(zero) += info;
        }
    }

    Ok(PerTargetStateResults {
        i_r,
        i_s,
        rd_states,
        un_states,
        sy_states,
    })
}

/// Resolves one information increment at target state `t` over the source states.
///
/// With `i = current_vars` and `k = prev_vars`, a joint source state contributes
/// `p(t, q) · log2( p(t|q_i) / p(t|q_k) )`, where `p(t)` replaces `p(t|q_k)` when `prev_vars` is
/// `None`. Positive contributions accumulate in the causal map and negative ones in the non-causal
/// map; both are indexed by the states of `output_vars`, and every other variable is summed out
/// (martínezsánchez2025, Supplementary Materials, Eqs. S17, S19, S22, S24, S27, S29).
///
/// # Arguments
/// * `p` - The normalized joint probability distribution.
/// * `cond_map` - `p(T | j)` for every source combination `j`, target on axis 0.
/// * `p_target` - `p(t)`.
/// * `t` - The index of the target state.
/// * `current_vars` - The combination the increment belongs to.
/// * `prev_vars` - The combination preceding it in the sorted order, if any.
/// * `output_vars` - The variables indexing the maps, ascending. Contains `current_vars`.
fn state_increments<T>(
    p: &CausalTensor<T>,
    cond_map: &BTreeMap<Vec<usize>, CausalTensor<T>>,
    p_target: T,
    t: usize,
    current_vars: &[usize],
    prev_vars: Option<&[usize]>,
    output_vars: &[usize],
) -> Result<StateIncrements<T>, CausalTensorError>
where
    T: RealField + FromPrimitive + Default + Send + Sync,
{
    let zero = T::zero();
    // Same convention as `surd_log2`: the logarithm of zero is zero.
    let log2 = |v: T| if v > zero { v.log2() } else { zero };

    // The variables the weight p(t, ·) ranges over, ascending.
    let mut involved: Vec<usize> = output_vars.to_vec();
    involved.extend_from_slice(prev_vars.unwrap_or(&[]));
    involved.sort_unstable();
    involved.dedup();
    let dims: Vec<usize> = involved.iter().map(|&var| p.shape()[var]).collect();

    // p(t, involved): slicing the target axis shifts every source axis down by one.
    let involved_axes: Vec<usize> = involved.iter().map(|&var| var - 1).collect();
    let weights = surd_utils::marginal(&p.slice(0, t)?, &involved_axes)?;

    // Positions, within `involved`, of the axes each sub-combination is indexed by.
    let positions_of = |vars: &[usize]| -> Vec<usize> {
        involved
            .iter()
            .enumerate()
            .filter(|(_, var)| vars.contains(var))
            .map(|(position, _)| position)
            .collect()
    };
    let project = |coords: &[usize], positions: &[usize]| -> usize {
        positions
            .iter()
            .fold(0, |flat, &pos| flat * dims[pos] + coords[pos])
    };
    let n_states =
        |positions: &[usize]| -> usize { positions.iter().map(|&pos| dims[pos]).product() };

    let current_positions = positions_of(current_vars);
    let current_row = t * n_states(&current_positions);
    let current_cond = cond_map[current_vars].as_slice();

    // (positions, row offset, p(t | ·)) of the predecessor, when there is one.
    let previous = prev_vars.map(|vars| {
        let positions = positions_of(vars);
        let row = t * n_states(&positions);
        (positions, row, cond_map[vars].as_slice())
    });

    let output_positions = positions_of(output_vars);
    let output_len = n_states(&output_positions);
    let mut causal = vec![zero; output_len];
    let mut non_causal = vec![zero; output_len];

    let mut coords = vec![0usize; dims.len()];
    for &weight in weights.as_slice() {
        if weight > zero {
            let baseline = match &previous {
                Some((positions, row, cond)) => cond[row + project(&coords, positions)],
                None => p_target,
            };
            let log_ratio = log2(current_cond[current_row + project(&coords, &current_positions)])
                - log2(baseline);
            let cell = project(&coords, &output_positions);
            if log_ratio > zero {
                causal[cell] += weight * log_ratio;
            } else {
                non_causal[cell] += weight * log_ratio;
            }
        }

        // Advance the row-major multi-index.
        for axis in (0..dims.len()).rev() {
            coords[axis] += 1;
            if coords[axis] < dims[axis] {
                break;
            }
            coords[axis] = 0;
        }
    }

    Ok(StateIncrements { causal, non_causal })
}
