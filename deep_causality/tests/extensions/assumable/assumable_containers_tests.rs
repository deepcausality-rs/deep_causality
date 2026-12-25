/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! One contract for every container of assumptions: a slice, `Vec`, `VecDeque`, `HashMap` and
//! `BTreeMap` verify, count and filter their items alike.

use deep_causality::{
    Assumable, AssumableReasoning, Assumption, AssumptionError, Identifiable, PropagatingEffect,
};
use std::collections::{BTreeMap, HashMap, VecDeque};

fn holds(_: &[PropagatingEffect<f64>]) -> Result<bool, AssumptionError> {
    Ok(true)
}
fn fails(_: &[PropagatingEffect<f64>]) -> Result<bool, AssumptionError> {
    Ok(false)
}

fn data() -> [PropagatingEffect<f64>; 1] {
    [PropagatingEffect::from_value(1.0)]
}

/// Item 1 is tested and valid, item 2 tested and invalid, items 3 and 4 untested.
fn items() -> Result<[Assumption; 4], AssumptionError> {
    let items = [
        Assumption::new(1, "holds".to_string(), holds),
        Assumption::new(2, "fails".to_string(), fails),
        Assumption::new(3, "holds".to_string(), holds),
        Assumption::new(4, "holds".to_string(), holds),
    ];
    assert!(items[0].verify_assumption(&data())?);
    assert!(!items[1].verify_assumption(&data())?);
    Ok(items)
}

fn sorted_ids(items: Vec<&Assumption>) -> Vec<u64> {
    let mut ids: Vec<u64> = items.into_iter().map(|a| a.id()).collect();
    ids.sort_unstable();
    ids
}

fn check<C>(filled: &C, empty: &C) -> Result<(), AssumptionError>
where
    C: AssumableReasoning<Assumption> + ?Sized,
{
    assert_eq!(filled.len(), 4);
    assert!(!filled.is_empty());
    assert_eq!(sorted_ids(filled.get_all_items()), [1, 2, 3, 4]);
    assert_eq!(sorted_ids(filled.get_all_valid_assumptions()), [1]);
    assert_eq!(sorted_ids(filled.get_all_invalid_assumptions()), [2, 3, 4]);
    assert_eq!(sorted_ids(filled.get_all_tested_assumptions()), [1, 2]);
    assert_eq!(sorted_ids(filled.get_all_untested_assumptions()), [3, 4]);
    assert_eq!(filled.number_assumption_valid(), 1.0);
    assert_eq!(filled.percent_assumption_valid()?, 25.0);
    assert!(!filled.all_assumptions_tested());
    assert!(!filled.all_assumptions_valid());

    // Verifying tests every item. Three of the four hold.
    filled.verify_all_assumptions(&data())?;
    assert!(filled.all_assumptions_tested());
    assert!(!filled.all_assumptions_valid());
    assert_eq!(sorted_ids(filled.get_all_valid_assumptions()), [1, 3, 4]);
    assert_eq!(filled.percent_assumption_valid()?, 75.0);

    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());
    assert!(empty.get_all_items().is_empty());
    assert_eq!(empty.number_assumption_valid(), 0.0);
    assert!(matches!(
        empty.percent_assumption_valid(),
        Err(AssumptionError::EvaluationFailed(_))
    ));
    Ok(())
}

#[test]
fn test_slice() -> Result<(), AssumptionError> {
    check::<[Assumption]>(&items()?, &[])
}

#[test]
fn test_vec() -> Result<(), AssumptionError> {
    check(&Vec::from(items()?), &Vec::new())
}

#[test]
fn test_vec_deque() -> Result<(), AssumptionError> {
    check(&VecDeque::from(items()?), &VecDeque::new())
}

#[test]
fn test_hash_map() -> Result<(), AssumptionError> {
    check(
        &HashMap::from(items()?.map(|a| (a.id(), a))),
        &HashMap::new(),
    )
}

#[test]
fn test_btree_map() -> Result<(), AssumptionError> {
    check(
        &BTreeMap::from(items()?.map(|a| (a.id(), a))),
        &BTreeMap::new(),
    )
}
