/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{
    CausalEffect, CausalEffectPropagationProcess, CausalFlow, CausalityError, CausalityErrorEnum,
    EffectLog, Either,
};

fn err(msg: &str) -> CausalityError {
    CausalityError::new(CausalityErrorEnum::Custom(msg.into()))
}

// ---- branch ----------------------------------------------------------------

#[test]
fn branch_takes_true_arm() {
    let out = CausalFlow::value(10_i64)
        .branch(|v| *v > 5, |f| f.map(|x| x * 2), |f| f)
        .finish();
    assert_eq!(out, Ok(20));
}

#[test]
fn branch_takes_false_arm() {
    let out = CausalFlow::value(3_i64)
        .branch(|v| *v > 5, |f| f.map(|x| x * 2), |f| f.map(|x| x + 100))
        .finish();
    assert_eq!(out, Ok(103));
}

#[test]
fn branch_is_noop_on_errored_flow() {
    let out = CausalFlow::<i64>::fail(err("boom"))
        .branch(
            |_| panic!("predicate ran on errored flow"),
            |_| panic!("on_true ran on errored flow"),
            |_| panic!("on_false ran on errored flow"),
        )
        .finish();
    assert_eq!(out, Err(err("boom")));
}

#[test]
fn branch_passes_through_value_less_flow() {
    let none: CausalFlow<i64> = CausalFlow::from(CausalEffectPropagationProcess::new(
        Ok(CausalEffect::none()),
        (),
        None,
        EffectLog::new(),
    ));
    let out = none.branch(
        |_| panic!("predicate ran on a value-less flow"),
        |_| panic!("on_true ran"),
        |_| panic!("on_false ran"),
    );
    assert_eq!(out.into_effect().effect(), Some(&CausalEffect::none()));
}

// ---- branch_with -----------------------------------------------------------

#[test]
fn branch_with_reads_context_in_predicate() {
    let out = CausalFlow::process(())
        .context(5_i64)
        .map(|_| 10_i64)
        .branch_with(
            |v, _st, ctx| *v > *ctx.expect("threshold present"),
            |hot| hot.map(|v| v * 2),
            |cold| cold,
        )
        .finish();
    assert_eq!(out, Ok(20));
}

#[derive(Clone, Debug, PartialEq, Default)]
struct St {
    corrections: u32,
}

#[test]
fn branch_with_threads_state_through_the_arm() {
    let proc = CausalFlow::process(St::default())
        .map(|_| 10_i64)
        .branch_with(
            |v, _st, _ctx| *v > 5,
            |hot| {
                hot.step_mut(|v, st, _| {
                    st.corrections += 1;
                    Ok(v)
                })
            },
            |cold| cold,
        )
        .into_process();
    assert_eq!(proc.state().corrections, 1);
    assert_eq!(proc.value(), Some(&10));
}

#[test]
fn branch_with_is_noop_on_errored_flow() {
    let out = CausalFlow::<i64>::fail(err("boom")).branch_with(
        |_, _, _| panic!("predicate ran on errored flow"),
        |_| panic!("on_true ran"),
        |_| panic!("on_false ran"),
    );
    assert_eq!(out.finish(), Err(err("boom")));
}

#[test]
fn branch_with_passes_through_value_less_flow() {
    let none: CausalFlow<i64> = CausalFlow::from(CausalEffectPropagationProcess::new(
        Ok(CausalEffect::none()),
        (),
        None,
        EffectLog::new(),
    ));
    let out = none.branch_with(
        |_, _, _| panic!("predicate ran"),
        |_| panic!("on_true ran"),
        |_| panic!("on_false ran"),
    );
    assert_eq!(out.into_effect().effect(), Some(&CausalEffect::none()));
}

// ---- either ----------------------------------------------------------------

#[test]
fn either_routes_left() {
    let flow: CausalFlow<Either<i64, String>> = CausalFlow::value(Either::Left(5));
    let out = flow
        .either(|l| l.map(|x| x * 2), |r| r.map(|_s| -1_i64))
        .finish();
    assert_eq!(out, Ok(10));
}

#[test]
fn either_routes_right() {
    let flow: CausalFlow<Either<i64, String>> = CausalFlow::value(Either::Right("hi".to_string()));
    let out = flow
        .either(|l| l.map(|x| x * 2), |r| r.map(|s| s.len() as i64))
        .finish();
    assert_eq!(out, Ok(2));
}

#[test]
fn either_is_noop_on_errored_flow() {
    let flow: CausalFlow<Either<i64, String>> = CausalFlow::fail(err("boom"));
    let out: CausalFlow<i64> = flow.either(
        |_l| panic!("left arm ran on errored flow"),
        |_r| panic!("right arm ran on errored flow"),
    );
    assert_eq!(out.finish(), Err(err("boom")));
}

#[test]
fn either_passes_through_value_less_flow() {
    let none: CausalFlow<Either<i64, String>> = CausalFlow::from(
        CausalEffectPropagationProcess::new(Ok(CausalEffect::none()), (), None, EffectLog::new()),
    );
    let out: CausalFlow<i64> = none.either(
        |_l| panic!("left arm ran on a value-less flow"),
        |_r| panic!("right arm ran on a value-less flow"),
    );
    assert_eq!(out.into_effect().effect(), Some(&CausalEffect::none()));
}

#[test]
fn either_errors_on_dispatch_carrier() {
    // A command carrier that a value-level `either` cannot retype to `U`; `either` surfaces a
    // `ValueNotAvailable` error instead of dropping it to `None`.
    let relay: CausalFlow<Either<i64, String>> =
        CausalFlow::from(CausalEffectPropagationProcess::new(
            Ok(CausalEffect::relay_to(0, CausalEffect::none())),
            (),
            None,
            EffectLog::new(),
        ));
    let out: CausalFlow<i64> = relay.either(
        |_l| panic!("left arm ran on a dispatch carrier"),
        |_r| panic!("right arm ran on a dispatch carrier"),
    );
    // Read the error channel itself: `finish` reports the same error for a flow without a value.
    assert_eq!(
        out.into_effect().error(),
        Some(&CausalityError::ValueNotAvailable())
    );
}

// ---- state, context and log through every route ----------------------------

/// `flow` keeps state 3, context "ctx" and the log entry "upstream".
fn assert_channels_kept<T>(flow: CausalFlow<T, i64, &'static str>) {
    let process = flow.into_process();
    assert_eq!(*process.state(), 3);
    assert_eq!(*process.context(), Some("ctx"));
    assert_eq!(process.logs().messages().collect::<Vec<_>>(), ["upstream"]);
}

fn flow_with<T>(
    outcome: Result<CausalEffect<T>, CausalityError>,
) -> CausalFlow<T, i64, &'static str> {
    CausalFlow::from_parts(outcome, 3, Some("ctx"), EffectLog::from("upstream"))
}

#[test]
fn either_keeps_state_context_and_log_on_every_route() {
    let outcomes: [Result<CausalEffect<Either<i64, String>>, CausalityError>; 5] = [
        Ok(CausalEffect::value(Either::Left(5))),
        Ok(CausalEffect::value(Either::Right("hi".to_string()))),
        Ok(CausalEffect::none()),
        Ok(CausalEffect::relay_to(0, CausalEffect::none())),
        Err(err("boom")),
    ];
    for outcome in outcomes {
        let out: CausalFlow<i64, i64, &'static str> =
            flow_with(outcome).either(|l| l, |r| r.map(|s| s.len() as i64));
        assert_channels_kept(out);
    }
}

#[test]
fn branches_hand_the_arm_the_whole_flow() {
    for value in [1_i64, 10] {
        let seed = || flow_with(Ok(CausalEffect::value(value)));
        assert_channels_kept(seed().branch(|v| *v > 5, |f| f, |f| f));
        assert_channels_kept(seed().branch_with(|v, _, _| *v > 5, |f| f, |f| f));
    }
}

#[test]
fn branch_with_selects_the_arm_from_value_state_and_context() {
    // state = 3, context length = 3: the predicate holds only for the value 6.
    let route = |value: i64| {
        flow_with(Ok(CausalEffect::value(value)))
            .branch_with(
                |v, s, c| *v == *s + c.map_or(0, |c| c.len() as i64),
                |f| f.map(|_| 1),
                |f| f.map(|_| 0),
            )
            .finish()
    };
    assert_eq!(route(6), Ok(1));
    assert_eq!(route(3), Ok(0));
}

// A State that is not `Clone`. This test compiles only if `iterate_n` and `branch` carry no
// `State: Clone` bound.
struct NoCloneState(i64);

#[test]
fn iterate_and_branch_accept_non_clone_state() {
    let flow: CausalFlow<i64, NoCloneState, ()> =
        CausalFlow::from(CausalEffectPropagationProcess::new(
            Ok(CausalEffect::value(0_i64)),
            NoCloneState(7),
            None,
            EffectLog::new(),
        ));
    let out = flow.iterate_n(3, |tick| tick.branch(|v| *v >= 0, |hot| hot, |cold| cold));
    let proc = out.into_process();
    assert_eq!(proc.value(), Some(&0));
    assert_eq!(proc.state().0, 7); // state threaded through untouched, never cloned
}
