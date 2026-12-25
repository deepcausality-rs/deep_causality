/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::AggregateLogic;
use deep_causality::UncertainBool;
use deep_causality::monadic_collection_utils;
use deep_causality_core::CausalEffect;
use deep_causality_uncertain::Uncertain;

#[test]
fn test_aggregate_bool() {
    let true_val = CausalEffect::value(true);
    let false_val = CausalEffect::value(false);

    // All
    let inputs = vec![true_val.clone(), true_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(true));

    let inputs = vec![true_val.clone(), false_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(false));

    // Any
    let inputs = vec![false_val.clone(), false_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Any, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(false));

    let inputs = vec![false_val.clone(), true_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Any, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(true));

    // None
    let inputs = vec![false_val.clone(), false_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::None, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(true));

    let inputs = vec![true_val.clone(), false_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::None, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(false));

    // Some(k)
    let inputs = vec![true_val.clone(), true_val.clone(), false_val.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Some(2), None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(true));

    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Some(3), None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(false));
}

#[test]
fn test_aggregate_f64() {
    let p1 = CausalEffect::value(0.5);
    let p2 = CausalEffect::value(0.5);

    // All (Product)
    let inputs = vec![p1.clone(), p2.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    assert!(res.is_ok());
    // 0.5 * 0.5 = 0.25
    assert_eq!(res.unwrap(), CausalEffect::value(0.25));

    // Any (1 - product(1-p)) => 1 - (0.5 * 0.5) = 0.75
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Any, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(0.75));

    // None (1 - Any) => 1 - 0.75 = 0.25
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::None, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), CausalEffect::value(0.25));

    // Some(k) - without a threshold, values above 0.5 count
    // 0.5 is NOT > 0.5, so count is 0.
    let p_high = CausalEffect::value(0.9);
    let inputs = vec![p_high.clone(), p1.clone()]; // one > 0.5, one not
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Some(1), None);
    assert!(res.is_ok());
    // count is 1, k=1 -> 1.0
    assert_eq!(res.unwrap(), CausalEffect::value(1.0));

    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Some(2), None);
    assert!(res.is_ok());
    // count is 1, k=2 -> 0.0
    assert_eq!(res.unwrap(), CausalEffect::value(0.0));
}

#[test]
fn test_aggregate_uncertain_bool() {
    let ub_true = UncertainBool::point(true);
    let ub_false = UncertainBool::point(false);
    let ev_true = CausalEffect::value(ub_true);
    let ev_false = CausalEffect::value(ub_false);

    let threshold = Some(0.5);

    // All
    let inputs = vec![ev_true.clone(), ev_true.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, threshold);
    assert!(res.is_ok());
    // True & True -> True
    // We check via to_bool for simplicity or just success
    let val = res.unwrap().into_value().unwrap();
    // Assuming to_bool logic or point logic holds
    assert!(val.to_bool_from_entropy(0.5, 0.95, 0.05, 100).unwrap());

    // Any
    let inputs = vec![ev_false.clone(), ev_true.clone()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Any, threshold);
    assert!(res.is_ok());
    let val = res.unwrap().into_value().unwrap();
    assert!(val.to_bool_from_entropy(0.5, 0.95, 0.05, 100).unwrap());

    // None
    let inputs = vec![ev_false.clone(), ev_false.clone()];
    let res =
        monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::None, threshold);
    assert!(res.is_ok());
    let val = res.unwrap().into_value().unwrap();
    assert!(val.to_bool_from_entropy(0.5, 0.95, 0.05, 100).unwrap());

    // Some(k)
    let inputs = vec![ev_true.clone(), ev_true.clone(), ev_false.clone()];
    let res =
        monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::Some(2), threshold);
    assert!(res.is_ok());
    let val = res.unwrap().into_value().unwrap();
    assert!(val.to_bool_from_entropy(0.5, 0.95, 0.05, 100).unwrap());
}

#[test]
fn test_aggregate_uncertain_f64_error() {
    let uf = Uncertain::<f64>::point(0.5);
    let ev = CausalEffect::value(uf);
    let inputs = vec![ev];

    // Should return error as it is not supported
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    assert!(res.is_err());
    assert!(res.unwrap_err().to_string().contains("not supported"));
}

#[test]
fn test_aggregate_bool_non_value_errors() {
    // A non-`Value` variant (`None`) must trigger the "Expected Value(bool)" error path.
    let inputs: Vec<CausalEffect<bool>> = vec![CausalEffect::value(true), CausalEffect::none()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    let err = res.unwrap_err();
    assert!(
        matches!(&err.0, deep_causality::CausalityErrorEnum::TypeConversionError(m) if m.contains("Expected Value(bool)")),
        "expected TypeConversionError: {:?}",
        err
    );
}

#[test]
fn test_aggregate_f64_non_value_errors() {
    let inputs: Vec<CausalEffect<f64>> = vec![CausalEffect::value(0.5), CausalEffect::none()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    let err = res.unwrap_err();
    assert!(
        matches!(&err.0, deep_causality::CausalityErrorEnum::TypeConversionError(m) if m.contains("Expected Value(f64)")),
        "expected TypeConversionError: {:?}",
        err
    );
}

#[test]
fn test_aggregate_uncertain_bool_missing_threshold_errors() {
    let ub = UncertainBool::point(true);
    let inputs = vec![CausalEffect::value(ub)];
    // No threshold supplied -> must error.
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    let err = res.unwrap_err();
    assert!(
        matches!(&err.0, deep_causality::CausalityErrorEnum::MissingParameter(m) if m.contains("Threshold is required")),
        "expected MissingParameter: {:?}",
        err
    );
}

#[test]
fn test_aggregate_uncertain_bool_non_value_errors() {
    let inputs: Vec<CausalEffect<UncertainBool>> = vec![CausalEffect::none()];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, Some(0.5));
    let err = res.unwrap_err();
    assert!(
        matches!(&err.0, deep_causality::CausalityErrorEnum::TypeConversionError(m) if m.contains("Expected Value(UncertainBool)")),
        "expected TypeConversionError: {:?}",
        err
    );
}

#[test]
fn test_empty_collection_error() {
    let inputs: Vec<CausalEffect<bool>> = vec![];
    let res = monadic_collection_utils::aggregate_effects(&inputs, &AggregateLogic::All, None);
    assert_eq!(
        res.unwrap_err(),
        deep_causality::CausalityError::EmptyCollection()
    );
}

fn f64_effects(values: &[f64]) -> Vec<CausalEffect<f64>> {
    values.iter().copied().map(CausalEffect::value).collect()
}

/// Independent events with the probabilities 1/2, 1/4 and 1/8. All three occur with
/// probability 1/64, none with 1/2 * 3/4 * 7/8 = 21/64, at least one with 43/64.
#[test]
fn test_aggregate_f64_distinct_probabilities() {
    let effects = f64_effects(&[0.5, 0.25, 0.125]);
    for (logic, expected) in [
        (AggregateLogic::All, 1.0 / 64.0),
        (AggregateLogic::Any, 43.0 / 64.0),
        (AggregateLogic::None, 21.0 / 64.0),
    ] {
        let res = monadic_collection_utils::aggregate_effects(&effects, &logic, None);
        assert_eq!(res, Ok(CausalEffect::value(expected)), "{logic:?}");
    }
}

/// At least `k` of `n` for every `k` from 0 to one past `n`, on all three carriers.
#[test]
fn test_aggregate_some_k_at_the_boundaries() {
    let bools: Vec<_> = [true, false, true].map(CausalEffect::value).into();
    let probs = f64_effects(&[0.9, 0.1, 0.8]);
    let uncertain: Vec<_> = [true, false, true]
        .map(|b| CausalEffect::value(UncertainBool::point(b)))
        .into();
    for (k, expected) in [(0, true), (1, true), (2, true), (3, false), (4, false)] {
        let logic = AggregateLogic::Some(k);
        let res = monadic_collection_utils::aggregate_effects(&bools, &logic, None);
        assert_eq!(res, Ok(CausalEffect::value(expected)), "{k}");

        let res = monadic_collection_utils::aggregate_effects(&probs, &logic, None);
        let number = if expected { 1.0 } else { 0.0 };
        assert_eq!(res, Ok(CausalEffect::value(number)), "{k}");

        let res = monadic_collection_utils::aggregate_effects(&uncertain, &logic, Some(0.5));
        assert_eq!(sample(res), expected, "{k}");
    }
}

/// `Some(k)` counts the probabilities strictly above the given threshold, and above 0.5 without one.
#[test]
fn test_aggregate_f64_some_k_uses_the_threshold() {
    let effects = f64_effects(&[0.125, 0.375, 0.5, 0.625, 0.875]);
    for (threshold, active) in [
        (None, 2),
        (Some(0.5), 2),
        (Some(0.0), 5),
        (Some(0.25), 4),
        (Some(0.375), 3),
        (Some(0.75), 1),
        (Some(0.875), 0),
    ] {
        for k in 0..=5 {
            let logic = AggregateLogic::Some(k);
            let res = monadic_collection_utils::aggregate_effects(&effects, &logic, threshold);
            let number = if active >= k { 1.0 } else { 0.0 };
            assert_eq!(res, Ok(CausalEffect::value(number)), "{threshold:?} {k}");
        }
    }
}

/// The threshold does not enter the three modes that combine probabilities.
#[test]
fn test_aggregate_f64_other_modes_ignore_the_threshold() {
    let effects = f64_effects(&[0.5, 0.25]);
    for (logic, expected) in [
        (AggregateLogic::All, 0.125),
        (AggregateLogic::Any, 0.625),
        (AggregateLogic::None, 0.375),
    ] {
        for threshold in [None, Some(0.0), Some(0.9), Some(f64::NAN)] {
            let res = monadic_collection_utils::aggregate_effects(&effects, &logic, threshold);
            assert_eq!(res, Ok(CausalEffect::value(expected)), "{logic:?}");
        }
    }
}

/// No probability compares with NaN, so there is no count.
#[test]
fn test_aggregate_some_k_refuses_a_nan_threshold() {
    let logic = AggregateLogic::Some(1);
    let nan = Some(f64::NAN);

    let res = monadic_collection_utils::aggregate_effects(&f64_effects(&[0.9]), &logic, nan);
    let expected =
        deep_causality::CausalityError::Custom("The aggregation threshold must be a number");
    assert_eq!(res, Err(expected));

    let uncertain = [CausalEffect::value(UncertainBool::point(true))];
    let res = monadic_collection_utils::aggregate_effects(&uncertain, &logic, nan);
    assert!(matches!(
        res.map_err(|e| e.0),
        Err(deep_causality::CausalityErrorEnum::UncertainError(_))
    ));
}

/// A NaN probability is neither active nor inactive, wherever it stands and whatever `k` is.
#[test]
fn test_aggregate_f64_some_k_refuses_a_nan_probability() {
    let expected =
        deep_causality::CausalityError::Custom("The aggregated probabilities must be numbers");
    for values in [[f64::NAN, 0.9], [0.9, f64::NAN]] {
        for k in 0..=2 {
            let logic = AggregateLogic::Some(k);
            let res =
                monadic_collection_utils::aggregate_effects(&f64_effects(&values), &logic, None);
            assert_eq!(res, Err(expected.clone()), "{values:?} {k}");
        }
    }
}

/// An event of probability 0.5 is active at the threshold 0.1 and not at 0.9. The sequential test
/// errs on either decision with probability below 1e-7 (Wald's bound for a true rate of 0.5).
#[test]
fn test_aggregate_uncertain_bool_some_k_uses_the_threshold() {
    let effects = [CausalEffect::value(UncertainBool::bernoulli(0.5))];
    let logic = AggregateLogic::Some(1);
    for (threshold, expected) in [(0.1, true), (0.9, false)] {
        let res = monadic_collection_utils::aggregate_effects(&effects, &logic, Some(threshold));
        assert_eq!(sample(res), expected, "{threshold}");
    }
}

fn sample(res: Result<CausalEffect<UncertainBool>, deep_causality::CausalityError>) -> bool {
    res.expect("the effects aggregate")
        .into_value()
        .expect("the aggregate holds a value")
        .sample_from_entropy()
        .expect("a point mass samples")
}

/// The three modes over every pattern of two point masses.
#[test]
fn test_aggregate_uncertain_bool_truth_table() {
    for a in [false, true] {
        for b in [false, true] {
            let effects = [a, b].map(|x| CausalEffect::value(UncertainBool::point(x)));
            for (logic, expected) in [
                (AggregateLogic::All, a && b),
                (AggregateLogic::Any, a || b),
                (AggregateLogic::None, !(a || b)),
            ] {
                let res = monadic_collection_utils::aggregate_effects(&effects, &logic, Some(0.5));
                assert_eq!(sample(res), expected, "{logic:?} {a} {b}");
            }
        }
    }
}

/// No mode has a value for an empty collection, `Some(0)` included.
#[test]
fn test_aggregate_empty_is_an_error_in_every_mode() {
    let expected = deep_causality::CausalityError::EmptyCollection();
    for logic in [
        AggregateLogic::All,
        AggregateLogic::Any,
        AggregateLogic::None,
        AggregateLogic::Some(0),
    ] {
        let res = monadic_collection_utils::aggregate_effects::<bool>(&[], &logic, None);
        assert_eq!(res, Err(expected.clone()));
        let res = monadic_collection_utils::aggregate_effects::<f64>(&[], &logic, None);
        assert_eq!(res, Err(expected.clone()));
        let res =
            monadic_collection_utils::aggregate_effects::<UncertainBool>(&[], &logic, Some(0.5));
        assert_eq!(res.err(), Some(expected.clone()));
    }
}
