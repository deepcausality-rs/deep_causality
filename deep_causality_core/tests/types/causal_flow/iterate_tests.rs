/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{
    CausalEffect, CausalEffectPropagationProcess, CausalFlow, CausalityError, CausalityErrorEnum,
    EffectLog,
};
use std::cell::Cell;

fn err(msg: &str) -> CausalityError {
    CausalityError::new(CausalityErrorEnum::Custom(msg.into()))
}

fn errored() -> CausalFlow<i64> {
    CausalFlow::fail(err("boom"))
}

/// A stateful flow whose state counts the steps run, with a context and a one-entry log.
fn counted(value: i64) -> CausalFlow<i64, u32, &'static str> {
    CausalFlow::from_parts(
        Ok(CausalEffect::value(value)),
        0,
        Some("ctx"),
        EffectLog::from("upstream"),
    )
}

/// Increments the value and the step count; fails when the value is `limit`.
fn count_to(
    limit: i64,
) -> impl Fn(CausalFlow<i64, u32, &'static str>) -> CausalFlow<i64, u32, &'static str> {
    move |f| {
        f.step_mut(|v, steps, _| {
            *steps += 1;
            if v == limit {
                Err(err("stop"))
            } else {
                Ok(v + 1)
            }
        })
    }
}

/// Asserts the outcome, the number of steps run, and that context and log survived.
fn assert_ran(
    flow: CausalFlow<i64, u32, &'static str>,
    outcome: Result<i64, CausalityError>,
    steps: u32,
) {
    let process = flow.into_process();
    assert_eq!(process.outcome(), &outcome.map(CausalEffect::value));
    assert_eq!(*process.state(), steps);
    assert_eq!(*process.context(), Some("ctx"));
    assert_eq!(process.logs().messages().collect::<Vec<_>>(), ["upstream"]);
}

fn none_valued() -> CausalFlow<i64> {
    CausalFlow::from(CausalEffectPropagationProcess::new(
        Ok(CausalEffect::none()),
        (),
        None,
        EffectLog::new(),
    ))
}

// ---- iterate_n -------------------------------------------------------------

#[test]
fn iterate_n_applies_exactly_n_times() {
    let out = CausalFlow::value(0_i64)
        .iterate_n(5, |f| f.map(|x| x + 1))
        .finish();
    assert_eq!(out, Ok(5));
}

#[test]
fn iterate_n_zero_is_identity() {
    let out = CausalFlow::value(7_i64)
        .iterate_n(0, |f| f.map(|x| x + 1))
        .finish();
    assert_eq!(out, Ok(7));
}

#[test]
fn iterate_n_short_circuits_on_error_midway() {
    // Values 0 and 1 pass, value 2 fails: three steps run, seven are skipped.
    assert_ran(counted(0).iterate_n(10, count_to(2)), Err(err("stop")), 3);
}

#[test]
fn iterate_n_on_errored_flow_is_noop() {
    let out = errored().iterate_n(3, |_| panic!("step ran on an errored flow"));
    assert_eq!(out.finish(), Err(err("boom")));
}

// ---- iterate_until ---------------------------------------------------------

#[test]
fn iterate_until_stops_on_predicate() {
    let out = CausalFlow::value(0_i64)
        .iterate_until(|x| *x >= 3, 100, |f| f.map(|x| x + 1))
        .finish();
    assert_eq!(out, Ok(3));
}

#[test]
fn iterate_until_predicate_true_initially_runs_no_step() {
    let out = CausalFlow::value(5_i64)
        .iterate_until(|x| *x >= 3, 100, |_| panic!("step ran"))
        .finish();
    assert_eq!(out, Ok(5));
}

#[test]
fn iterate_until_fails_at_bound_with_max_steps_exceeded() {
    assert_ran(
        counted(0).iterate_until(|x| *x >= 100, 3, count_to(100)),
        Err(CausalityError::MaxStepsExceeded()),
        3,
    );
}

#[test]
fn iterate_until_on_errored_flow_is_noop() {
    let out = errored().iterate_until(|_| panic!("predicate ran"), 5, |_| panic!("step ran"));
    assert_eq!(out.finish(), Err(err("boom")));
}

#[test]
fn iterate_until_step_error_short_circuits() {
    assert_ran(
        counted(0).iterate_until(|x| *x >= 100, 10, count_to(1)),
        Err(err("stop")),
        2,
    );
}

#[test]
fn iterate_until_none_value_never_satisfies_and_fails_at_bound() {
    // A value-less carrier: the predicate never sees a value, so the loop runs to the bound.
    let steps = Cell::new(0);
    let out = none_valued().iterate_until(
        |_| panic!("predicate ran without a value"),
        2,
        |f| {
            steps.set(steps.get() + 1);
            f
        },
    );
    assert_eq!(out.finish(), Err(CausalityError::MaxStepsExceeded()));
    assert_eq!(steps.get(), 2);
}

/// The bound is inclusive: a predicate first met after exactly `max_steps` steps succeeds.
#[test]
fn iterate_until_accepts_the_last_allowed_step() {
    let until_three = |max_steps| counted(0).iterate_until(|x| *x == 3, max_steps, count_to(100));
    assert_ran(until_three(3), Ok(3), 3);
    assert_ran(until_three(2), Err(CausalityError::MaxStepsExceeded()), 2);
}

// ---- iterate_to_fixpoint ---------------------------------------------------

/// Saturating at 3 needs three steps to arrive and a fourth to see no change.
#[test]
fn iterate_to_fixpoint_needs_one_step_to_confirm() {
    let saturate = |f: CausalFlow<i64, u32, &'static str>| {
        f.step_mut(|v, steps, _| {
            *steps += 1;
            Ok((v + 1).min(3))
        })
    };
    assert_ran(counted(0).iterate_to_fixpoint(4, saturate), Ok(3), 4);
    assert_ran(
        counted(0).iterate_to_fixpoint(3, saturate),
        Err(CausalityError::MaxStepsExceeded()),
        3,
    );
}

/// Absence is not a fixpoint: a value-less flow runs to the bound.
#[test]
fn iterate_to_fixpoint_without_a_value_fails_at_bound() {
    let out = none_valued().iterate_to_fixpoint(2, |f| f);
    assert_eq!(out.finish(), Err(CausalityError::MaxStepsExceeded()));
}

#[test]
fn iterate_to_fixpoint_stops_when_value_stable() {
    // Saturates at 3, then 3 -> 3 is the fixpoint.
    let out = CausalFlow::value(0_i64)
        .iterate_to_fixpoint(100, |f| f.map(|x| (x + 1).min(3)))
        .finish();
    assert_eq!(out, Ok(3));
}

#[test]
fn iterate_to_fixpoint_fails_at_bound() {
    assert_ran(
        counted(0).iterate_to_fixpoint(3, count_to(100)),
        Err(CausalityError::MaxStepsExceeded()),
        3,
    );
}

#[test]
fn iterate_to_fixpoint_on_errored_flow_is_noop() {
    let out = errored().iterate_to_fixpoint(3, |_| panic!("step ran"));
    assert_eq!(out.finish(), Err(err("boom")));
}

#[test]
fn iterate_to_fixpoint_step_error_short_circuits() {
    assert_ran(
        counted(0).iterate_to_fixpoint(10, count_to(1)),
        Err(err("stop")),
        2,
    );
}

// ---- state threading -------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Default)]
struct Counter {
    ticks: u32,
}

#[test]
fn loops_thread_state_through_each_step() {
    let proc = CausalFlow::process(Counter::default())
        .map(|_unit| 0_i64)
        .iterate_n(3, |f| {
            f.step_mut(|v, st, _ctx| {
                st.ticks += 1;
                Ok(v + 1)
            })
        })
        .into_process();
    assert_eq!(proc.state().ticks, 3);
    assert_eq!(proc.value(), Some(&3));
}
