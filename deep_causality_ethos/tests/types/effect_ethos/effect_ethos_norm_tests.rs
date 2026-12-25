/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::{CausalityError, ProposedAction, UncertainBool, UncertainParameter};
use deep_causality_context::BaseContext;
use deep_causality_ethos::utils_test::test_utils_effect_ethos;
use deep_causality_ethos::{DeonticError, TeloidModal};

fn point_true(
    _context: &BaseContext,
    _action: &ProposedAction,
) -> Result<UncertainBool, CausalityError> {
    Ok(UncertainBool::point(true))
}

#[test]
fn test_add_deterministic_norm_stores_every_argument() {
    let ethos = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &["road", "speed"],
            test_utils_effect_ethos::check_speed_predicate,
            TeloidModal::Optional(9),
            3,
            5,
            7,
        )
        .unwrap();

    let norm = ethos.get_norm(1).unwrap();
    assert_eq!(norm.id(), 1);
    assert_eq!(norm.action_identifier(), "drive");
    assert_eq!(norm.tags(), &vec!["road", "speed"]);
    assert_eq!(norm.modality(), TeloidModal::Optional(9));
    assert_eq!(norm.timestamp(), 3);
    assert_eq!(norm.specificity(), 5);
    assert_eq!(norm.priority(), 7);
    assert!(norm.metadata().is_none());
    assert!(norm.uncertain_activation_predicate().is_none());

    let context = test_utils_effect_ethos::get_dummy_context();
    let predicate = norm.activation_predicate().unwrap();
    for (speed, active) in [(40.0, false), (60.0, true)] {
        let action = test_utils_effect_ethos::get_dummy_action("drive", speed);
        assert_eq!(predicate(&context, &action), active);
    }
}

#[test]
fn test_add_norm_to_a_frozen_graph_is_refused() {
    let verified = || {
        let mut ethos = test_utils_effect_ethos::TestEthos::new()
            .add_deterministic_norm(
                1,
                "drive",
                &["drive"],
                test_utils_effect_ethos::always_true_predicate,
                TeloidModal::Obligatory,
                1,
                1,
                1,
            )
            .unwrap();
        ethos.verify_graph().unwrap();
        ethos
    };

    let deterministic = verified().add_deterministic_norm(
        2,
        "drive",
        &["drive"],
        test_utils_effect_ethos::always_true_predicate,
        TeloidModal::Impermissible,
        2,
        2,
        2,
    );
    assert!(matches!(
        deterministic.err(),
        Some(DeonticError::GraphIsFrozen(_))
    ));

    let uncertain = verified().add_uncertain_norm(
        2,
        "drive",
        &["drive"],
        point_true,
        UncertainParameter::default(),
        TeloidModal::Impermissible,
        2,
        2,
        2,
    );
    assert!(matches!(
        uncertain.err(),
        Some(DeonticError::GraphIsFrozen(_))
    ));
}

#[test]
fn test_add_deterministic_norm_duplicate_id_fails() {
    let result = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &[],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            1,
            1,
            1,
        )
        .unwrap()
        .add_deterministic_norm(
            1,
            "drive",
            &[],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Impermissible,
            2,
            2,
            2,
        );

    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        DeonticError::FailedToAddTeloid
    ));
}

#[test]
fn test_add_uncertain_norm_stores_every_argument() {
    let parameter = UncertainParameter::new(0.6, 0.9, 0.1, 50);
    let ethos = test_utils_effect_ethos::TestEthos::new()
        .add_uncertain_norm(
            1,
            "drive",
            &["road", "speed"],
            point_true,
            parameter.clone(),
            TeloidModal::Optional(9),
            3,
            5,
            7,
        )
        .unwrap();

    let norm = ethos.get_norm(1).unwrap();
    assert_eq!(norm.id(), 1);
    assert_eq!(norm.action_identifier(), "drive");
    assert_eq!(norm.tags(), &vec!["road", "speed"]);
    assert_eq!(norm.modality(), TeloidModal::Optional(9));
    assert_eq!(norm.timestamp(), 3);
    assert_eq!(norm.specificity(), 5);
    assert_eq!(norm.priority(), 7);
    assert!(norm.metadata().is_none());
    assert!(norm.activation_predicate().is_none());
    assert!(norm.uncertain_activation_predicate().is_some());
    assert_eq!(norm.uncertain_parameter(), Some(parameter));
}

#[test]
fn test_add_uncertain_norm_duplicate_id_fails() {
    let result = test_utils_effect_ethos::TestEthos::new()
        .add_uncertain_norm(
            1,
            "drive",
            &[],
            point_true,
            UncertainParameter::default(),
            TeloidModal::Obligatory,
            1,
            1,
            1,
        )
        .unwrap()
        .add_uncertain_norm(
            1,
            "drive",
            &[],
            point_true,
            UncertainParameter::default(),
            TeloidModal::Impermissible,
            2,
            2,
            2,
        );

    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        DeonticError::FailedToAddTeloid
    ));
}
