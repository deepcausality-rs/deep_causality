/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! One contract for every container of observations: a slice, `Vec`, `VecDeque`, `HashMap` and
//! `BTreeMap` count and rate their items alike.

use deep_causality::{Identifiable, ObservableReasoning, Observation};
use std::collections::{BTreeMap, HashMap, VecDeque};

/// Against the threshold 10 and the effect 1, items 1 and 2 count (2 sits on the threshold),
/// 3 falls short of the threshold, 4 shows another effect and 5 fails both.
fn items() -> [Observation; 5] {
    [
        Observation::new(1, 12.0, 1.0),
        Observation::new(2, 10.0, 1.0),
        Observation::new(3, 9.0, 1.0),
        Observation::new(4, 12.0, 0.0),
        Observation::new(5, 9.0, 0.0),
    ]
}

fn check<C: ObservableReasoning<Observation> + ?Sized>(filled: &C, empty: &C) {
    assert_eq!(filled.len(), 5);
    assert!(!filled.is_empty());
    let mut ids: Vec<u64> = filled.get_all_items().iter().map(|o| o.id()).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 2, 3, 4, 5]);

    assert_eq!(filled.number_observation(10.0, 1.0), 2.0);
    assert_eq!(filled.number_non_observation(10.0, 1.0), 3.0);
    assert!((filled.percent_observation(10.0, 1.0) - 0.4).abs() < 1e-15);
    assert!((filled.percent_non_observation(10.0, 1.0) - 0.6).abs() < 1e-15);

    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());
    assert!(empty.get_all_items().is_empty());
    assert_eq!(empty.number_observation(10.0, 1.0), 0.0);
    assert_eq!(empty.number_non_observation(10.0, 1.0), 0.0);
    assert_eq!(empty.percent_observation(10.0, 1.0), 0.0);
}

#[test]
fn test_slice() {
    check::<[Observation]>(&items(), &[]);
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
    check(
        &HashMap::from(items().map(|o| (o.id(), o))),
        &HashMap::new(),
    );
}

#[test]
fn test_btree_map() {
    check(
        &BTreeMap::from(items().map(|o| (o.id(), o))),
        &BTreeMap::new(),
    );
}
