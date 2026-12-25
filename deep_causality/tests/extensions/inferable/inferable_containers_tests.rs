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

/// Of five items, three are inferable (10, 11, 13), two inverse inferable (12, 13) and one is
/// both (13). Item 14 is neither.
fn items() -> [Item; 5] {
    [
        item(10, true, false),
        item(11, true, false),
        item(12, false, true),
        item(13, true, true),
        item(14, false, false),
    ]
}

fn sorted_ids(items: Vec<&Item>) -> Vec<u64> {
    let mut ids: Vec<u64> = items.into_iter().map(|i| i.id).collect();
    ids.sort_unstable();
    ids
}

fn check_mixed<C: InferableReasoning<Item> + ?Sized>(col: &C) {
    assert_eq!(col.len(), 5);
    assert!(!col.is_empty());
    assert_eq!(sorted_ids(col.get_all_items()), [10, 11, 12, 13, 14]);
    assert_eq!(sorted_ids(col.get_all_inferable()), [10, 11, 13]);
    assert_eq!(sorted_ids(col.get_all_inverse_inferable()), [12, 13]);
    assert_eq!(sorted_ids(col.get_all_non_inferable()), [13]);

    assert_eq!(col.number_inferable(), 3.0);
    assert_eq!(col.number_inverse_inferable(), 2.0);
    assert_eq!(col.number_non_inferable(), 1.0);

    // 3/5, 2/5 and 1/5.
    assert!((col.percent_inferable() - 60.0).abs() < 1e-12);
    assert!((col.percent_inverse_inferable() - 40.0).abs() < 1e-12);
    assert!((col.percent_non_inferable() - 20.0).abs() < 1e-12);
    // Four of five items are decidable: 1 - 4/5.
    assert!((col.conjoint_delta() - 0.2).abs() < 1e-12);

    assert!(!col.all_inferable());
    assert!(!col.all_inverse_inferable());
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

/// One dissenting item in the last place decides the two universal questions, and one
/// undecidable item in the last place decides the third.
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
    assert!([item(1, true, false), item(2, true, true)].all_non_inferable());
}
