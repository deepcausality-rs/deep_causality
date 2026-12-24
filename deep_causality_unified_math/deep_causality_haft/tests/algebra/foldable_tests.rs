/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of `Foldable`. The fold step `acc * 10 + x` is neither commutative nor associative, so its
//! result spells out the visiting order digit by digit. The per-witness value tests live in
//! `tests/extensions`.

use std::collections::{BTreeMap, LinkedList, VecDeque};

use deep_causality_algebra::Monoid;
use deep_causality_haft::{
    BTreeMapWitness, BoxWitness, Foldable, Functor, LinkedListWitness, OptionWitness,
    ResultWitness, VecDequeWitness, VecWitness,
};

fn digits(acc: i32, x: i32) -> i32 {
    acc * 10 + x
}

/// The free monoid on characters: concatenation, which does not commute.
#[derive(Debug, Clone, PartialEq)]
struct Text(String);

impl Monoid for Text {
    fn empty() -> Self {
        Text(String::new())
    }

    fn combine(self, other: Self) -> Self {
        Text(self.0 + &other.0)
    }
}

#[test]
fn test_fold_visits_sequences_front_to_back() {
    assert_eq!(VecWitness::fold(vec![3, 1, 2], 9, digits), 9312);
    assert_eq!(
        VecDequeWitness::fold(VecDeque::from([3, 1, 2]), 9, digits),
        9312
    );
    assert_eq!(
        LinkedListWitness::fold(LinkedList::from([3, 1, 2]), 9, digits),
        9312
    );
}

#[test]
fn test_fold_visits_b_tree_map_in_key_order() {
    // Insertion order is c, a, b; key order is a, b, c.
    let map = BTreeMap::from([("c", 3), ("a", 1), ("b", 2)]);
    assert_eq!(BTreeMapWitness::fold(map, 9, digits), 9123);
}

#[test]
fn test_fold_passes_the_accumulator_first_on_single_value_witnesses() {
    assert_eq!(OptionWitness::fold(Some(4), 9, digits), 94);
    assert_eq!(BoxWitness::fold(Box::new(4), 9, digits), 94);
    assert_eq!(ResultWitness::fold(Ok::<i32, String>(4), 9, digits), 94);
    // An empty structure returns the initial accumulator.
    assert_eq!(OptionWitness::fold(None, 9, digits), 9);
    assert_eq!(ResultWitness::fold(Err::<i32, i32>(4), 9, digits), 9);
}

#[test]
fn test_fold_fuses_with_fmap() {
    // fold(fmap(xs, g), z, f) == fold(xs, z, |acc, a| f(acc, g(a)))
    let g = |x: i32| 9 - x;
    let mapped_first = VecWitness::fold(VecWitness::fmap(vec![3, 1, 2], g), 0, digits);
    let fused = VecWitness::fold(vec![3, 1, 2], 0, |acc, a| digits(acc, g(a)));
    assert_eq!(mapped_first, fused);
    assert_eq!(fused, 687);
}

#[test]
fn test_fold_map_combines_left_to_right() {
    let spell = |c: char| Text(c.to_string());
    assert_eq!(
        VecWitness::fold_map(vec!['a', 'b', 'c'], spell),
        Text("abc".to_string())
    );

    // Homomorphism over a non-commutative monoid: concatenation maps to `combine`, in order.
    let whole = VecWitness::fold_map(vec!['a', 'b', 'c', 'd'], spell);
    let parts = VecWitness::fold_map(vec!['a', 'b'], spell)
        .combine(VecWitness::fold_map(vec!['c', 'd'], spell));
    assert_eq!(whole, parts);

    assert_eq!(VecWitness::fold_map(Vec::new(), spell), Text::empty());
}
