/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality::{CausalityError, ProposedAction, UncertainBool, UncertainParameter};
use deep_causality_context::BaseContext;
use deep_causality_ethos::utils_test::test_utils_effect_ethos;
use deep_causality_ethos::utils_test::test_utils_effect_ethos::TestEthos;
use deep_causality_ethos::{DeonticError, DeonticInferable, TeloidModal, TeloidTag, Verdict};

#[test]
fn test_evaluate_action_fails_if_not_verified() {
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

    // We freeze the graph, but we do not verify it.
    ethos.freeze();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let result = ethos.evaluate_action(&action, &context, &tags);
    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        DeonticError::GraphIsCyclic(_)
    )); // is_verified is false, so it fails this check first
}

#[test]
fn test_evaluate_action_fails_if_not_frozen() {
    let ethos = test_utils_effect_ethos::TestEthos::new()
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

    // We do NOT call verify_graph, so the graph is not frozen.

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let result = ethos.evaluate_action(&action, &context, &tags);
    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        DeonticError::GraphNotFrozen(_)
    ));
}

#[test]
fn test_evaluate_action_impermissible_wins() {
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
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &["drive"],
            test_utils_effect_ethos::check_speed_predicate, // This will be active
            TeloidModal::Impermissible,
            2,
            2,
            2,
        )
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 60.0); // speed > 50.0
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    let mut just = verdict.justification().clone();
    just.sort();
    assert_eq!(just, vec![1, 2]);
    assert_eq!(verdict.outcome(), TeloidModal::Impermissible);
}

#[test]
fn test_evaluate_action_lex_posterior_wins() {
    // Newer norm (ID 2) should defeat older norm (ID 1)
    let mut ethos = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            100,
            1,
            1,
        )
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Impermissible,
            200,
            1,
            1,
        )
        .unwrap()
        .link_defeasance(2, 1)
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    // Impermissible (newer) wins
    assert_eq!(verdict.outcome(), TeloidModal::Impermissible);
    assert_eq!(verdict.justification(), &vec![2]);
}

#[test]
fn test_evaluate_action_lex_specialis_wins() {
    // More specific norm (ID 2) should defeat general norm (ID 1)
    let mut ethos = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            100,
            1,
            1,
        )
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Impermissible,
            100,
            10,
            1,
        )
        .unwrap()
        .link_defeasance(2, 1)
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    // Impermissible (more specific) wins
    assert_eq!(verdict.outcome(), TeloidModal::Impermissible);
    assert_eq!(verdict.justification(), &vec![2]);
}

#[test]
fn test_evaluate_action_lex_superior_wins() {
    // Higher priority norm (ID 2) should defeat lower priority norm (ID 1)
    let mut ethos = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            100, // timestamp
            1,   // specificity
            1,   // priority
        )
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Impermissible,
            100, // same timestamp
            1,   // same specificity
            10,  // higher priority
        )
        .unwrap()
        .link_defeasance(2, 1)
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    // Impermissible (higher priority) wins
    assert_eq!(verdict.outcome(), TeloidModal::Impermissible);
    assert_eq!(verdict.justification(), &vec![2]);
}

#[test]
fn test_evaluate_action_with_inheritance() {
    // General Obligation(1) -> Specific Optional(2)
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
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Optional(10),
            2,
            2,
            2,
        )
        .unwrap()
        .link_inheritance(1, 2)
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"];

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    // Both are active, Obligatory has higher precedence than Optional
    assert_eq!(verdict.outcome(), TeloidModal::Obligatory);
    // Justification should include both, as 2 inherits from 1.
    let mut just = verdict.justification().clone();
    just.sort();
    assert_eq!(just, vec![1, 2]);
}

#[test]
fn test_evaluate_action_deep_inheritance() {
    // Test a chain of inheritance: 1 -> 2 -> 3
    let mut ethos = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &["drive"], // This is the entry point
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            1,
            1,
            1,
        )
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &[], // Not tagged, only reachable via inheritance
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Optional(5),
            2,
            2,
            2,
        )
        .unwrap()
        .add_deterministic_norm(
            3,
            "drive",
            &[], // Not tagged, only reachable via inheritance
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            3,
            3,
            3,
        )
        .unwrap()
        .link_inheritance(1, 2)
        .unwrap()
        .link_inheritance(2, 3)
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"]; // Only norm 1 will be in the initial active set

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    // Obligatory has the highest precedence.
    assert_eq!(verdict.outcome(), TeloidModal::Obligatory);
    // Justification should include all norms in the inheritance chain.
    let mut just = verdict.justification().clone();
    just.sort();
    assert_eq!(just, vec![1, 2, 3]);
}

#[test]
fn test_evaluate_action_inheritance_with_defeasance() {
    // Chain: 1 -> 2. Defeater: 3 defeats 2.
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
        .unwrap()
        .add_deterministic_norm(
            2,
            "drive",
            &[],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Optional(10),
            2,
            1,
            1, // low specificity
        )
        .unwrap()
        .add_deterministic_norm(
            3,
            "drive",
            &["drive"],
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Impermissible,
            3,
            10,
            1, // high specificity
        )
        .unwrap()
        .link_inheritance(1, 2)
        .unwrap()
        .link_defeasance(3, 2) // 3 defeats 2
        .unwrap();
    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("drive", 40.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    let tags = ["drive"]; // Activates norms 1 and 3

    let verdict = ethos.evaluate_action(&action, &context, &tags).unwrap();

    // Impermissible from norm 3 wins.
    assert_eq!(verdict.outcome(), TeloidModal::Impermissible);
    // Justification should include 1 and 3. Norm 2 was defeated and removed.
    let mut just = verdict.justification().clone();
    just.sort();
    assert_eq!(just, vec![1, 3]);
}

#[test]
fn test_evaluate_action_no_relevant_norms_found() {
    let mut ethos = test_utils_effect_ethos::TestEthos::new()
        .add_deterministic_norm(
            1,
            "drive",
            &["drive"], // The only tag is "drive"
            test_utils_effect_ethos::always_true_predicate,
            TeloidModal::Obligatory,
            1,
            1,
            1,
        )
        .unwrap();

    ethos.verify_graph().unwrap();

    let action = test_utils_effect_ethos::get_dummy_action("fly", 100.0);
    let context = test_utils_effect_ethos::get_dummy_context();
    // Evaluate with a tag that has no associated norms
    let tags = ["fly"];

    let result = ethos.evaluate_action(&action, &context, &tags);

    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        DeonticError::NoRelevantNormsFound
    ));
}

/// Adds an always active norm of equal rank.
fn add(ethos: TestEthos, id: u64, tags: &[TeloidTag], modality: TeloidModal) -> TestEthos {
    ethos
        .add_deterministic_norm(
            id,
            "drive",
            tags,
            test_utils_effect_ethos::always_true_predicate,
            modality,
            1,
            1,
            1,
        )
        .unwrap()
}

/// A verified ethos of active norms tagged "drive", with IDs from 1 in the order of `modalities`.
fn active_norms(modalities: &[TeloidModal]) -> TestEthos {
    let mut ethos = TestEthos::new();
    for (id, &modality) in (1..).zip(modalities) {
        ethos = add(ethos, id, &["drive"], modality);
    }
    ethos.verify_graph().unwrap();
    ethos
}

fn evaluate(ethos: &TestEthos, tags: &[TeloidTag]) -> Result<Verdict, DeonticError> {
    ethos.evaluate_action(
        &test_utils_effect_ethos::get_dummy_action("drive", 40.0),
        &test_utils_effect_ethos::get_dummy_context(),
        tags,
    )
}

fn outcome(modalities: &[TeloidModal]) -> Result<TeloidModal, DeonticError> {
    evaluate(&active_norms(modalities), &["drive"]).map(|v| v.outcome())
}

#[test]
fn test_impermissible_precedes_obligatory_precedes_optional() {
    use TeloidModal::{Impermissible, Obligatory, Optional};
    for (modalities, expected) in [
        (vec![Optional(3), Obligatory, Impermissible], Impermissible),
        (vec![Impermissible, Obligatory, Optional(3)], Impermissible),
        (vec![Optional(3), Impermissible], Impermissible),
        (vec![Optional(3), Obligatory], Obligatory),
        (vec![Obligatory, Optional(3)], Obligatory),
        (vec![Optional(3)], Optional(3)),
    ] {
        assert_eq!(outcome(&modalities), Ok(expected), "{modalities:?}");
    }
}

#[test]
fn test_optional_costs_add_up() {
    use TeloidModal::Optional;
    assert_eq!(
        outcome(&[Optional(7), Optional(7), Optional(-4)]),
        Ok(Optional(10))
    );
    assert_eq!(outcome(&[Optional(0), Optional(0)]), Ok(Optional(0)));
}

#[test]
fn test_a_total_cost_outside_i64_is_an_error() {
    use TeloidModal::Optional;
    assert_eq!(
        outcome(&[Optional(i64::MAX), Optional(1)]),
        Err(DeonticError::InconclusiveVerdict)
    );
    assert_eq!(
        outcome(&[Optional(i64::MIN), Optional(-1)]),
        Err(DeonticError::InconclusiveVerdict)
    );
    // The total fits, although a partial sum does not.
    assert_eq!(
        outcome(&[Optional(i64::MAX), Optional(1), Optional(-1)]),
        Ok(Optional(i64::MAX))
    );
}

#[test]
fn test_a_norm_under_several_requested_tags_counts_once() {
    let mut ethos = add(
        TestEthos::new(),
        1,
        &["road", "speed"],
        TeloidModal::Optional(5),
    );
    ethos = add(ethos, 2, &["speed"], TeloidModal::Optional(20));
    ethos = add(ethos, 3, &["air"], TeloidModal::Impermissible);
    ethos.verify_graph().unwrap();

    // Unknown tags select nothing, and norm 3 is not requested.
    let verdict = evaluate(&ethos, &["road", "speed", "speed", "unknown"]).unwrap();
    assert_eq!(verdict.outcome(), TeloidModal::Optional(25));
    let mut ids = verdict.justification().clone();
    ids.sort();
    assert_eq!(ids, vec![1, 2]);
}

#[test]
fn test_no_tags_select_no_norms() {
    let ethos = active_norms(&[TeloidModal::Impermissible]);
    assert_eq!(
        evaluate(&ethos, &[]),
        Err(DeonticError::NoRelevantNormsFound)
    );
}

#[test]
fn test_a_change_after_verification_needs_a_new_verification() {
    let mut ethos = active_norms(&[TeloidModal::Optional(1)]);
    assert_eq!(
        evaluate(&ethos, &["drive"]).unwrap().outcome(),
        TeloidModal::Optional(1)
    );

    ethos.unfreeze();
    assert!(matches!(
        evaluate(&ethos, &["drive"]),
        Err(DeonticError::GraphNotFrozen(_))
    ));

    let mut ethos = add(ethos, 2, &["drive"], TeloidModal::Impermissible);
    ethos.freeze();
    assert!(!ethos.is_verified());
    assert!(evaluate(&ethos, &["drive"]).is_err());

    ethos.verify_graph().unwrap();
    assert_eq!(
        evaluate(&ethos, &["drive"]).unwrap().outcome(),
        TeloidModal::Impermissible
    );
}

type UncertainPredicate =
    fn(&BaseContext, &ProposedAction) -> Result<UncertainBool, CausalityError>;

/// Evaluates a single uncertain norm with modality `Impermissible`.
fn uncertain_verdict(
    predicate: UncertainPredicate,
    parameter: UncertainParameter,
) -> Result<Verdict, DeonticError> {
    let mut ethos = TestEthos::new()
        .add_uncertain_norm(
            1,
            "drive",
            &["drive"],
            predicate,
            parameter,
            TeloidModal::Impermissible,
            1,
            1,
            1,
        )
        .unwrap();
    ethos.verify_graph().unwrap();
    evaluate(&ethos, &["drive"])
}

#[test]
fn test_an_uncertain_norm_is_active_when_its_probability_exceeds_the_threshold() {
    let active = Ok(Verdict::new(TeloidModal::Impermissible, vec![1]));
    let inactive = Err(DeonticError::InconclusiveVerdict);
    let certain: UncertainPredicate = |_, _| Ok(UncertainBool::point(true));
    let never: UncertainPredicate = |_, _| Ok(UncertainBool::point(false));
    let even: UncertainPredicate = |_, _| Ok(UncertainBool::bernoulli(0.5));

    assert_eq!(
        uncertain_verdict(certain, UncertainParameter::default()),
        active
    );
    assert_eq!(
        uncertain_verdict(never, UncertainParameter::default()),
        inactive
    );
    // P(true) = 0.5 lies far outside the indifference region of both thresholds. At this confidence
    // the random draws lead to a wrong decision with a probability below 1e-30.
    let with_threshold = |threshold| UncertainParameter::new(threshold, 0.999_999, 0.05, 1000);
    assert_eq!(uncertain_verdict(even, with_threshold(0.2)), active);
    assert_eq!(uncertain_verdict(even, with_threshold(0.8)), inactive);
}

/// A prohibition that cannot be evaluated does not drop out next to a norm that permits the action.
#[test]
fn test_an_uncertain_norm_that_cannot_be_evaluated_gives_no_verdict() {
    let failing: UncertainPredicate = |_, _| Err(CausalityError::MissingContext());
    let certain: UncertainPredicate = |_, _| Ok(UncertainBool::point(true));
    let valid = UncertainParameter::default;
    let cases = [
        (certain, valid(), Ok(TeloidModal::Impermissible)),
        (failing, valid(), Err(DeonticError::InconclusiveVerdict)),
        // The test needs a confidence above 0.5 and a threshold that is a number.
        (
            certain,
            UncertainParameter::new(0.5, 0.4, 0.05, 100),
            Err(DeonticError::InconclusiveVerdict),
        ),
        (
            certain,
            UncertainParameter::new(f64::NAN, 0.95, 0.05, 100),
            Err(DeonticError::InconclusiveVerdict),
        ),
    ];
    for (predicate, parameter, expected) in cases {
        let ethos = add(TestEthos::new(), 1, &["drive"], TeloidModal::Optional(1));
        let mut ethos = ethos
            .add_uncertain_norm(
                2,
                "drive",
                &["drive"],
                predicate,
                parameter,
                TeloidModal::Impermissible,
                1,
                1,
                1,
            )
            .unwrap();
        ethos.verify_graph().unwrap();
        let outcome = evaluate(&ethos, &["drive"]).map(|verdict| verdict.outcome());
        assert_eq!(outcome, expected);
    }
}
