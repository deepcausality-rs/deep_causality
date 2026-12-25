/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! One contract for every container of inferable items: a slice, `Vec`, `VecDeque`, `HashMap` and
//! `BTreeMap` count, filter and rate their items alike.

use deep_causality::*;
use std::collections::{BTreeMap, HashMap, VecDeque};

/// An item whose two verdicts are given. An [`Inference`] cannot hold both at once.
#[derive(Debug)]
struct Item {
    id: u64,
    inferable: bool,
    inverse: bool,
}

impl Identifiable for Item {
    fn id(&self) -> u64 {
        self.id
    }
}

impl Inferable for Item {
    fn question(&self) -> DescriptionValue {
        DescriptionValue::from("item")
    }
    fn observation(&self) -> NumericalValue {
        0.5
    }
    fn threshold(&self) -> NumericalValue {
        0.5
    }
    fn effect(&self) -> NumericalValue {
        1.0
    }
    fn target(&self) -> NumericalValue {
        1.0
    }
    fn is_inferable(&self) -> bool {
        self.inferable
    }
    fn is_inverse_inferable(&self) -> bool {
        self.inverse
    }
}

fn item(id: u64, inferable: bool, inverse: bool) -> Item {
    Item {
        id,
        inferable,
        inverse,
    }
}

/// Of ten items, three are inferable (10, 11, 13), two inverse inferable (12, 13) and one is
/// both (13). Six items (14 to 19) are neither, hence non-inferable.
fn items() -> [Item; 10] {
    [
        item(10, true, false),
        item(11, true, false),
        item(12, false, true),
        item(13, true, true),
        item(14, false, false),
        item(15, false, false),
        item(16, false, false),
        item(17, false, false),
        item(18, false, false),
        item(19, false, false),
    ]
}

fn sorted_ids(items: Vec<&Item>) -> Vec<u64> {
    let mut ids: Vec<u64> = items.into_iter().map(|i| i.id).collect();
    ids.sort_unstable();
    ids
}

fn check_mixed<C: InferableReasoning<Item> + ?Sized>(col: &C) {
    assert_eq!(col.len(), 10);
    assert!(!col.is_empty());
    assert!(sorted_ids(col.get_all_items()).into_iter().eq(10..20));
    assert_eq!(sorted_ids(col.get_all_inferable()), [10, 11, 13]);
    assert_eq!(sorted_ids(col.get_all_inverse_inferable()), [12, 13]);
    assert!(
        sorted_ids(col.get_all_non_inferable())
            .into_iter()
            .eq(14..20)
    );

    assert_eq!(col.number_inferable(), 3.0);
    assert_eq!(col.number_inverse_inferable(), 2.0);
    assert_eq!(col.number_non_inferable(), 6.0);

    // 3/10, 2/10 and 6/10.
    assert!((col.percent_inferable() - 30.0).abs() < 1e-12);
    assert!((col.percent_inverse_inferable() - 20.0).abs() < 1e-12);
    assert!((col.percent_non_inferable() - 60.0).abs() < 1e-12);
    // Four of ten items are explained: 1 - 4/10.
    assert!((col.conjoint_delta() - 0.6).abs() < 1e-12);

    assert!(!col.all_inferable());
    assert!(!col.all_inverse_inferable());
    assert!(!col.all_non_inferable());
}

fn check_empty<C: InferableReasoning<Item> + ?Sized>(col: &C) {
    assert_eq!(col.len(), 0);
    assert!(col.is_empty());
    assert!(col.get_all_items().is_empty());
    assert!(col.get_all_inferable().is_empty());
    assert!(col.get_all_inverse_inferable().is_empty());
    assert!(col.get_all_non_inferable().is_empty());
    assert_eq!(col.number_inferable(), 0.0);
    assert_eq!(col.number_inverse_inferable(), 0.0);
    assert_eq!(col.number_non_inferable(), 0.0);
    assert_eq!(col.percent_inferable(), 0.0);
    assert_eq!(col.percent_inverse_inferable(), 0.0);
    assert_eq!(col.percent_non_inferable(), 0.0);
    assert_eq!(col.conjoint_delta(), 1.0);
    // A statement about every item of an empty collection holds.
    assert!(col.all_inferable());
    assert!(col.all_inverse_inferable());
    assert!(col.all_non_inferable());
}

fn check<C: InferableReasoning<Item> + ?Sized>(mixed: &C, empty: &C) {
    check_mixed(mixed);
    check_empty(empty);
}

#[test]
fn test_slice() {
    check::<[Item]>(&items(), &[]);
}

#[test]
fn test_vec() {
    check(&Vec::from(items()), &Vec::new());
}

#[test]
fn test_vec_deque() {
    check(&VecDeque::from(items()), &VecDeque::new());
}

#[test]
fn test_hash_map() {
    check(&HashMap::from(items().map(|i| (i.id, i))), &HashMap::new());
}

#[test]
fn test_btree_map() {
    check(
        &BTreeMap::from(items().map(|i| (i.id, i))),
        &BTreeMap::new(),
    );
}

/// One dissenting item in the last place decides each of the three universal questions.
#[test]
fn test_every_item_is_consulted() {
    let inferable = [item(1, true, false), item(2, true, false)];
    assert!(inferable.all_inferable());
    assert!(!inferable.all_inverse_inferable());
    assert!(!inferable.all_non_inferable());

    let inverse = [item(1, false, true), item(2, false, true)];
    assert!(inverse.all_inverse_inferable());
    assert!(!inverse.all_inferable());
    assert!(!inverse.all_non_inferable());

    assert!(![item(1, true, false), item(2, false, true)].all_inferable());
    assert!(![item(1, false, true), item(2, true, false)].all_inverse_inferable());
    let neither = || item(1, false, false);
    assert!([neither(), neither()].all_non_inferable());
    for (inferable, inverse) in [(true, false), (false, true), (true, true)] {
        let dissenting = item(2, inferable, inverse);
        assert!(![neither(), dissenting].all_non_inferable());
    }
}

/// Every inference is inferable, inverse inferable or non-inferable, and exactly one of them. The
/// observation 0.9 lies above the threshold 0.5, and 0.1 below it.
#[test]
fn test_inferences_fall_into_three_classes() {
    let inference =
        |id, observation, target| Inference::new(id, String::new(), observation, 0.5, 1.0, target);
    let col = [
        inference(1, 0.9, 1.0),
        inference(2, 0.1, 1.0),
        inference(3, 0.5, 1.0),
        inference(4, 0.9, 0.0),
        inference(5, 0.1, 0.0),
        inference(6, f64::NAN, 1.0),
        inference(7, 0.9, 1.0),
        inference(8, 0.9, 1.0),
    ];
    let ids = |items: Vec<&Inference>| items.into_iter().map(|i| i.id()).collect::<Vec<_>>();

    assert_eq!(ids(col.get_all_inferable()), [1, 7, 8]);
    assert_eq!(ids(col.get_all_inverse_inferable()), [2]);
    assert_eq!(ids(col.get_all_non_inferable()), [3, 4, 5, 6]);
    assert_eq!(col.percent_inferable(), 37.5);
    assert_eq!(col.percent_inverse_inferable(), 12.5);
    assert_eq!(col.percent_non_inferable(), 50.0);
    assert_eq!(col.conjoint_delta(), 0.5);
    assert!(col[2..6].all_non_inferable());
    assert!(!col[1..6].all_non_inferable());
}
