/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_ethos::utils_test::test_utils_effect_ethos;
use deep_causality_ethos::{DeonticError, DeonticInferable, TeloidModal};

/// The norms that stand when only norm 10 is selected by tag.
fn standing_from_norm_10(mut ethos: test_utils_effect_ethos::TestEthos) -> Vec<u64> {
    ethos.verify_graph().unwrap();
    ethos
        .evaluate_action(
            &test_utils_effect_ethos::get_dummy_action("drive", 40.0),
            &test_utils_effect_ethos::get_dummy_context(),
            &["ten"],
        )
        .unwrap()
        .justification()
        .clone()
}

#[test]
fn test_link_inheritance_passes_the_child_on_from_the_parent() {
    // The tag selects norm 10 alone, so norm 20 stands only through the edge 10 -> 20.
    assert_eq!(standing_from_norm_10(three_norms()), vec![10]);
    assert_eq!(
        standing_from_norm_10(three_norms().link_inheritance(10, 20).unwrap()),
        vec![10, 20]
    );
    assert_eq!(
        standing_from_norm_10(three_norms().link_inheritance(20, 10).unwrap()),
        vec![10]
    );
}

#[test]
fn test_linking_reports_the_missing_id_on_either_side() {
    // Norm 10 exists; 98 and 99 do not. The first argument is looked up first.
    for (from, to, missing) in [(10, 99, 99), (98, 10, 98), (98, 99, 98)] {
        assert_eq!(
            three_norms().link_inheritance(from, to).err(),
            Some(DeonticError::TeloidNotFound { id: missing })
        );
        assert_eq!(
            three_norms().link_defeasance(from, to).err(),
            Some(DeonticError::TeloidNotFound { id: missing })
        );
    }
}

/// An ethos holding norms 10, 20 and 30, added in that order, so they sit at graph indices
/// 0, 1 and 2. Each carries its own tag.
fn three_norms() -> test_utils_effect_ethos::TestEthos {
    let mut ethos = test_utils_effect_ethos::TestEthos::new();
    for (id, tags) in [(10, &["ten"]), (20, &["twenty"]), (30, &["thirty"])] {
        ethos = ethos
            .add_deterministic_norm(
                id,
                "drive",
                tags,
                test_utils_effect_ethos::always_true_predicate,
                TeloidModal::Obligatory,
                1,
                1,
                1,
            )
            .unwrap();
    }
    ethos
}

#[test]
fn test_link_defeasance_after_link_inheritance_reports_the_conflict_by_index() {
    // Norms 10 and 20 are the first two added: indices 0 and 1.
    let result = three_norms()
        .link_inheritance(10, 20)
        .unwrap()
        .link_defeasance(10, 20);

    assert_eq!(
        result.err(),
        Some(DeonticError::ConflictingRelation { from: 0, to: 1 })
    );
}

#[test]
fn test_link_inheritance_after_link_defeasance_reports_the_conflict_by_index() {
    // Norms 20 and 30 are the second and third added: indices 1 and 2, not the ids 20 and 30.
    let result = three_norms()
        .link_defeasance(20, 30)
        .unwrap()
        .link_inheritance(20, 30);

    assert_eq!(
        result.err(),
        Some(DeonticError::ConflictingRelation { from: 1, to: 2 })
    );
}

#[test]
fn test_linking_the_same_relation_twice_is_accepted() {
    let ethos = three_norms()
        .link_inheritance(10, 20)
        .unwrap()
        .link_inheritance(10, 20)
        .unwrap();

    assert_eq!(standing_from_norm_10(ethos), vec![10, 20]);
}

#[test]
fn test_linking_the_opposite_direction_is_accepted() {
    // (10, 20) and (20, 10) are two ordered pairs, so each may carry its own relation.
    // Both edges are held, which verification reports as the cycle 10 -> 20 -> 10.
    let mut ethos = three_norms()
        .link_inheritance(10, 20)
        .unwrap()
        .link_defeasance(20, 10)
        .unwrap();

    assert!(matches!(
        ethos.verify_graph(),
        Err(DeonticError::GraphIsCyclic(_))
    ));
}
