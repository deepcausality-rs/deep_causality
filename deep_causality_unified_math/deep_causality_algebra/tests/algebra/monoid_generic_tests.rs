/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Law-tests (witnesses) for the generic `Monoid` — left identity, right identity, associativity —
//! over the aggregation carriers. Mirrors `DeepCausalityFormal/Algebra/MonoidGeneric.lean`.

use deep_causality_algebra::{Conjunction, Count, Disjunction, Monoid, Prob};

fn assert_monoid_laws<M: Monoid + Clone + PartialEq + core::fmt::Debug>(x: M, y: M, z: M) {
    // left identity
    assert_eq!(M::empty().combine(x.clone()), x.clone());
    // right identity
    assert_eq!(x.clone().combine(M::empty()), x.clone());
    // associativity
    assert_eq!(
        x.clone().combine(y.clone()).combine(z.clone()),
        x.clone().combine(y.clone().combine(z.clone()))
    );
}

#[test]
fn test_num_monoid_laws() {
    // The boolean carriers have two elements, so all eight triples are checked.
    for x in [false, true] {
        for y in [false, true] {
            for z in [false, true] {
                assert_monoid_laws(Conjunction(x), Conjunction(y), Conjunction(z));
                assert_monoid_laws(Disjunction(x), Disjunction(y), Disjunction(z));
            }
        }
    }
    assert_monoid_laws(Count(2), Count(3), Count(5));
    assert_monoid_laws(Prob(0.5), Prob(0.4), Prob(0.2));
}

#[test]
fn test_conjunction_is_and() {
    // The truth table: true only at (true, true).
    for (x, y, and) in [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        assert_eq!(Conjunction(x).combine(Conjunction(y)), Conjunction(and));
    }
    assert_eq!(Conjunction::empty(), Conjunction(true));
}

#[test]
fn test_disjunction_is_or() {
    // The truth table: false only at (false, false).
    for (x, y, or) in [
        (false, false, false),
        (false, true, true),
        (true, false, true),
        (true, true, true),
    ] {
        assert_eq!(Disjunction(x).combine(Disjunction(y)), Disjunction(or));
    }
    assert_eq!(Disjunction::empty(), Disjunction(false));
}

#[test]
fn test_count_is_add() {
    assert_eq!(Count(2).combine(Count(3)), Count(5));
    assert_eq!(Count::empty(), Count(0));
}

#[test]
fn test_prob_is_product() {
    assert_eq!(Prob(0.5).combine(Prob(0.4)), Prob(0.2));
    assert_eq!(Prob::empty(), Prob(1.0));
}
