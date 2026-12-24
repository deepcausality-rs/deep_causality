/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{EndoArrow, Endomorphism, FnMorphism, Lift};

fn inc(x: i32) -> i32 {
    x + 1
}

/// Decrement toward a fixpoint at zero: `max(x - 1, 0)`.
fn dec_to_zero(x: i32) -> i32 {
    if x > 0 { x - 1 } else { 0 }
}

#[test]
fn test_iterate_n_applies_exactly_n_times() {
    let f: fn(i32) -> i32 = inc;
    let r = <FnMorphism as Endomorphism<FnMorphism>>::iterate_n(&f, 0, 5);
    assert_eq!(r, 5);
}

#[test]
fn test_iterate_n_zero_is_identity() {
    let f: fn(i32) -> i32 = inc;
    let r = <FnMorphism as Endomorphism<FnMorphism>>::iterate_n(&f, 7, 0);
    assert_eq!(r, 7);
}

#[test]
fn test_iterate_to_fixpoint_reaches_and_reports_convergence() {
    let f: fn(i32) -> i32 = dec_to_zero;
    let (value, converged) =
        <FnMorphism as Endomorphism<FnMorphism>>::iterate_to_fixpoint(&f, 5, 100);
    assert_eq!(value, 0);
    assert!(converged);
    // The returned value is a true fixpoint: applying once more leaves it unchanged.
    assert_eq!(
        <FnMorphism as deep_causality_haft::Morphism<FnMorphism>>::apply(&f, value),
        value
    );
}

#[test]
fn test_iterate_to_fixpoint_step_bound_reports_non_convergence() {
    let f: fn(i32) -> i32 = inc; // never reaches a fixpoint
    let (value, converged) =
        <FnMorphism as Endomorphism<FnMorphism>>::iterate_to_fixpoint(&f, 0, 3);
    assert!(!converged);
    assert_eq!(value, 3); // stopped after exactly max_steps applications
}

#[test]
fn test_iterate_until_returns_first_value_meeting_predicate() {
    let f: fn(i32) -> i32 = inc;
    let (value, met) =
        <FnMorphism as Endomorphism<FnMorphism>>::iterate_until(&f, 0, |x| *x >= 10, 100);
    assert!(met);
    assert_eq!(value, 10);
}

#[test]
fn test_iterate_until_predicate_true_initially() {
    let f: fn(i32) -> i32 = inc;
    let (value, met) =
        <FnMorphism as Endomorphism<FnMorphism>>::iterate_until(&f, 42, |x| *x >= 10, 100);
    assert!(met);
    assert_eq!(value, 42); // no application needed
}

#[test]
fn test_iterate_until_step_bound_reports_unmet() {
    let f: fn(i32) -> i32 = inc;
    let (value, met) =
        <FnMorphism as Endomorphism<FnMorphism>>::iterate_until(&f, 0, |x| *x >= 100, 5);
    assert!(!met);
    assert_eq!(value, 5);
}

#[test]
fn test_iterate_n_composes_a_non_commuting_step() {
    // x -> 2x + 1 has the closed form 2^n (x + 1) - 1.
    let f: fn(i32) -> i32 = |x| 2 * x + 1;
    assert_eq!(FnMorphism::iterate_n(&f, 4, 6), 64 * 5 - 1);
    assert_eq!(Lift::new(f).iterate_n(4, 6), 64 * 5 - 1);
}

#[test]
fn test_iterate_to_fixpoint_step_bound_is_exact_on_both_layers() {
    // Five steps reach 0; the sixth application is the one that observes the fixpoint.
    let f: fn(i32) -> i32 = dec_to_zero;
    let arrow = Lift::new(dec_to_zero);
    for (max_steps, expected) in [
        (0, (5, false)),
        (4, (1, false)),
        (5, (0, false)),
        (6, (0, true)),
        (7, (0, true)),
    ] {
        assert_eq!(FnMorphism::iterate_to_fixpoint(&f, 5, max_steps), expected);
        assert_eq!(arrow.iterate_to_fixpoint(5, max_steps), expected);
    }
}

#[test]
fn test_iterate_until_step_bound_is_exact_on_both_layers() {
    let f: fn(i32) -> i32 = inc;
    let arrow = Lift::new(inc);
    for (start, max_steps, expected) in [
        (0, 9, (9, false)),
        (0, 10, (10, true)),
        (0, 11, (10, true)),
        (10, 0, (10, true)),
        (9, 0, (9, false)),
    ] {
        assert_eq!(
            FnMorphism::iterate_until(&f, start, |x| *x >= 10, max_steps),
            expected
        );
        assert_eq!(
            arrow.iterate_until(start, |x| *x >= 10, max_steps),
            expected
        );
    }
}
