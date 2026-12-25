/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! One contract for every container that carries causable items: a slice, `Vec`, `VecDeque`,
//! `HashMap` and `BTreeMap` answer the accessor questions alike and reason alike.
//!
//! The functions take the container through the trait bound, so a call resolves to the trait
//! method and not to an inherent method of the same name.

use deep_causality::*;
use deep_causality_haft::LogAddEntry;
use std::collections::{BTreeMap, HashMap, VecDeque};

type Item = Causaloid<f64, bool, u64, ()>;

fn above_one(x: f64) -> PropagatingEffect<bool> {
    PropagatingEffect::from_value(x > 1.0)
}
fn above_two(x: f64) -> PropagatingEffect<bool> {
    PropagatingEffect::from_value(x > 2.0)
}
fn above_three(x: f64) -> PropagatingEffect<bool> {
    PropagatingEffect::from_value(x > 3.0)
}

/// Items 11, 12 and 13 fire above 1, 2 and 3.
fn items() -> [Item; 3] {
    [
        Causaloid::new(11, above_one, "above one"),
        Causaloid::new(12, above_two, "above two"),
        Causaloid::new(13, above_three, "above three"),
    ]
}

/// The same items under keys that differ from the item ids.
fn keyed() -> [(u8, Item); 3] {
    let [a, b, c] = items();
    [(1, a), (2, b), (3, c)]
}

fn sorted_ids<'a>(items: impl IntoIterator<Item = &'a Item>) -> Vec<u64> {
    let mut ids: Vec<u64> = items.into_iter().map(|c| c.id()).collect();
    ids.sort_unstable();
    ids
}

fn check_accessors<C>(col: &C)
where
    C: CausableCollectionAccessor<f64, bool, Item> + ?Sized,
{
    assert_eq!(col.len(), 3);
    assert!(!col.is_empty());
    assert_eq!(sorted_ids(col.get_all_items()), [11, 12, 13]);
    assert_eq!(sorted_ids(&col.to_vec()), [11, 12, 13]);
    for id in [11, 12, 13] {
        assert_eq!(col.get_item_by_id(id).map(|c| c.id()), Some(id));
    }
    // 1, 2 and 3 are map keys, not item ids.
    for id in [1, 2, 3, 14] {
        assert!(col.get_item_by_id(id).is_none());
    }
}

/// The input 2.5 exceeds 1 and 2 but not 3: two of three items fire.
fn check_aggregation<C>(col: &C)
where
    C: MonadicCausableCollection<f64, bool, Item>
        + StatefulMonadicCausableCollection<f64, bool, u64, (), Item>
        + ?Sized,
{
    let effect = PropagatingEffect::from_value(2.5);
    let process = PropagatingProcess::new(Ok(CausalEffect::value(2.5)), 7, None, EffectLog::new());
    for (logic, expected) in [
        (AggregateLogic::All, false),
        (AggregateLogic::Any, true),
        (AggregateLogic::None, false),
        (AggregateLogic::Some(0), true),
        (AggregateLogic::Some(2), true),
        (AggregateLogic::Some(3), false),
        (AggregateLogic::Some(4), false),
    ] {
        let stateless = col.evaluate_collection(&effect, &logic, None);
        assert_eq!(stateless.value(), Some(&expected), "{logic:?}");
        let stateful = col.evaluate_collection_stateful(&process, &logic, None);
        assert_eq!(stateful.value(), Some(&expected), "{logic:?}");
        assert_eq!(*stateful.state(), 7);
    }
}

/// The log holds the entries of each item once and in the order the container lists its items.
/// Both evaluation forms write the same log. The stateful form puts the incoming entries first.
fn check_log<C>(col: &C)
where
    C: MonadicCausableCollection<f64, bool, Item>
        + StatefulMonadicCausableCollection<f64, bool, u64, (), Item>
        + ?Sized,
{
    let mut expected = Vec::new();
    for item in col.get_all_items() {
        let id = item.id();
        expected.push(format!("Causaloid {id}: Incoming effect: Value(2.5)"));
        expected.push(format!(
            "Causaloid {id}: Outgoing effect: Value({})",
            id < 13
        ));
    }

    let effect = PropagatingEffect::from_value(2.5);
    let stateless = col.evaluate_collection(&effect, &AggregateLogic::All, None);
    assert_eq!(stateless.logs().messages().collect::<Vec<_>>(), expected);

    let mut upstream = EffectLog::new();
    upstream.add_entry("upstream");
    expected.insert(0, "upstream".to_string());
    let process = PropagatingProcess::new(Ok(CausalEffect::value(2.5)), 0, None, upstream);
    let stateful = col.evaluate_collection_stateful(&process, &AggregateLogic::All, None);
    assert_eq!(stateful.logs().messages().collect::<Vec<_>>(), expected);
}

/// An empty container answers with no items, and both evaluation forms report the empty
/// collection while keeping the incoming log and state.
fn check_empty<C>(col: &C)
where
    C: MonadicCausableCollection<f64, bool, Item>
        + StatefulMonadicCausableCollection<f64, bool, u64, (), Item>
        + ?Sized,
{
    assert_eq!(col.len(), 0);
    assert!(col.is_empty());
    assert!(col.get_all_items().is_empty());
    assert!(col.to_vec().is_empty());
    assert!(col.get_item_by_id(11).is_none());

    let mut upstream = EffectLog::new();
    upstream.add_entry("upstream");
    let effect = PropagatingEffect::from_value_with_log(2.5, upstream.clone());
    let process = PropagatingProcess::new(Ok(CausalEffect::value(2.5)), 7, None, upstream);
    for logic in [
        AggregateLogic::All,
        AggregateLogic::Any,
        AggregateLogic::None,
        AggregateLogic::Some(0),
    ] {
        let stateless = col.evaluate_collection(&effect, &logic, None);
        assert_eq!(stateless.error(), Some(&CausalityError::EmptyCollection()));
        assert!(stateless.logs().messages().eq(["upstream"]));

        let stateful = col.evaluate_collection_stateful(&process, &logic, None);
        assert_eq!(stateful.error(), Some(&CausalityError::EmptyCollection()));
        assert!(stateful.logs().messages().eq(["upstream"]));
        assert_eq!(*stateful.state(), 7);
    }
}

fn check<C>(filled: &C, empty: &C)
where
    C: MonadicCausableCollection<f64, bool, Item>
        + StatefulMonadicCausableCollection<f64, bool, u64, (), Item>
        + ?Sized,
{
    check_accessors(filled);
    check_aggregation(filled);
    check_log(filled);
    check_empty(empty);
}

#[test]
fn test_slice() {
    check::<[Item]>(&items(), &[]);
}

#[test]
fn test_vec() {
    // `Vec` reasons through its slice.
    check(Vec::from(items()).as_slice(), Vec::new().as_slice());
}

#[test]
fn test_vec_deque() {
    check(&VecDeque::from(items()), &VecDeque::new());
}

#[test]
fn test_hash_map() {
    check(&HashMap::from(keyed()), &HashMap::new());
}

#[test]
fn test_btree_map() {
    check(&BTreeMap::from(keyed()), &BTreeMap::new());
}

/// An error on the incoming effect is returned with its log, before the items or the emptiness of
/// the container are looked at.
#[test]
fn test_incoming_error_wins() {
    let error = CausalityError::MaxStepsExceeded();
    let mut upstream = EffectLog::new();
    upstream.add_entry("upstream");
    let effect = PropagatingEffect::new(Err(error.clone()), (), None, upstream);
    for col in [&items()[..], &[]] {
        let out = col.evaluate_collection(&effect, &AggregateLogic::All, None);
        assert_eq!(out.error(), Some(&error));
        assert!(out.logs().messages().eq(["upstream"]));
    }
}
