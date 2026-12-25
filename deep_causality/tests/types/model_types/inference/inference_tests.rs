/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::{DescriptionValue, Identifiable, Inferable, Inference, ObservableReasoning};

use deep_causality::utils_test::test_utils::*;

#[test]
fn test_id() {
    let id = 42;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(
        id,
        question.clone(),
        observation,
        threshold,
        effect,
        target_effect,
    );
    assert_eq!(infer.id(), id);
}

#[test]
fn test_question() {
    let id = 0;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(
        id,
        question.clone(),
        observation,
        threshold,
        effect,
        target_effect,
    );
    assert_eq!(infer.id(), id);
    assert_eq!(infer.question(), question.clone());
}

#[test]
fn test_observation() {
    let id = 0;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(
        id,
        question.clone(),
        observation,
        threshold,
        effect,
        target_effect,
    );
    assert_eq!(infer.id(), id);
    assert_eq!(infer.question(), question.clone());
    assert_eq!(infer.observation(), observation);
}

#[test]
fn test_threshold() {
    let id = 0;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(
        id,
        question.clone(),
        observation,
        threshold,
        effect,
        target_effect,
    );
    assert_eq!(infer.id(), id);
    assert_eq!(infer.question(), question.clone());
    assert_eq!(infer.observation(), observation);
    assert_eq!(infer.threshold(), threshold);
}

#[test]
fn test_effect() {
    let id = 0;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(
        id,
        question.clone(),
        observation,
        threshold,
        effect,
        target_effect,
    );
    assert_eq!(infer.id(), id);
    assert_eq!(infer.question(), question.clone());
    assert_eq!(infer.observation(), observation);
    assert_eq!(infer.threshold(), threshold);
    assert_eq!(infer.effect(), effect);
}

#[test]
fn test_target() {
    let id = 0;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(
        id,
        question.clone(),
        observation,
        threshold,
        effect,
        target_effect,
    );
    assert_eq!(infer.id(), id);
    assert_eq!(infer.question(), question.clone());
    assert_eq!(infer.observation(), observation);
    assert_eq!(infer.threshold(), threshold);
    assert_eq!(infer.effect(), effect);
    assert_eq!(infer.target(), target_effect);
}

#[test]
fn test_inferable() {
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(0, question, observation, threshold, effect, target_effect);
    assert!(infer.is_inferable())
}

#[test]
fn test_inverse_inferable() {
    let question = "Test inference  ".to_string() as DescriptionValue;
    let target_effect = 0.0;
    let target_threshold = 10.0;
    let all_obs = get_test_obs_vec();
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    // inversion means, no observation means no effect hence inverted inference.
    let effect = 0.0; // no effect expected
    let threshold = 0.55; // threshold remains the same
    let infer = Inference::new(0, question, observation, threshold, effect, target_effect);

    assert!(infer.is_inverse_inferable())
}

#[test]
fn test_to_string() {
    let id = 0;
    let question = "Test inference ".to_string() as DescriptionValue;
    let all_obs = get_test_obs_vec();
    let target_effect = 1.0;
    let target_threshold = 10.0;
    let observation = all_obs.percent_observation(target_threshold, target_effect);

    let threshold = 0.55; // Threshold above which the observations is considered an inference.
    let effect = 1.0; // expected effect of the inference once the threshold is reached or exceeded
    let infer = Inference::new(id, question, observation, threshold, effect, target_effect);

    let expected_string =
        "Inference: id: 0, question: Test inference , observation: 0.6, threshold: 0.55, effect: 1"
            .to_string();
    let actual_string = infer.to_string();
    assert_eq!(expected_string, actual_string);
}

/// An inference with the given observation, effect and target against the threshold 0.55.
fn inference(observation: f64, effect: f64, target: f64) -> Inference {
    Inference::new(0, String::new(), observation, 0.55, effect, target)
}

#[test]
fn test_observation_at_the_threshold_is_undecided() {
    let at = inference(0.55, 1.0, 1.0);
    assert!(!at.is_inferable());
    assert!(!at.is_inverse_inferable());
}

/// NaN is neither above nor below a threshold, whatever its sign bit.
#[test]
fn test_nan_observation_infers_nothing() {
    for nan in [f64::NAN, -f64::NAN] {
        let item = inference(nan, 1.0, 1.0);
        assert!(!item.is_inferable());
        assert!(!item.is_inverse_inferable());
    }
}

/// The two zeros are the same number, so neither lies below the other.
#[test]
fn test_signed_zeros_are_equal() {
    for (observation, threshold) in [(-0.0, 0.0), (0.0, -0.0)] {
        let item = Inference::new(0, String::new(), observation, threshold, 1.0, 1.0);
        assert!(!item.is_inferable());
        assert!(!item.is_inverse_inferable());
    }
}

/// Effect and target agree to four decimal places. The first pair is one rounding step apart and
/// straddles a multiple of 1e-4.
#[test]
fn test_effect_matches_target_to_four_decimal_places() {
    for (effect, target, equal) in [
        (1.0 - 0.9, 0.1, true),
        (0.12344, 0.12346, true),
        (-0.12344, -0.12346, true),
        (f64::INFINITY, f64::INFINITY, true),
        (1.0, 1.0001, false),
        (1.0001, 1.0, false),
        // Half a unit in the 4th decimal place is the first difference that counts.
        (0.00005, 0.0, false),
        (0.0000499, 0.0, true),
        (0.00006, -0.00006, false),
        (1.0, -1.0, false),
        (f64::INFINITY, f64::NEG_INFINITY, false),
        (f64::NAN, f64::NAN, false),
        (f64::NAN, 1.0, false),
    ] {
        assert_eq!(
            inference(0.9, effect, target).is_inferable(),
            equal,
            "{effect} {target}"
        );
        assert_eq!(
            inference(0.1, effect, target).is_inverse_inferable(),
            equal,
            "{effect} {target}"
        );
    }
}

/// The distance of the observation from 1, on either side of it.
#[test]
fn test_conjoint_delta() {
    assert_eq!(inference(0.25, 1.0, 1.0).conjoint_delta(), 0.75);
    assert_eq!(inference(1.5, 1.0, 1.0).conjoint_delta(), 0.5);
    let none = inference(1.0, 1.0, 1.0).conjoint_delta();
    assert_eq!(none, 0.0);
    assert!(none.is_sign_positive());
}
