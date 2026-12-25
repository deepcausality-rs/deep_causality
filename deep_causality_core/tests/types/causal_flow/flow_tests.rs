/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{
    Alternatable, CausalEffect, CausalEffectPropagationProcess, CausalFlow, CausalityError,
    CausalityErrorEnum, EffectLog, PropagatingEffect, PropagatingProcess,
};
use deep_causality_haft::{LogAddEntry, io_pure};
use std::cell::Cell;

fn err(msg: &str) -> CausalityError {
    CausalityError::new(CausalityErrorEnum::Custom(msg.into()))
}

type Flow<T> = CausalFlow<T, i64, String>;

/// A flow with a non-default state, a context and a one-entry log. Flows compare on every channel,
/// so it is both the input of a step and the expected result of one that changes only the outcome.
fn flow_with<T>(outcome: Result<CausalEffect<T>, CausalityError>) -> Flow<T> {
    CausalFlow::from_parts(
        outcome,
        3,
        Some("ctx".to_string()),
        EffectLog::from("upstream"),
    )
}

// -----------------------------------------------------------------------------
// 5.1 Constructors
// -----------------------------------------------------------------------------

#[test]
fn effect_seeds_unit_value() {
    let e = CausalFlow::effect().into_effect();
    assert_eq!(e.value(), Some(&()));
    assert!(e.is_ok());
    assert!(e.context().is_none());
}

#[test]
fn value_seeds_value() {
    assert_eq!(CausalFlow::value(7i64).finish(), Ok(7));
}

#[test]
fn fail_seeds_error() {
    let f = CausalFlow::<i64>::fail(err("boom"));
    assert!(f.is_err());
    assert_eq!(f.finish(), Err(err("boom")));
}

#[test]
fn process_context_seeds_state_and_context() {
    let p = CausalFlow::process(5i64).context("cfg").into_process();
    assert_eq!(*p.state(), 5);
    assert_eq!(*p.context(), Some("cfg"));
    assert_eq!(p.value(), Some(&()));
}

// -----------------------------------------------------------------------------
// 5.2 Steps
// -----------------------------------------------------------------------------

#[test]
fn try_step_chains_on_success() {
    let out = CausalFlow::value(2i64)
        .try_step(|x| Ok(x + 3))
        .try_step(|x| Ok(x * 10))
        .finish();
    assert_eq!(out, Ok(50));
}

#[test]
fn try_step_err_short_circuits() {
    let out: Result<i64, _> = CausalFlow::value(2i64)
        .try_step(|_| Err(err("nope")))
        .finish();
    assert_eq!(out, Err(err("nope")));
}

#[test]
fn next_chains_flows() {
    let out = CausalFlow::value(2i64)
        .next(|x| CausalFlow::value(x * 5))
        .finish();
    assert_eq!(out, Ok(10));
}

#[test]
fn map_transforms_and_short_circuits() {
    assert_eq!(CausalFlow::value(4i64).map(|x| x + 1).finish(), Ok(5));
    assert_eq!(
        CausalFlow::<i64>::fail(err("x")).map(|x| x + 1).finish(),
        Err(err("x"))
    );
}

#[test]
fn guard_validates() {
    let ok = CausalFlow::value(5i64)
        .guard(|v| if *v > 0 { Ok(()) } else { Err(err("neg")) })
        .finish();
    assert_eq!(ok, Ok(5));
    let bad = CausalFlow::value(-1i64)
        .guard(|v| if *v > 0 { Ok(()) } else { Err(err("neg")) })
        .finish();
    assert_eq!(bad, Err(err("neg")));
}

#[test]
fn recover_clears_error_and_is_noop_on_success() {
    assert_eq!(
        CausalFlow::<i64>::fail(err("x")).recover(|_| 7).finish(),
        Ok(7)
    );
    assert_eq!(CausalFlow::value(5i64).recover(|_| 7).finish(), Ok(5));
}

#[test]
fn try_step_with_reads_state_and_context() {
    let out = CausalFlow::process(3i64)
        .context(4i64)
        .try_step_with(|_v: (), st: &i64, ctx: Option<&i64>| Ok(*st + *ctx.unwrap()))
        .finish();
    assert_eq!(out, Ok(7));
}

#[test]
fn step_mut_mutates_state_while_transforming_value() {
    let p = CausalFlow::process(0i64)
        .step_mut(|_v: (), st: &mut i64, _ctx| {
            *st += 10;
            Ok("done")
        })
        .into_process();
    assert_eq!(*p.state(), 10);
    assert_eq!(p.value(), Some(&"done"));
}

#[test]
fn update_value_updates_value_in_place() {
    let p = CausalFlow::value(5i64)
        .update_value(|v| v * 2)
        .into_effect();
    assert_eq!(p.value(), Some(&10));
}

#[test]
fn update_state_evolves_state() {
    let p = CausalFlow::process(1i64)
        .update_state(|s, _v| s + 100)
        .into_process();
    assert_eq!(*p.state(), 101);
}

#[test]
fn update_context_evolves_context_from_value() {
    let p = CausalFlow::process(0i64) // state = 0
        .context(10i64) // context = 10
        .map(|_unit| 5i64) // value = 5
        .update_context(|c, v| Some(c.unwrap_or(0) + v))
        .into_process();
    assert_eq!(*p.context(), Some(15)); // 10 + 5
    assert_eq!(p.value(), Some(&5)); // unchanged
    assert_eq!(*p.state(), 0); // unchanged
}

#[test]
fn update_value_state_context_rewrites_all_three() {
    let p = CausalFlow::process(1i64) // state = 1
        .context(2i64) // context = 2
        .map(|_unit| 3i64) // value = 3
        .update_value_state_context(|v, s, c| {
            let ctx = c.unwrap_or(0);
            (v + 10, s + ctx, Some(ctx + 100))
        })
        .into_process();
    assert_eq!(p.value(), Some(&13)); // 3 + 10
    assert_eq!(*p.state(), 3); // 1 + 2
    assert_eq!(*p.context(), Some(102)); // 2 + 100
}

#[test]
fn alternate_value_substitutes_value_and_logs_override() {
    let p = CausalFlow::value(1i64).alternate_value(99).into_effect();
    assert_eq!(p.value(), Some(&99));
    assert!(format!("{:?}", p.logs()).contains("ValueAlternation"));
}

#[test]
fn alternate_context_substitutes_context_and_logs_alternation() {
    let p = CausalFlow::value(1i64)
        .context(10i64)
        .alternate_context(20)
        .into_process();
    assert_eq!(*p.context(), Some(20));
    assert_eq!(p.value(), Some(&1), "the value passes through");
    let log = format!("{:?}", p.logs());
    assert!(log.contains("!!ContextAlternation!!"), "{log}");
}

#[test]
fn alternate_context_reruns_the_same_law_against_another_world() {
    // One law, two worlds: the step reads the context, and the alternation swaps the world it reads.
    let scale = |v: i64, _: &(), c: Option<&i64>| -> Result<i64, CausalityError> {
        c.map(|c| v * c).ok_or_else(|| err("no context"))
    };
    let factual = CausalFlow::value(2i64)
        .context(10i64)
        .try_step_with(scale)
        .finish();
    let counterfactual = CausalFlow::value(2i64)
        .context(10i64)
        .alternate_context(100)
        .try_step_with(scale)
        .finish();
    assert_eq!(factual, Ok(20));
    assert_eq!(counterfactual, Ok(200));
}

#[test]
fn alternate_state_substitutes_state_and_logs_alternation() {
    let p = CausalFlow::process(5i64)
        .context(10i64)
        .alternate_state(7)
        .into_process();
    assert_eq!(*p.state(), 7);
    assert_eq!(*p.context(), Some(10), "the context passes through");
    assert_eq!(p.value(), Some(&()), "the value passes through");
    let log = format!("{:?}", p.logs());
    assert!(log.contains("!!StateAlternation!!"), "{log}");
}

#[test]
fn alternate_state_reruns_the_same_law_from_another_history() {
    // One law, two histories: the step reads the state, and the alternation swaps the state it reads.
    let add_state = |v: i64, s: &i64, _: Option<&()>| -> Result<i64, CausalityError> { Ok(v + s) };
    let seed = || CausalFlow::process(3i64).try_step_with(|_, _, _| Ok(2i64));
    let factual = seed().try_step_with(add_state).finish();
    let counterfactual = seed().alternate_state(30).try_step_with(add_state).finish();
    assert_eq!(factual, Ok(5));
    assert_eq!(counterfactual, Ok(32));
}

#[test]
fn alternate_state_skips_errored_flow() {
    let p = CausalFlow::<i64, i64>::from_parts(Err(err("boom")), 5, None, EffectLog::new())
        .alternate_state(7)
        .into_process();
    assert!(p.is_err());
    assert_eq!(*p.state(), 5, "an errored flow keeps its state");
    assert!(!format!("{:?}", p.logs()).contains("StateAlternation"));
}

#[test]
fn flow_alternates_all_three_channels_through_the_alternatable_bound() {
    // Generic code bound on `Alternatable` reaches every channel of a flow; each substitution
    // leaves the other two channels as it found them and appends its own marker.
    fn alternate_all<T: Alternatable<i64, i64, i64>>(carrier: T) -> T {
        carrier
            .alternate_value(1)
            .alternate_context(2)
            .alternate_state(3)
    }
    let p = alternate_all(CausalFlow::from_parts(
        Ok(CausalEffect::value(10i64)),
        20i64,
        Some(30i64),
        EffectLog::new(),
    ))
    .into_process();
    assert_eq!(p.value(), Some(&1));
    assert_eq!(*p.context(), Some(2));
    assert_eq!(*p.state(), 3);
    let log = format!("{:?}", p.logs());
    let value_at = log.find("!!ValueAlternation!!");
    let context_at = log.find("!!ContextAlternation!!");
    let state_at = log.find("!!StateAlternation!!");
    assert!(
        value_at.is_some() && context_at.is_some() && state_at.is_some(),
        "{log}"
    );
    assert!(
        value_at < context_at && context_at < state_at,
        "markers in call order: {log}"
    );
}

#[test]
fn alternate_context_skips_errored_flow() {
    let p = CausalFlow::<i64>::fail(err("boom"))
        .context(10i64)
        .alternate_context(20)
        .into_process();
    assert!(p.is_err());
    assert_eq!(*p.context(), Some(10), "an errored flow keeps its context");
    assert!(!format!("{:?}", p.logs()).contains("ContextAlternation"));
}

#[test]
fn alternate_value_if_fires_only_on_condition() {
    let fired = CausalFlow::value(10i64)
        .alternate_value_if(|v| *v > 5, |_| 0)
        .finish();
    assert_eq!(fired, Ok(0));
    let passthrough = CausalFlow::value(3i64)
        .alternate_value_if(|v| *v > 5, |_| 0)
        .finish();
    assert_eq!(passthrough, Ok(3));
}

#[test]
fn alternate_value_if_skips_errored_flow() {
    // An errored carrier: the error takes precedence so neither closure runs (they panic if
    // invoked). Value AND error is unrepresentable now; the lawful errored carrier holds only
    // the error in the single outcome channel.
    let errored: PropagatingEffect<i64> =
        CausalEffectPropagationProcess::new(Err(err("boom")), (), None, EffectLog::new());
    let out = CausalFlow::from(errored)
        .alternate_value_if(
            |_| panic!("cond ran on an errored flow"),
            |_| panic!("f ran on an errored flow"),
        )
        .finish();
    assert_eq!(out, Err(err("boom")));
}

#[test]
fn map_keeps_a_command_and_finish_reports_no_value() {
    // `map` maps the leaf under the command and keeps the target. The command holds no value, so
    // `finish` reports `ValueNotAvailable`.
    let dispatch: PropagatingEffect<i64> = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::relay_to(3, CausalEffect::value(42))),
        (),
        None,
        EffectLog::new(),
    );
    let mapped = CausalFlow::from(dispatch).map(|x: i64| x + 1);
    assert_eq!(
        mapped.clone().into_effect().effect(),
        Some(&CausalEffect::relay_to(3, CausalEffect::value(43)))
    );
    assert_eq!(mapped.finish(), Err(CausalityError::ValueNotAvailable()));
}

#[test]
fn bind_or_error_passthrough_runs_existing_stage() {
    fn stage(x: i64, s: (), c: Option<()>) -> PropagatingProcess<i64, (), ()> {
        CausalEffectPropagationProcess::new(Ok(CausalEffect::value(x * 2)), s, c, EffectLog::new())
    }
    let out = CausalFlow::value(21i64)
        .bind_or_error(stage, "fail")
        .finish();
    assert_eq!(out, Ok(42));
}

#[test]
fn bind_passthrough_runs_existing_stage() {
    let out = CausalFlow::value(5i64)
        .bind(|ev, s, c| {
            let v = ev.into_value().unwrap_or_default();
            CausalEffectPropagationProcess::new(
                Ok(CausalEffect::value(v + 1)),
                s,
                c,
                EffectLog::new(),
            )
        })
        .finish();
    assert_eq!(out, Ok(6));
}

// -----------------------------------------------------------------------------
// 5.3 Terminals + interop
// -----------------------------------------------------------------------------

#[test]
fn run_dispatches_to_handler_by_outcome() {
    let ok_seen = Cell::new(0i64);
    CausalFlow::value(9i64).run(|v| ok_seen.set(v), |_| ok_seen.set(-1));
    assert_eq!(ok_seen.get(), 9);

    let err_seen = Cell::new(None);
    CausalFlow::<i64>::fail(err("x")).run(
        |_| panic!("on_ok ran on a failed flow"),
        |e| err_seen.set(Some(e)),
    );
    assert_eq!(err_seen.take(), Some(err("x")));
}

#[test]
fn from_and_into_round_trip_losslessly() {
    let eff = PropagatingEffect::from_value_with_log(42i64, EffectLog::from("history"));
    let flow: CausalFlow<i64> = CausalFlow::from(eff.clone());
    assert_eq!(flow.into_effect(), eff);
}

#[test]
fn finish_on_absent_value_without_error_is_value_not_available() {
    // A flow carrying neither a value nor an error short-circuits `finish` to ValueNotAvailable.
    let flow: CausalFlow<i64> = CausalFlow::from(PropagatingEffect::none());
    assert_eq!(flow.finish(), Err(CausalityError::ValueNotAvailable()));
}

// -----------------------------------------------------------------------------
// 5.4 Behavior-preserving parity with the raw monad
// -----------------------------------------------------------------------------

#[test]
fn flow_chain_matches_raw_bind_chain() {
    let via_flow: PropagatingEffect<i64> = CausalFlow::value(2i64)
        .try_step(|x| Ok(x + 3))
        .into_effect();
    let via_raw: PropagatingEffect<i64> = PropagatingEffect::from_value(2i64).bind_or_error(
        |x, s, c| {
            CausalEffectPropagationProcess::new(
                Ok(CausalEffect::value(x + 3)),
                s,
                c,
                EffectLog::new(),
            )
        },
        "msg",
    );
    assert_eq!(via_flow, via_raw);
    assert_eq!(via_flow.value(), Some(&5));
}

// -----------------------------------------------------------------------------
// 5.5 Error-path coverage
// -----------------------------------------------------------------------------

#[test]
fn step_does_not_invoke_closure_on_a_failed_flow() {
    let called = Cell::new(false);
    let out = CausalFlow::<i64>::fail(err("x"))
        .try_step(|v| {
            called.set(true);
            Ok(v + 1)
        })
        .finish();
    assert_eq!(out, Err(err("x")));
    assert!(!called.get(), "closure must not run on a failed flow");
}

/// Applies every fluent step to `flow` and hands each result to `check`, together with
/// the message the step raises when there is no value.
fn for_every_step<C>(flow: Flow<i64>, check: C)
where
    C: Fn(Flow<i64>, &str),
{
    let raw = |v: i64, s: i64, c: Option<String>| {
        PropagatingProcess::new(Ok(CausalEffect::value(v)), s, c, EffectLog::new())
    };
    let f = || flow.clone();
    check(f().try_step(Ok), "try_step received no value");
    check(f().guard(|_| Ok(())), "guard received no value");
    check(
        f().try_step_with(|v, _, _| Ok(v)),
        "try_step_with received no value",
    );
    check(f().step_mut(|v, _, _| Ok(v)), "step_mut received no value");
    check(f().update_value(|v| v), "update_value received no value");
    check(f().update_state(|s, _| s), "update_state received no value");
    check(
        f().update_context(|c, _| c),
        "update_context received no value",
    );
    check(
        f().update_value_state_context(|v, s, c| (v, s, c)),
        "update_value_state_context received no value",
    );
    check(f().bind_or_error(raw, "no value"), "no value");
    check(
        f().commit(|_| io_pure::<(), CausalityError>(())),
        "commit received no value",
    );
}

#[test]
fn every_step_returns_an_errored_flow_verbatim() {
    for_every_step(flow_with(Err(err("boom"))), |out, _| {
        assert_eq!(out, flow_with(Err(err("boom"))));
    });
}

#[test]
fn every_step_names_itself_when_there_is_no_value() {
    for effect in [
        CausalEffect::none(),
        CausalEffect::relay_to(1, CausalEffect::value(7)),
    ] {
        for_every_step(flow_with(Ok(effect)), |out, message| {
            assert_eq!(out, flow_with(Err(err(message))));
        });
    }
}

#[test]
fn a_failing_step_keeps_state_context_and_log() {
    let seed = || flow_with(Ok(CausalEffect::value(7)));
    let expected = flow_with::<i64>(Err(err("bad")));

    let fail = |_: i64| Err::<i64, _>(err("bad"));
    assert_eq!(seed().try_step(fail), expected);
    assert_eq!(seed().guard(|_| Err(err("bad"))), expected);
    assert_eq!(seed().try_step_with(|v, _, _| fail(v)), expected);

    // `step_mut` keeps the state its closure left behind.
    let out = seed().step_mut(|v, s, _| {
        *s += 10;
        fail(v)
    });
    assert_eq!(
        out,
        CausalFlow::from_parts(
            Err(err("bad")),
            13,
            Some("ctx".to_string()),
            EffectLog::from("upstream")
        )
    );
}

#[test]
fn stateful_steps_receive_value_state_and_context() {
    let seed = || flow_with(Ok(CausalEffect::value(7)));
    let expected = flow_with(Ok(CausalEffect::value("7/3/ctx".to_string())));
    let render = |v: i64, s: i64, c: Option<&String>| {
        Ok::<_, CausalityError>(format!("{v}/{s}/{}", c.expect("a context")))
    };

    assert_eq!(seed().try_step_with(|v, s, c| render(v, *s, c)), expected);
    assert_eq!(seed().step_mut(|v, s, c| render(v, *s, c)), expected);
    assert_eq!(
        seed().and_then(|v, s, c| CausalFlow::from_parts(
            render(v, s, c.as_ref()).map(CausalEffect::value),
            s,
            c,
            EffectLog::new()
        )),
        expected
    );
}

#[test]
fn map_and_recover_keep_state_context_and_log() {
    assert_eq!(
        flow_with(Ok(CausalEffect::value(7))).map(|v| v + 1),
        flow_with(Ok(CausalEffect::value(8)))
    );
    assert_eq!(
        flow_with(Err(err("boom"))).recover(|e| {
            assert_eq!(e, err("boom"));
            42
        }),
        flow_with(Ok(CausalEffect::value(42)))
    );
    for effect in [
        CausalEffect::value(7),
        CausalEffect::none(),
        CausalEffect::relay_to(1, CausalEffect::value(7)),
    ] {
        assert_eq!(
            flow_with(Ok(effect.clone())).recover(|_| panic!("ran without an error")),
            flow_with(Ok(effect))
        );
    }
}

#[test]
fn and_then_threads_the_returned_channels_forward() {
    let mut logs = EffectLog::from("upstream");
    logs.add_entry("stage");
    let out = flow_with(Ok(CausalEffect::value(7))).and_then(|v, s, c| {
        CausalFlow::from_parts(
            Ok(CausalEffect::value(v * 2)),
            s + 1,
            c.map(|c| c + "!"),
            EffectLog::from("stage"),
        )
    });
    assert_eq!(
        out,
        CausalFlow::from_parts(
            Ok(CausalEffect::value(14)),
            4,
            Some("ctx!".to_string()),
            logs
        )
    );
}

#[test]
fn and_then_without_a_value_does_not_run_the_stage() {
    let run = |outcome| flow_with(outcome).and_then(|_, _, _| -> Flow<i64> { panic!("stage ran") });
    assert_eq!(
        run(Ok(CausalEffect::none())),
        flow_with(Ok(CausalEffect::none()))
    );
    assert_eq!(
        run(Ok(CausalEffect::relay_to(1, CausalEffect::value(7)))),
        flow_with(Err(CausalityError::ValueNotAvailable()))
    );
    assert_eq!(run(Err(err("boom"))), flow_with(Err(err("boom"))));
}

#[test]
fn context_attaches_to_every_outcome_and_keeps_the_log() {
    for outcome in [
        Ok(CausalEffect::value(7i64)),
        Ok(CausalEffect::none()),
        Err(err("boom")),
    ] {
        let flow: CausalFlow<i64, i64> =
            CausalFlow::from_parts(outcome.clone(), 3, None, EffectLog::from("upstream"));
        assert_eq!(flow.context("ctx".to_string()), flow_with(outcome));
    }
}

#[test]
fn alternate_value_if_passes_a_value_less_flow_through() {
    for effect in [
        CausalEffect::none(),
        CausalEffect::relay_to(1, CausalEffect::value(7)),
    ] {
        let out = flow_with(Ok(effect.clone())).alternate_value_if(
            |_| panic!("cond ran without a value"),
            |_| panic!("f ran without a value"),
        );
        assert_eq!(out, flow_with(Ok(effect)));
    }
}

#[test]
fn alternate_value_if_logs_only_when_it_fires() {
    let seed = || flow_with(Ok(CausalEffect::value(7)));
    assert_eq!(
        seed().alternate_value_if(|v| *v > 7, |v| v * 2),
        flow_with(Ok(CausalEffect::value(7)))
    );
    let mut logs = EffectLog::from("upstream");
    logs.add_entry("!!ValueAlternation!!: Value(7) replaced with Value(14)");
    assert_eq!(
        seed().alternate_value_if(|v| *v == 7, |v| v * 2),
        CausalFlow::from_parts(
            Ok(CausalEffect::value(14)),
            3,
            Some("ctx".to_string()),
            logs
        )
    );
}

#[test]
fn next_composes_whole_pipelines() {
    // Each pipeline is a `Value -> CausalFlow` function; `next` wires them like stages.
    fn add_one(x: i64) -> CausalFlow<i64> {
        CausalFlow::value(x).map(|v| v + 1)
    }
    fn double(x: i64) -> CausalFlow<i64> {
        CausalFlow::value(x).map(|v| v * 2)
    }
    fn minus_three(x: i64) -> CausalFlow<i64> {
        CausalFlow::value(x).map(|v| v - 3)
    }
    let out = CausalFlow::value(3_i64)
        .next(add_one)
        .next(double)
        .next(minus_three)
        .finish();
    // ((3 + 1) * 2) - 3
    assert_eq!(out, Ok(5));
}

#[test]
fn next_short_circuits_on_errored_flow() {
    let out = CausalFlow::<i64>::fail(err("boom"))
        .next(|_v: i64| -> CausalFlow<i64> { panic!("pipeline ran on an errored flow") })
        .finish();
    assert_eq!(out, Err(err("boom")));
}
