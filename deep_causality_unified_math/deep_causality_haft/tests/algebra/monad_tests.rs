/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The monad laws with steps that branch or fail, so a reordered or dropped branch is visible.
//! The per-witness value tests live in `tests/extensions`.

use std::collections::LinkedList;

use deep_causality_haft::{
    BoxWitness, HKT, LinkedListWitness, Monad, OptionWitness, ResultWitness, VecWitness,
};

fn assert_monad_laws<W>(
    m: W::Type<i32>,
    f: impl Fn(i32) -> W::Type<i32> + Copy,
    g: impl Fn(i32) -> W::Type<i32> + Copy,
) where
    W: HKT + Monad<W>,
    W::Type<i32>: Clone + PartialEq + core::fmt::Debug,
{
    // Left identity: bind(pure(a), f) == f(a)
    for a in [-3, 0, 4] {
        assert_eq!(W::bind(W::pure(a), f), f(a));
    }
    // Right identity: bind(m, pure) == m
    assert_eq!(W::bind(m.clone(), W::pure), m);
    // Associativity: bind(bind(m, f), g) == bind(m, |x| bind(f(x), g))
    assert_eq!(
        W::bind(W::bind(m.clone(), f), g),
        W::bind(m.clone(), |x| W::bind(f(x), g))
    );
    // `join` flattens what `fmap` nests: join(fmap(m, f)) == bind(m, f)
    assert_eq!(W::join(W::fmap(m.clone(), f)), W::bind(m, f));
}

/// Produces zero, one or two results depending on the input.
fn branch(x: i32) -> Vec<i32> {
    match x.rem_euclid(3) {
        0 => vec![],
        1 => vec![x + 1],
        _ => vec![x * 2, x - 1],
    }
}

#[test]
fn test_monad_laws_vec() {
    let g = |x: i32| vec![x, x * 10];
    assert_monad_laws::<VecWitness>(vec![1, 2, 3, 5], branch, g);
    assert_eq!(
        VecWitness::bind(vec![1, 2, 3, 5], branch),
        vec![2, 4, 1, 10, 4]
    );
}

#[test]
fn test_monad_laws_linked_list() {
    let f = |x: i32| branch(x).into_iter().collect();
    let g = |x: i32| LinkedList::from([x, x * 10]);
    assert_monad_laws::<LinkedListWitness>(LinkedList::from([1, 2, 3, 5]), f, g);
}

#[test]
fn test_monad_laws_box() {
    assert_monad_laws::<BoxWitness>(Box::new(3), |x| Box::new(x + 1), |x| Box::new(x * 2));
}

#[test]
fn test_monad_laws_option() {
    let f = |x: i32| (x > 0).then_some(x + 1);
    let g = |x: i32| (x % 2 == 0).then_some(x * 10);
    for m in [Some(5), Some(4), Some(-1), None] {
        assert_monad_laws::<OptionWitness>(m, f, g);
    }
}

#[test]
fn test_monad_laws_result() {
    let f = |x: i32| if x > 0 { Ok(x + 1) } else { Err("f") };
    let g = |x: i32| if x % 2 == 0 { Ok(x * 10) } else { Err("g") };
    for m in [Ok(5), Ok(4), Ok(-1), Err("m")] {
        assert_monad_laws::<ResultWitness<&'static str>>(m, f, g);
    }
}

#[test]
fn test_join_concatenates_in_order() {
    assert_eq!(
        VecWitness::join(vec![vec![3, 1], vec![], vec![2]]),
        vec![3, 1, 2]
    );
}
