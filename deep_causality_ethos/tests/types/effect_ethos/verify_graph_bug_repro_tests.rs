/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_ethos::utils_test::test_utils_effect_ethos;
use deep_causality_ethos::{DeonticError, TeloidModal};

/// Verifies norms 1, 2 and 3 linked by `inherits` and `defeats`, and checks that the cycle is
/// reported and the graph is left open for changes.
fn assert_cyclic(inherits: &[(u64, u64)], defeats: &[(u64, u64)]) {
    let mut ethos = test_utils_effect_ethos::TestEthos::new();
    for id in 1..=3 {
        ethos = ethos
            .add_deterministic_norm(
                id,
                "a",
                &[],
                test_utils_effect_ethos::always_true_predicate,
                TeloidModal::Obligatory,
                1,
                1,
                1,
            )
            .unwrap();
    }
    for &(parent, child) in inherits {
        ethos = ethos.link_inheritance(parent, child).unwrap();
    }
    for &(defeater, defeated) in defeats {
        ethos = ethos.link_defeasance(defeater, defeated).unwrap();
    }

    assert!(matches!(
        ethos.verify_graph(),
        Err(DeonticError::GraphIsCyclic(_))
    ));
    assert!(!ethos.is_frozen());
    assert!(!ethos.is_verified());
}

#[test]
fn test_verify_graph_refuses_a_norm_linked_to_itself() {
    assert_cyclic(&[(2, 2)], &[]);
    assert_cyclic(&[], &[(2, 2)]);
}

#[test]
fn test_verify_graph_refuses_a_cycle_of_defeats() {
    assert_cyclic(&[], &[(1, 2), (2, 1)]);
}

#[test]
fn test_verify_graph_refuses_a_cycle_through_both_relations() {
    assert_cyclic(&[(1, 2), (2, 3)], &[(3, 1)]);
}
