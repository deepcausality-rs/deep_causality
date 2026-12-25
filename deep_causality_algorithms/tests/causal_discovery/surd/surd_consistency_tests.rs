/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::causal_discovery::surd::{MaxOrder, surd_states, surd_states_cdl};
use deep_causality_tensor::CausalTensor;

const TOLERANCE: f64 = 1e-10;

/// A table symmetric under flipping every variable, with S1 the more informative source at both
/// target states. The expected values follow from Eq. S6 of Martínez-Sánchez & Lozano-Durán:
/// S1 carries 1 - H(0.1) bits and S2 less, at both target states.
#[test]
fn test_dense_and_optional_variants_give_the_expected_parts() {
    let data = vec![
        0.40_f64, 0.05, // T=0, S1=0, S2=0/1
        0.02, 0.03, // T=0, S1=1, S2=0/1
        0.03, 0.02, // T=1, S1=0, S2=0/1
        0.05, 0.40, // T=1, S1=1, S2=0/1
    ];
    let shape = vec![2, 2, 2];

    let dense = CausalTensor::new(data.clone(), shape.clone()).unwrap();
    let optional = CausalTensor::new(data.into_iter().map(Some).collect(), shape).unwrap();

    for result in [
        surd_states(&dense, MaxOrder::Max).unwrap(),
        surd_states_cdl(&optional, MaxOrder::Max).unwrap(),
    ] {
        assert_eq!(result.redundant_info().len(), 2);
        assert!(
            (result.redundant_info()[&vec![1, 2]] - 0.365_690_445_359_434_24).abs() < TOLERANCE
        );
        assert!((result.redundant_info()[&vec![1]] - 0.165_313_961_051_284_65).abs() < TOLERANCE);
        assert_eq!(result.synergistic_info().len(), 1);
        assert!(
            (result.synergistic_info()[&vec![1, 2]] - 0.034_211_250_899_307_766).abs() < TOLERANCE
        );
        // H(T) is one bit, so the leak is what I(T; S1, S2) leaves of it.
        assert!((result.info_leak() - (1.0 - 0.565_215_657_310_026_7)).abs() < TOLERANCE);
    }
}
