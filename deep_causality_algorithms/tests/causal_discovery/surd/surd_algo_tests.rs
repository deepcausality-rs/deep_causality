/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algorithms::causal_discovery::surd::{MaxOrder, surd_states};
use deep_causality_tensor::{CausalTensor, CausalTensorError};

// A small tolerance for floating point comparisons.
const TOLERANCE: f64 = 1e-10;

#[test]
fn test_empty_tensor() {
    // A tensor with a 0 in its shape has zero elements.
    let p_raw: CausalTensor<f64> = CausalTensor::new(vec![], vec![0]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max);
    // The surd_states function should identify this as an empty tensor.
    assert!(matches!(result, Err(CausalTensorError::EmptyTensor)));
}

#[test]
fn test_zero_probability_tensor() {
    let p_raw: CausalTensor<f64> = CausalTensor::new(vec![0.0; 8], vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max);
    assert!(matches!(result, Err(CausalTensorError::InvalidOperation)));
}

#[test]
fn test_invalid_max_order() {
    let p_raw: CausalTensor<f64> = CausalTensor::new(vec![0.125; 8], vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Some(3)); // k=3 > n_vars=2
    assert!(matches!(
        result,
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

/// Tests the example from the `surd_states` doc comment.
#[test]
fn test_doc_comment_example_full_decomposition() {
    let data = vec![
        0.1, 0.2, // P(T=0, S1=0, S2=0), P(T=0, S1=0, S2=1)
        0.0, 0.2, // P(T=0, S1=1, S2=0), P(T=0, S1=1, S2=1)
        0.3, 0.0, // P(T=1, S1=0, S2=0), P(T=1, S1=0, S2=1)
        0.1, 0.1, // P(T=1, S1=1, S2=0), P(T=1, S1=1, S2=1)
    ];
    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2]).unwrap();

    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // p(T) = [0.5, 0.5] and p(T | S1) = p(T): S1 alone says nothing about T.
    assert!(result.mutual_info()[&vec![1]].abs() < TOLERANCE);
    assert!((result.mutual_info()[&vec![2]] - 0.278_071_905_112_637_74).abs() < TOLERANCE);
    assert!((result.mutual_info()[&vec![1, 2]] - 0.4).abs() < TOLERANCE);

    // With S1 uninformative nothing is redundant; S2's information is unique to it.
    assert_eq!(result.redundant_info().len(), 1);
    assert!((result.redundant_info()[&vec![2]] - 0.278_071_905_112_637_74).abs() < TOLERANCE);

    // The remainder of I(T; S1, S2) is synergistic.
    assert_eq!(result.synergistic_info().len(), 1);
    assert!((result.synergistic_info()[&vec![1, 2]] - 0.121_928_094_887_362_17).abs() < TOLERANCE);

    // H(T | S1, S2) / H(T) = 0.6 / 1.
    assert!((result.info_leak() - 0.6).abs() < TOLERANCE);
}

/// `T = S1 xor S2` with an independent third source. The one bit is carried by the pair {1, 2},
/// so a decomposition capped at pairs holds all of it and computes no combination of three.
#[test]
fn test_partial_decomposition() {
    let data: Vec<f64> = (0..16)
        .map(|cell| {
            let (t, s1, s2) = (cell >> 3 & 1, cell >> 2 & 1, cell >> 1 & 1);
            if t == s1 ^ s2 { 0.125 } else { 0.0 }
        })
        .collect();
    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2, 2]).unwrap();

    let result = surd_states(&p_raw, MaxOrder::Min).unwrap();

    let keys: Vec<Vec<usize>> = result.mutual_info().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            vec![1],
            vec![1, 2],
            vec![1, 3],
            vec![2],
            vec![2, 3],
            vec![3]
        ]
    );
    assert!(result.redundant_info().is_empty());
    assert_eq!(result.synergistic_info().len(), 1);
    assert!((result.synergistic_info()[&vec![1, 2]] - 1.0).abs() < TOLERANCE);
    assert!(result.info_leak().abs() < TOLERANCE);
}

/// Test with a deterministic XOR-like distribution to check synergistic states.
#[test]
fn test_deterministic_synergy_case() {
    let data = vec![
        0.25, 0.0, // T=0, S1=0
        0.0, 0.25, // T=0, S1=1
        0.0, 0.25, // T=1, S1=0
        0.25, 0.0, // T=1, S1=1
    ];
    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // Info leak should be 0
    assert!(result.info_leak().abs() < TOLERANCE);

    // Neither source alone says anything about T, so there is no single-variable increment.
    assert!(result.redundant_info().is_empty());

    // All information is synergistic. I(T;S1,S2) = 1 bit.
    let synergy = result.synergistic_info().get(&vec![1, 2]).unwrap();
    assert!((synergy - 1.0).abs() < TOLERANCE);

    // Each of the four occupied states contributes 0.25 * log2(1 / 0.5) = 0.25 bits.
    let map = &result.causal_synergistic_states()[&vec![1, 2]];
    let expected = [0.25, 0.0, 0.0, 0.25, 0.0, 0.25, 0.25, 0.0];
    for (actual, expected) in map.as_slice().iter().zip(expected) {
        assert!((actual - expected).abs() < TOLERANCE);
    }
    assert!(result.causal_unique_states().is_empty());
    assert!(result.causal_redundant_states().is_empty());
}

/// Test with a distribution where T=S1 to check unique states.
#[test]
fn test_unique_information_case() {
    // T = S1, S2 is independent noise.
    // P(T=0, S1=0, S2=0) = 0.25, P(T=0, S1=0, S2=1) = 0.25 -> P(T=0,S1=0)=0.5
    // P(T=1, S1=1, S2=0) = 0.25, P(T=1, S1=1, S2=1) = 0.25 -> P(T=1,S1=1)=0.5
    // All other joint probabilities are 0.
    let data = vec![
        0.25, 0.25, // T=0, S1=0
        0.0, 0.0, // T=0, S1=1
        0.0, 0.0, // T=1, S1=0
        0.25, 0.25, // T=1, S1=1
    ];
    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // Info leak should be 0, as T is fully determined by S1.
    assert!(result.info_leak().abs() < TOLERANCE);

    // Check MI: I(T;S1) = 1 bit, I(T;S2) = 0 bits, I(T;S1,S2) = 1 bit.
    let mi_s1 = result.mutual_info().get(&vec![1]).unwrap();
    let mi_s2 = result.mutual_info().get(&vec![2]).unwrap();
    assert!((mi_s1 - 1.0).abs() < TOLERANCE);
    assert!(mi_s2.abs() < TOLERANCE);

    // The bit is unique to S1: 0.5 * log2(1 / 0.5) = 0.5 at each of T = S1 = 0 and T = S1 = 1.
    let map = &result.causal_unique_states()[&vec![1]];
    for (actual, expected) in map.as_slice().iter().zip([0.5, 0.0, 0.0, 0.5]) {
        assert!((actual - expected).abs() < TOLERANCE);
    }

    // Check that other state maps are empty.
    assert!(result.causal_synergistic_states().is_empty());
    assert!(result.causal_redundant_states().is_empty());
}

/// Test with a distribution where S1 and S2 provide redundant info about T.
#[test]
fn test_redundant_information_case() {
    // T = S1, and S2 is a noisy copy of S1.
    // This creates redundancy between S1 and S2.
    let data = vec![
        0.45, 0.05, 0.0, 0.0, // T=0, S1=0, S2=0/1 and T=0, S1=1, S2=0/1
        0.0, 0.0, 0.05, 0.45, // T=1, S1=0, S2=0/1 and T=1, S1=1, S2=0/1
    ];
    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // S1 determines T, and S2 is a copy of T that is wrong one time in ten. What S2 says,
    // 1 - H(0.1) bits, S1 says too; the other H(0.1) bits are unique to S1.
    assert!((result.redundant_info()[&vec![1, 2]] - 0.531_004_406_410_718_8).abs() < TOLERANCE);
    assert!((result.redundant_info()[&vec![1]] - 0.468_995_593_589_281_2).abs() < TOLERANCE);
    assert!(result.synergistic_info().is_empty());

    // Redundant map: 0.45 * log2(0.9 / 0.5) where S2 agrees with T, 0.05 * log2(0.1 / 0.5) where
    // it does not.
    let causal = &result.causal_redundant_states()[&vec![1, 2]];
    let non_causal = &result.non_causal_redundant_states()[&vec![1, 2]];
    assert!((causal.as_slice()[0] - 0.381_598_607_949_727_55).abs() < TOLERANCE);
    assert_eq!(non_causal.as_slice()[0], 0.0);
    assert_eq!(causal.as_slice()[1], 0.0);
    assert!((non_causal.as_slice()[1] + 0.116_096_404_744_368_12).abs() < TOLERANCE);
}

/// Three source variables that mostly copy the target. S1 and S2 enter the table symmetrically,
/// and every cell is positive.
#[test]
fn test_three_source_redundant_level_raising() {
    // T strongly correlated with S1 = S2 = S3 (redundant copies). A uniform floor
    // over all 16 cells guarantees full support (no zero marginals -> no
    // division-by-zero in the non-`Option` path), while extra mass on the
    // "all equal" cells creates genuine redundant + higher-order structure.
    let mut data = vec![0.02_f64; 16]; // uniform floor, full support
    // index = ((t*2 + s1)*2 + s2)*2 + s3
    let idx = |t: usize, s1: usize, s2: usize, s3: usize| ((t * 2 + s1) * 2 + s2) * 2 + s3;
    data[idx(0, 0, 0, 0)] += 0.30;
    data[idx(1, 1, 1, 1)] += 0.30;
    data[idx(0, 0, 0, 1)] += 0.04;
    data[idx(1, 1, 1, 0)] += 0.04;

    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // The weakest source is S3, so all three share exactly I(T; S3), and S1 and S2 share the
    // rest of what a single source says. Nothing is unique to either of them.
    let mi = result.mutual_info();
    assert!((mi[&vec![1]] - mi[&vec![2]]).abs() < TOLERANCE);
    assert!(mi[&vec![3]] < mi[&vec![1]]);
    let shared = result.redundant_info();
    assert_eq!(shared.len(), 2);
    assert!((shared[&vec![1, 2, 3]] - mi[&vec![3]]).abs() < TOLERANCE);
    assert!((shared[&vec![1, 2]] - (mi[&vec![1]] - mi[&vec![3]])).abs() < TOLERANCE);

    let parts: f64 = shared
        .values()
        .chain(result.synergistic_info().values())
        .sum();
    assert!((parts - mi[&vec![1, 2, 3]]).abs() < TOLERANCE);
}

/// Test with a distribution where T, S1, S2 are all independent.
#[test]
fn test_independent_case_full_leak() {
    // P(T), P(S1), P(S2) are all uniform (0.5/0.5)
    let data = vec![0.125; 8];
    let p_raw: CausalTensor<f64> = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states(&p_raw, MaxOrder::Max).unwrap();

    // Info leak should be 1.0
    assert!((result.info_leak() - 1.0).abs() < TOLERANCE);

    // All information terms should be 0
    assert_eq!(result.mutual_info().len(), 3);
    for val in result.mutual_info().values() {
        assert!(val.abs() < TOLERANCE);
    }
    assert!(result.redundant_info().is_empty());
    assert!(result.synergistic_info().is_empty());
}
