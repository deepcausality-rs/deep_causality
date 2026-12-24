/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The applicative laws on the witnesses that can fail them: sequences with several functions and
//! several values, so the effect order is visible, and `Result`, whose errors are distinguishable.
//! The per-witness value tests live in `tests/extensions`.

use std::collections::LinkedList;

use deep_causality_haft::{
    Applicative, BoxWitness, HKT, LinkedListWitness, Monad, OptionWitness, ResultWitness,
    VecWitness,
};

type F = fn(i32) -> i32;

const INC: F = |x| x + 1;
const DOUBLE: F = |x| x * 2;
const NEG: F = |x| -x;

/// Checks identity, homomorphism, interchange, composition, functor compatibility and the
/// agreement of `apply` with the monad-derived `bind(u, |f| fmap(w, f))`.
fn assert_applicative_laws<W>(u: W::Type<F>, v: W::Type<F>, w: W::Type<i32>)
where
    W: HKT + Applicative<W> + Monad<W>,
    W::Type<F>: Clone,
    W::Type<i32>: Clone + PartialEq + core::fmt::Debug,
{
    // Identity: apply(pure(id), w) == w
    assert_eq!(W::apply(W::pure(|a: i32| a), w.clone()), w);

    // Homomorphism: apply(pure(f), pure(x)) == pure(f(x))
    assert_eq!(W::apply(W::pure(DOUBLE), W::pure(5)), W::pure(10));

    // Interchange: apply(u, pure(y)) == apply(pure(|f| f(y)), u)
    assert_eq!(
        W::apply(u.clone(), W::pure(5)),
        W::apply(W::pure(|f: F| f(5)), u.clone())
    );

    // Composition: apply(apply(apply(pure(compose), u), v), w) == apply(u, apply(v, w))
    let compose = |f: F| move |g: F| move |a: i32| f(g(a));
    let lhs = W::apply(
        W::apply(W::apply(W::pure(compose), u.clone()), v.clone()),
        w.clone(),
    );
    let rhs = W::apply(u.clone(), W::apply(v, w.clone()));
    assert_eq!(lhs, rhs);

    // Functor compatibility: fmap(w, f) == apply(pure(f), w)
    assert_eq!(
        W::fmap(w.clone(), DOUBLE),
        W::apply(W::pure(DOUBLE), w.clone())
    );

    // Monad coherence: apply(u, w) == bind(u, |f| fmap(w, f))
    assert_eq!(
        W::apply(u.clone(), w.clone()),
        W::bind(u, |f| W::fmap(w.clone(), f))
    );
}

#[test]
fn test_applicative_laws_vec() {
    assert_applicative_laws::<VecWitness>(vec![INC, DOUBLE], vec![NEG, INC, DOUBLE], vec![3, 7]);
    assert_applicative_laws::<VecWitness>(vec![INC, DOUBLE], vec![], vec![3, 7]);
    assert_applicative_laws::<VecWitness>(vec![INC, DOUBLE], vec![NEG], vec![]);
}

#[test]
fn test_applicative_laws_linked_list() {
    assert_applicative_laws::<LinkedListWitness>(
        LinkedList::from([INC, DOUBLE]),
        LinkedList::from([NEG, INC, DOUBLE]),
        LinkedList::from([3, 7]),
    );
}

#[test]
fn test_applicative_laws_box() {
    assert_applicative_laws::<BoxWitness>(Box::new(INC), Box::new(DOUBLE), Box::new(3));
}

#[test]
fn test_applicative_laws_option() {
    for u in [Some(INC), None] {
        for v in [Some(DOUBLE), None] {
            for w in [Some(3), None] {
                assert_applicative_laws::<OptionWitness>(u, v, w);
            }
        }
    }
}

#[test]
fn test_applicative_laws_result() {
    // Each operand carries its own error, so the law also fixes which error is reported.
    for u in [Ok(INC), Err("u")] {
        for v in [Ok(DOUBLE), Err("v")] {
            for w in [Ok(3), Err("w")] {
                assert_applicative_laws::<ResultWitness<&'static str>>(u, v, w);
            }
        }
    }
}

#[test]
fn test_applicative_vec_iterates_functions_outside_values() {
    // Two functions and three values: the lengths differ, so neither order can pass for the other.
    assert_eq!(
        VecWitness::apply(vec![INC, DOUBLE], vec![10, 20, 30]),
        vec![11, 21, 31, 20, 40, 60]
    );
}

#[test]
fn test_applicative_result_reports_the_function_error_first() {
    let f: Result<F, &str> = Err("function");
    let a: Result<i32, &str> = Err("value");
    assert_eq!(ResultWitness::apply(f, a), Err("function"));
}
