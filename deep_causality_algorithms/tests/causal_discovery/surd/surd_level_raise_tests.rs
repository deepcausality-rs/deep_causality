/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algorithms::causal_discovery::surd::{
    MaxOrder, SurdResult, surd_states, surd_states_cdl,
};
use deep_causality_tensor::CausalTensor;

// A combination of order `M` whose specific information lies below the largest value of order
// `M - 1` adds no information: it takes the value zero in the sorted order and receives no
// increment (martínezsánchez2025, Supplementary Materials, Eq. S9).
//
// The construction below makes that happen: T is almost perfectly determined by S1 (large
// single-variable specific information), while S2 and S3 are only weakly coupled to T, so the
// pair {S2, S3} lands below the strong S1 term at both target states.

fn strong_single_weak_higher_order() -> Vec<f64> {
    let mut data = vec![0.001_f64; 16];
    let idx = |t: usize, s1: usize, s2: usize, s3: usize| ((t * 2 + s1) * 2 + s2) * 2 + s3;
    // T tracks S1 almost perfectly (strong unique S1 information).
    data[idx(0, 0, 0, 0)] += 0.20;
    data[idx(0, 0, 1, 1)] += 0.20;
    data[idx(0, 0, 1, 0)] += 0.05;
    data[idx(1, 1, 0, 0)] += 0.20;
    data[idx(1, 1, 1, 1)] += 0.20;
    data[idx(1, 1, 0, 1)] += 0.05;
    // A pinch of noise keeps S2/S3 only weakly coupled to T.
    data[idx(0, 1, 0, 0)] += 0.02;
    data[idx(1, 0, 1, 1)] += 0.02;
    data
}

#[test]
fn test_level_raise_strong_single_weak_pairs() {
    let p_raw: CausalTensor<f64> =
        CausalTensor::new(strong_single_weak_higher_order(), vec![2, 2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // The decomposition must succeed and contain higher-order (3-variable) terms.
    assert!(!result.mutual_info().is_empty());
    assert!(result.mutual_info().keys().any(|k| k.len() == 3));

    // S1 carries the dominant information, so its mutual information is the
    // largest among the single-variable terms.
    let mi_s1 = *result.mutual_info().get(&vec![1]).unwrap();
    let mi_s2 = *result.mutual_info().get(&vec![2]).unwrap();
    let mi_s3 = *result.mutual_info().get(&vec![3]).unwrap();
    assert!(mi_s1 > mi_s2);
    assert!(mi_s1 > mi_s3);

    assert_pair_below_best_single_gets_no_increment(&result);
}

/// I(T; S2, S3) = 0.0886 bits lies far below I(T; S1) = 0.7127 bits, and at both target states the
/// specific information of {S2, S3} lies below that of S1. The pair therefore receives no
/// synergistic increment, and S1 keeps its unique one.
fn assert_pair_below_best_single_gets_no_increment(result: &SurdResult<f64>) {
    assert!((result.mutual_info()[&vec![2, 3]] - 0.088_576_797_776_776_46).abs() < 1e-10);
    assert!(!result.synergistic_info().contains_key(&vec![2, 3]));
    assert!(!result.causal_synergistic_states().contains_key(&vec![2, 3]));
    assert!((result.redundant_info()[&vec![1]] - 0.697_189_440_907_978_9).abs() < 1e-10);
    // Every increment together still accounts for I(T; S1, S2, S3).
    let parts: f64 = result
        .redundant_info()
        .values()
        .chain(result.synergistic_info().values())
        .sum();
    assert!((parts - result.mutual_info()[&vec![1, 2, 3]]).abs() < 1e-10);
}

#[test]
fn test_level_raise_strong_single_weak_pairs_cdl() {
    let opt: Vec<Option<f64>> = strong_single_weak_higher_order()
        .into_iter()
        .map(Some)
        .collect();
    let p_raw = CausalTensor::new(opt, vec![2, 2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();

    assert!(!result.mutual_info().is_empty());
    assert!(result.mutual_info().keys().any(|k| k.len() == 3));

    let mi_s1 = *result.mutual_info().get(&vec![1]).unwrap();
    let mi_s2 = *result.mutual_info().get(&vec![2]).unwrap();
    let mi_s3 = *result.mutual_info().get(&vec![3]).unwrap();
    assert!(mi_s1 > mi_s2);
    assert!(mi_s1 > mi_s3);

    assert_pair_below_best_single_gets_no_increment(&result);
}
