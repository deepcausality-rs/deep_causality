/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The functor laws on every built-in witness. The two maps do not commute, so an implementation
//! that applies them in the wrong order, or applies one of them twice, fails the composition law.

use std::collections::{BTreeMap, LinkedList, VecDeque};

use deep_causality_haft::{
    BTreeMapWitness, BoxWitness, Functor, HKT, LinkedListWitness, OptionWitness, ResultWitness,
    VecDequeWitness, VecWitness,
};

fn inc(x: i32) -> i32 {
    x + 1
}

fn double(x: i32) -> i32 {
    x * 2
}

fn assert_functor_laws<W>(build: impl Fn() -> W::Type<i32>, inc_then_double: W::Type<i32>)
where
    W: HKT + Functor<W>,
    W::Type<i32>: PartialEq + core::fmt::Debug,
{
    // Identity: fmap(x, id) == x
    assert_eq!(W::fmap(build(), |a: i32| a), build());

    // Composition: fmap(x, g . f) == fmap(fmap(x, f), g), and both equal the hand-computed value.
    let fused = W::fmap(build(), |a| double(inc(a)));
    let chained = W::fmap(W::fmap(build(), inc), double);
    assert_eq!(fused, chained);
    assert_eq!(chained, inc_then_double);
}

#[test]
fn test_functor_laws_option() {
    assert_functor_laws::<OptionWitness>(|| Some(5), Some(12));
    assert_functor_laws::<OptionWitness>(|| None, None);
}

#[test]
fn test_functor_laws_result() {
    assert_functor_laws::<ResultWitness<&'static str>>(|| Ok(5), Ok(12));
    assert_functor_laws::<ResultWitness<&'static str>>(|| Err("e"), Err("e"));
}

#[test]
fn test_functor_laws_box() {
    assert_functor_laws::<BoxWitness>(|| Box::new(5), Box::new(12));
}

#[test]
fn test_functor_laws_sequences() {
    assert_functor_laws::<VecWitness>(|| vec![3, 1, 2], vec![8, 4, 6]);
    assert_functor_laws::<VecDequeWitness>(|| VecDeque::from([3, 1, 2]), VecDeque::from([8, 4, 6]));
    assert_functor_laws::<LinkedListWitness>(
        || LinkedList::from([3, 1, 2]),
        LinkedList::from([8, 4, 6]),
    );
}

#[test]
fn test_functor_laws_b_tree_map() {
    assert_functor_laws::<BTreeMapWitness<&'static str>>(
        || BTreeMap::from([("a", 3), ("b", 1), ("c", 2)]),
        BTreeMap::from([("a", 8), ("b", 4), ("c", 6)]),
    );
}
