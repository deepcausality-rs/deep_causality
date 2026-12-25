/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algorithms::causal_discovery::surd::{MaxOrder, surd_states_cdl};
use deep_causality_tensor::{CausalTensor, CausalTensorError};

// A small tolerance for floating point comparisons.
const TOLERANCE: f64 = 1e-10;

#[test]
fn test_empty_tensor_cdl() {
    // A tensor with a 0 in its shape has zero elements.
    let p_raw: CausalTensor<Option<f64>> = CausalTensor::new(vec![], vec![0]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max);
    // The surd_states_cdl function should identify this as an empty tensor.
    assert!(matches!(result, Err(CausalTensorError::EmptyTensor)));
}

#[test]
fn test_zero_probability_tensor_cdl() {
    // All Some values are 0.0
    let p_raw = CausalTensor::new(vec![Some(0.0); 8], vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max);
    assert!(matches!(result, Err(CausalTensorError::InvalidOperation)));

    // All values are None
    let p_raw_none: CausalTensor<Option<f64>> =
        CausalTensor::new(vec![None; 8], vec![2, 2, 2]).unwrap();
    let result_none = surd_states_cdl(&p_raw_none, MaxOrder::Max);
    assert!(matches!(
        result_none,
        Err(CausalTensorError::InvalidOperation)
    ));

    // Mix of Some(0.0) and None
    let p_raw_mixed = CausalTensor::new(
        vec![
            Some(0.0),
            None,
            Some(0.0),
            None,
            Some(0.0),
            None,
            Some(0.0),
            None,
        ],
        vec![2, 2, 2],
    )
    .unwrap();
    let result_mixed = surd_states_cdl(&p_raw_mixed, MaxOrder::Max);
    assert!(matches!(
        result_mixed,
        Err(CausalTensorError::InvalidOperation)
    ));
}

/// Tests the example from the `surd_states_cdl` doc comment with None values.
#[test]
fn test_doc_comment_example_full_decomposition_cdl() {
    let data: Vec<Option<f64>> = vec![
        Some(0.1),
        Some(0.2), // P(T=0, S1=0, S2=0), P(T=0, S1=0, S2=1)
        None,
        Some(0.2), // P(T=0, S1=1, S2=0) is missing, P(T=0, S1=1, S2=1)
        Some(0.3),
        None, // P(T=1, S1=0, S2=0), P(T=1, S1=0, S2=1) is missing
        Some(0.1),
        Some(0.1), // P(T=1, S1=1, S2=0), P(T=1, S1=1, S2=1)
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();

    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();

    // The two `None` cells sit where the `surd_states` doc example has 0.0, and a `None` cell
    // carries no mass, so both examples decompose the same table.
    assert!(result.mutual_info()[&vec![1]].abs() < TOLERANCE);
    assert!((result.mutual_info()[&vec![2]] - 0.278_071_905_112_637_74).abs() < TOLERANCE);
    assert!((result.mutual_info()[&vec![1, 2]] - 0.4).abs() < TOLERANCE);

    assert_eq!(result.redundant_info().len(), 1);
    assert!((result.redundant_info()[&vec![2]] - 0.278_071_905_112_637_74).abs() < TOLERANCE);

    assert_eq!(result.synergistic_info().len(), 1);
    assert!((result.synergistic_info()[&vec![1, 2]] - 0.121_928_094_887_362_17).abs() < TOLERANCE);

    assert!((result.info_leak() - 0.6).abs() < TOLERANCE);
}

/// Two complementary cells of a uniform 2x2x2x2 table are missing: (T=0, S=101) and (T=1, S=011).
/// The sources determine T in the two states whose partner is missing and nowhere else.
#[test]
fn test_partial_decomposition_cdl() {
    let mut data = vec![Some(0.0625_f64); 16];
    data[0b0101] = None;
    data[0b1011] = None;
    let p_raw = CausalTensor::new(data, vec![2, 2, 2, 2]).unwrap();

    let result = surd_states_cdl(&p_raw, MaxOrder::Min).unwrap();

    // S3 is uninformative; S1 and S2 tell T apart with odds 4 : 3, so 1 - H(3/7) bits each. A pair
    // is informative on 6 of the 14 cells, with odds 2 : 1 there: 3/7 (1 - H(1/3)) bits.
    let single = 0.014_771_863_965_748_477;
    let pair = 0.035_016_071_119_504_47;
    let mi = result.mutual_info();
    assert_eq!(mi.len(), 6);
    for (key, expected) in [
        (vec![1], single),
        (vec![2], single),
        (vec![3], 0.0),
        (vec![1, 2], pair),
        (vec![1, 3], pair),
        (vec![2, 3], pair),
    ] {
        assert!((mi[&key] - expected).abs() < TOLERANCE, "{key:?}");
    }

    let parts: f64 = result
        .redundant_info()
        .values()
        .chain(result.synergistic_info().values())
        .sum();
    assert!((parts - pair).abs() < TOLERANCE);
    // The leak refers to all three sources: 12 of the 14 cells leave T undecided.
    assert!((result.info_leak() - 6.0 / 7.0).abs() < TOLERANCE);
}

/// Test with a deterministic XOR-like distribution with None values to check synergistic states.
#[test]
fn test_deterministic_synergy_case_cdl() {
    let data: Vec<Option<f64>> = vec![
        Some(0.25),
        None, // T=0, S1=0
        None,
        Some(0.25), // T=0, S1=1
        None,
        Some(0.25), // T=1, S1=0
        Some(0.25),
        None, // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();

    // Info leak should be 0
    assert!(result.info_leak().abs() < TOLERANCE);

    // Neither source alone says anything about T, so there is no single-variable increment.
    assert!(result.redundant_info().is_empty());

    // All information is synergistic. I(T;S1,S2) = 1 bit.
    let synergy = result.synergistic_info().get(&vec![1, 2]).unwrap();
    assert!((synergy - 1.0).abs() < TOLERANCE);

    // Check that the synergistic states map is populated and others are empty.
    assert!(!result.causal_synergistic_states().is_empty());
    assert!(result.causal_unique_states().is_empty());
    assert!(result.causal_redundant_states().is_empty());
}

/// Test with a distribution where T=S1 to check unique states, with None values.
#[test]
fn test_unique_information_case_cdl() {
    // T = S1, S2 is independent noise.
    // P(T=0, S1=0, S2=0) = 0.25, P(T=0, S1=0, S2=1) = 0.25 -> P(T=0,S1=0)=0.5
    // P(T=1, S1=1, S2=0) = 0.25, P(T=1, S1=1, S2=1) = 0.25 -> P(T=1,S1=1)=0.5
    // All other joint probabilities are 0.
    let data: Vec<Option<f64>> = vec![
        Some(0.25),
        Some(0.25), // T=0, S1=0
        None,
        None, // T=0, S1=1
        None,
        None, // T=1, S1=0
        Some(0.25),
        Some(0.25), // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();

    // Info leak should be 0, as T is fully determined by S1.
    assert!(result.info_leak().abs() < TOLERANCE);

    // Check MI: I(T;S1) = 1 bit, I(T;S2) = 0 bits, I(T;S1,S2) = 1 bit.
    let mi_s1 = result.mutual_info().get(&vec![1]).unwrap();
    let mi_s2 = result.mutual_info().get(&vec![2]).unwrap();
    assert!((mi_s1 - 1.0).abs() < TOLERANCE);
    assert!(mi_s2.abs() < TOLERANCE);

    // Check that the unique states map for S1 is populated.
    assert!(!result.causal_unique_states().is_empty());
    assert!(result.causal_unique_states().contains_key(&vec![1]));

    // Check that other state maps are empty.
    assert!(result.causal_synergistic_states().is_empty());
    assert!(result.causal_redundant_states().is_empty());
}

/// Test with a distribution where S1 and S2 provide redundant info about T, with None values.
#[test]
fn test_redundant_information_case_cdl() {
    // T = S1, and S2 is a noisy copy of S1.
    // This creates redundancy between S1 and S2.
    let data: Vec<Option<f64>> = vec![
        Some(0.45),
        Some(0.05),
        None,
        None, // T=0, S1=0, S2=0/1 and T=0, S1=1, S2=0/1
        None,
        None,
        Some(0.05),
        Some(0.45), // T=1, S1=0, S2=0/1 and T=1, S1=1, S2=0/1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();

    // S2 is wrong one time in ten: 1 - H(0.1) bits are shared, H(0.1) bits are unique to S1.
    assert!((result.redundant_info()[&vec![1, 2]] - 0.531_004_406_410_718_8).abs() < TOLERANCE);
    assert!((result.redundant_info()[&vec![1]] - 0.468_995_593_589_281_2).abs() < TOLERANCE);
    assert!(result.synergistic_info().is_empty());
}

#[test]
fn test_some_none_marginalization_cdl() {
    let data: Vec<Option<f64>> = vec![Some(0.1), None, None, Some(0.1)]; // Shape [2,2]
    let p_raw = CausalTensor::new(data, vec![2, 2]).unwrap(); // T, S1

    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert!(result.info_leak().abs() < TOLERANCE); // T is fully determined by S1
    let mi_s1 = result.mutual_info().get(&vec![1]).unwrap();
    assert!((mi_s1 - 1.0).abs() < TOLERANCE);
}

/// Five equally likely cells. The state S = 00 and the state S = 11 each occur with both targets,
/// the state S = 10 with T = 1 only.
#[test]
fn test_none_and_zero_cells_carry_no_mass_cdl() {
    let data: Vec<Option<f64>> = vec![
        Some(0.1),
        Some(0.0), // T=0, S1=0
        None,
        Some(0.1), // T=0, S1=1
        Some(0.1),
        None, // T=1, S1=0
        Some(0.1),
        Some(0.1), // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).expect("Failed to build Tensor");
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).expect("Failed to run SURD");

    // H(T) = H(2/5) and H(T | S) = 4/5.
    assert!((result.mutual_info()[&vec![1, 2]] - 0.170_950_594_454_668_54).abs() < TOLERANCE);
    assert!((result.info_leak() - 0.823_934_816_631_239_2).abs() < TOLERANCE);
}

/// Deterministic target (all mass on T=0) gives H(T)=0, so the information leak is zero.
#[test]
fn test_deterministic_target_zero_entropy_info_leak_cdl() {
    let data: Vec<Option<f64>> = vec![
        Some(0.3),
        Some(0.2), // T=0, S1=0
        Some(0.1),
        Some(0.4), // T=0, S1=1
        Some(0.0),
        Some(0.0), // T=1, S1=0
        Some(0.0),
        Some(0.0), // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert!(result.info_leak().abs() < TOLERANCE);
}

/// Fully-`Some` three-source redundant distribution: three orders of combinations and several
/// single-variable terms contributing to redundancy.
#[test]
fn test_three_source_redundant_full_cdl() {
    let mut data = vec![0.0_f64; 16];
    let idx = |t: usize, s1: usize, s2: usize, s3: usize| ((t * 2 + s1) * 2 + s2) * 2 + s3;
    data[idx(0, 0, 0, 0)] = 0.40;
    data[idx(1, 1, 1, 1)] = 0.40;
    data[idx(0, 0, 0, 1)] = 0.05;
    data[idx(0, 0, 1, 0)] = 0.03;
    data[idx(1, 1, 1, 0)] = 0.05;
    data[idx(1, 1, 0, 1)] = 0.03;
    data[idx(0, 1, 0, 0)] = 0.02;
    data[idx(1, 0, 1, 1)] = 0.02;

    let opt: Vec<Option<f64>> = data.into_iter().map(Some).collect();
    let p_raw = CausalTensor::new(opt, vec![2, 2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();

    // The table is unchanged when T and all sources flip together, so both target states rank the
    // sources alike, and the smallest single-source information is shared by all three.
    let mi = result.mutual_info();
    let weakest = mi[&vec![1]].min(mi[&vec![2]]).min(mi[&vec![3]]);
    assert!((result.redundant_info()[&vec![1, 2, 3]] - weakest).abs() < TOLERANCE);
    let parts: f64 = result
        .redundant_info()
        .values()
        .chain(result.synergistic_info().values())
        .sum();
    assert!((parts - mi[&vec![1, 2, 3]]).abs() < TOLERANCE);
}

/// A target state whose cells are all `None` has zero probability and contributes no
/// information.
#[test]
fn test_target_state_all_none_marginal_info_zero_cdl() {
    // Shape [2, 2, 2]. The entire T=1 plane is None, so summing the source axes
    // for target state t=1 yields a None marginal probability.
    let data: Vec<Option<f64>> = vec![
        Some(0.2),
        Some(0.1), // T=0, S1=0
        Some(0.1),
        Some(0.2), // T=0, S1=1
        None,
        None, // T=1, S1=0
        None,
        None, // T=1, S1=1
    ];
    let p_raw = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let result = surd_states_cdl(&p_raw, MaxOrder::Max).unwrap();
    assert_eq!(result.mutual_info().len(), 3);
    assert!(result.mutual_info().values().all(|mi| mi.abs() < TOLERANCE));
    assert!(result.redundant_info().is_empty());
    assert!(result.synergistic_info().is_empty());
    assert_eq!(result.info_leak(), 0.0);
}
