/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Agreement of the two `ArrowCore` interpreters, and the order in which the Kleisli interpreter
//! runs its effects.
//!
//! `interpret` and `interpret_kleisli` share no code. At `BoxWitness`, whose monad adds no effect,
//! they must agree on every term and every input shape. At `VecWitness` the result order spells out
//! the effect order: the effect that runs first is the slowest-varying index.

use deep_causality_haft::{ArrowCore, ArrowVal, BoxWitness, VecWitness};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Op {
    Inc,
    Double,
}

fn act(op: &Op, x: i64) -> i64 {
    match op {
        Op::Inc => x + 1,
        Op::Double => x * 2,
    }
}

/// Non-deterministic action: the plain result, then the plain result shifted by 100 or by 1000.
fn branch(op: &Op, x: i64) -> Vec<i64> {
    let shift = match op {
        Op::Inc => 100,
        Op::Double => 1000,
    };
    vec![act(op, x), act(op, x) + shift]
}

fn leaf(x: i64) -> ArrowVal<i64> {
    ArrowVal::Leaf(x)
}

fn inc() -> Box<ArrowCore<Op>> {
    Box::new(ArrowCore::Gen(Op::Inc))
}

fn double() -> Box<ArrowCore<Op>> {
    Box::new(ArrowCore::Gen(Op::Double))
}

fn one_term_per_constructor() -> Vec<ArrowCore<Op>> {
    vec![
        ArrowCore::Id,
        ArrowCore::Gen(Op::Inc),
        ArrowCore::Compose(inc(), double()),
        ArrowCore::First(inc()),
        ArrowCore::Second(inc()),
        ArrowCore::Split(inc(), double()),
        ArrowCore::Fanout(inc(), double()),
        ArrowCore::Left(inc()),
        ArrowCore::Right(inc()),
        ArrowCore::Choice(inc(), double()),
        ArrowCore::Fanin(inc(), double()),
    ]
}

fn one_input_per_shape() -> Vec<ArrowVal<i64>> {
    vec![
        leaf(3),
        ArrowVal::pair(leaf(3), leaf(7)),
        ArrowVal::inl(leaf(3)),
        ArrowVal::inr(leaf(3)),
        ArrowVal::pair(ArrowVal::inl(leaf(3)), ArrowVal::pair(leaf(5), leaf(7))),
        ArrowVal::inl(ArrowVal::pair(leaf(3), leaf(7))),
        ArrowVal::inr(ArrowVal::inl(leaf(3))),
    ]
}

#[test]
fn test_interpreters_agree_at_an_effect_free_monad() {
    let phi = |op: &Op, x: i64| Box::new(act(op, x));
    let mut terms = one_term_per_constructor();
    // Every ordered pair of constructors, so each arm also sees non-generator subterms.
    for f in one_term_per_constructor() {
        for g in one_term_per_constructor() {
            terms.push(ArrowCore::Compose(Box::new(f.clone()), Box::new(g.clone())));
            terms.push(ArrowCore::Split(Box::new(f.clone()), Box::new(g.clone())));
            terms.push(ArrowCore::Fanin(Box::new(f.clone()), Box::new(g)));
        }
    }
    for term in terms {
        for input in one_input_per_shape() {
            assert_eq!(
                *term.interpret_kleisli::<BoxWitness, i64, _>(&phi, input.clone()),
                term.interpret(&act, input.clone()),
                "term {term:?} on {input:?}"
            );
        }
    }
}

#[test]
fn test_interpret_passes_mismatched_shapes_through() {
    let unchanged = [
        (ArrowCore::Gen(Op::Inc), ArrowVal::inl(leaf(3))),
        (ArrowCore::First(inc()), ArrowVal::inl(leaf(3))),
        (ArrowCore::Second(inc()), ArrowVal::inr(leaf(3))),
        (ArrowCore::Split(inc(), double()), ArrowVal::inl(leaf(3))),
        (ArrowCore::Left(inc()), ArrowVal::inr(leaf(3))),
        (ArrowCore::Left(inc()), leaf(3)),
        (ArrowCore::Right(inc()), ArrowVal::inl(leaf(3))),
        (ArrowCore::Right(inc()), ArrowVal::pair(leaf(3), leaf(7))),
        (
            ArrowCore::Choice(inc(), double()),
            ArrowVal::pair(leaf(3), leaf(7)),
        ),
        (
            ArrowCore::Fanin(inc(), double()),
            ArrowVal::pair(leaf(3), leaf(7)),
        ),
    ];
    for (term, input) in unchanged {
        assert_eq!(term.interpret(&act, input.clone()), input, "term {term:?}");
    }
}

#[test]
fn test_kleisli_split_runs_the_left_effect_first() {
    let out = ArrowCore::Split(inc(), double())
        .interpret_kleisli::<VecWitness, i64, _>(&branch, ArrowVal::pair(leaf(1), leaf(5)));
    assert_eq!(
        out,
        vec![
            ArrowVal::pair(leaf(2), leaf(10)),
            ArrowVal::pair(leaf(2), leaf(1010)),
            ArrowVal::pair(leaf(102), leaf(10)),
            ArrowVal::pair(leaf(102), leaf(1010)),
        ]
    );
}

#[test]
fn test_kleisli_fanout_runs_the_left_effect_first() {
    let out = ArrowCore::Fanout(inc(), double())
        .interpret_kleisli::<VecWitness, i64, _>(&branch, leaf(1));
    assert_eq!(
        out,
        vec![
            ArrowVal::pair(leaf(2), leaf(2)),
            ArrowVal::pair(leaf(2), leaf(1002)),
            ArrowVal::pair(leaf(102), leaf(2)),
            ArrowVal::pair(leaf(102), leaf(1002)),
        ]
    );
}

#[test]
fn test_kleisli_compose_threads_every_branch() {
    // inc: 1 -> {2, 102}; double on each: {4, 1004}, {204, 1204}
    let out = ArrowCore::Compose(inc(), double())
        .interpret_kleisli::<VecWitness, i64, _>(&branch, leaf(1));
    assert_eq!(out, vec![leaf(4), leaf(1004), leaf(204), leaf(1204)]);
}
