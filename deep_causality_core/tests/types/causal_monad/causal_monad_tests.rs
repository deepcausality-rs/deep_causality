/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::{
    AlternatableValue, CausalEffect, CausalEffectPropagationProcess, CausalMonad, CausalityError,
    EffectLog, PropagatingProcess,
};
use deep_causality_haft::{LogAddEntry, LogSize};

/// Stateful carrier used across these tests: `i32` value, `i32` Markovian state,
/// `String` context. `PropagatingProcess<T, S, C>` implements the `CausalMonad`
/// trait; `pure` / `bind` are also available as inherent methods.
type P<T> = PropagatingProcess<T, i32, String>;

#[test]
fn test_pure() {
    let process: P<i32> = PropagatingProcess::pure(42);

    assert!(matches!(process.value(), Some(&42)));
    assert_eq!(*process.state(), 0); // Default for i32
    assert!(process.context().is_none());
    assert!(process.error().is_none());
    assert!(process.logs().is_empty());
}

#[test]
fn test_pure_via_trait() {
    // The trait `pure` and the inherent `pure` produce the same process.
    let via_trait: P<i32> = <P<i32> as CausalMonad>::pure(7);
    let via_inherent: P<i32> = PropagatingProcess::pure(7);
    assert_eq!(via_trait, via_inherent);
}

#[test]
fn test_bind() {
    let initial: P<i32> = PropagatingProcess::pure(10);

    let next = initial.bind(|v, state, ctx| {
        let val = v.into_value().unwrap_or_default();
        let mut logs = EffectLog::new();
        logs.add_entry("step1");
        CausalEffectPropagationProcess::new(Ok(CausalEffect::value(val + 1)), state, ctx, logs)
    });

    assert!(matches!(next.value(), Some(&11)));
    assert_eq!(next.logs().len(), 1);
}

/// A step that increments both the value and the Markovian state.
fn inc_step(v: CausalEffect<i32>, state: i32, ctx: Option<String>) -> P<i32> {
    let val = v.into_value().unwrap_or_default();
    CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(val + 1)),
        state + 10,
        ctx,
        EffectLog::new(),
    )
}

#[test]
fn test_bind_threads_and_updates_state() {
    // The defining property of the corrected monad: `bind` threads the state to
    // the continuation AND carries the continuation's updated state forward.
    // The removed value-only witness binds froze the state at its initial value;
    // this test locks in that the state evolves across the chain.
    let p0: P<i32> = PropagatingProcess::pure(0);
    assert_eq!(*p0.state(), 0);

    let p2 = p0.bind(inc_step).bind(inc_step);

    assert!(matches!(p2.value(), Some(&2)));
    assert_eq!(
        *p2.state(),
        20,
        "state must thread and update across binds, not freeze at the initial value"
    );
}

#[test]
fn test_bind_error() {
    // Value and error are one channel: an errored carrier is constructed as `Err`
    // and cannot also hold a value.
    let initial: P<i32> =
        PropagatingProcess::from_error(CausalityError::InternalLogicError("test invariant"));

    // The continuation must not run when the upstream process already errored.
    let mut called = false;
    let next = initial.bind(|v, state, ctx| {
        called = true;
        let val = v.into_value().unwrap_or_default();
        CausalEffectPropagationProcess::new(
            Ok(CausalEffect::value(val + 1)),
            state,
            ctx,
            EffectLog::new(),
        )
    });

    assert!(!called, "bind must short-circuit on error and not call f");
    assert_eq!(
        next.error(),
        Some(&CausalityError::InternalLogicError("test invariant")),
        "the upstream error is preserved"
    );
    // An errored chain carries NO value: value and error are one channel.
    assert!(
        next.value().is_none(),
        "an errored bind must yield no value"
    );
}

#[test]
fn test_bind_error_preserves_state_context_and_logs() {
    let mut logs = EffectLog::new();
    logs.add_entry("upstream");
    let initial: P<i32> = CausalEffectPropagationProcess::new(
        Err(CausalityError::InternalLogicError("test invariant")),
        7,
        Some("ctx".to_string()),
        logs,
    );

    let next = initial.bind(inc_step);

    assert!(next.is_err());
    assert!(next.value().is_none());
    assert_eq!(
        *next.state(),
        7,
        "state is carried across the error short-circuit"
    );
    assert_eq!(next.context(), &Some("ctx".to_string()));
    assert_eq!(next.logs().len(), 1, "upstream log is preserved on error");
}

#[test]
fn test_alternate_value() {
    let initial: P<i32> = PropagatingProcess::pure(10);

    let alternated = initial.alternate_value(99);

    assert!(matches!(alternated.value(), Some(&99)));
    assert_eq!(alternated.logs().len(), 1); // value alternation occurred
}

#[test]
fn test_fmap_maps_value_and_preserves_state_context_logs() {
    let mut logs = EffectLog::new();
    logs.add_entry("upstream");
    let initial: P<i32> = CausalEffectPropagationProcess::new(
        Ok(CausalEffect::value(10)),
        7,
        Some("ctx".to_string()),
        logs,
    );

    let mapped = initial.fmap(|x| x * 2);

    assert!(matches!(mapped.value(), Some(&20)));
    assert_eq!(
        *mapped.state(),
        7,
        "fmap preserves state, it does not thread it"
    );
    assert_eq!(mapped.context(), &Some("ctx".to_string()));
    assert!(mapped.error().is_none());
    assert_eq!(mapped.logs().len(), 1, "fmap preserves the upstream log");
}

#[test]
fn test_fmap_is_type_changing() {
    // fmap may change the value type; state and context types stay fixed.
    let initial: P<i32> = PropagatingProcess::pure(42);

    let mapped: P<String> = initial.fmap(|x| x.to_string());

    assert!(matches!(mapped.value(), Some(s) if s == "42"));
}

#[test]
fn test_fmap_short_circuits_on_error_without_calling_f() {
    let mut logs = EffectLog::new();
    logs.add_entry("upstream");
    let initial: P<i32> = CausalEffectPropagationProcess::new(
        Err(CausalityError::InternalLogicError("test invariant")),
        7,
        None,
        logs,
    );

    let mut called = false;
    let mapped = initial.fmap(|x| {
        called = true;
        x * 2
    });

    assert!(!called, "fmap must short-circuit on error and not call f");
    assert_eq!(
        mapped.error(),
        Some(&CausalityError::InternalLogicError("test invariant")),
        "the upstream error is preserved"
    );
    assert!(mapped.value().is_none(), "an errored fmap yields no value");
    assert_eq!(
        *mapped.state(),
        7,
        "state is carried across the short-circuit"
    );
    assert_eq!(mapped.logs().len(), 1, "upstream log is preserved on error");
}

#[test]
fn test_fmap_passes_none_through() {
    let initial: P<i32> = PropagatingProcess::none();

    let mut called = false;
    let mapped = initial.fmap(|x| {
        called = true;
        x * 2
    });

    assert!(!called, "there is no value to map, so f must not run");
    assert!(mapped.effect().is_some_and(CausalEffect::is_none));
    assert!(mapped.error().is_none(), "a None carrier is not an error");
}

/// A log with one entry per message, in order.
fn log_of(messages: &[&str]) -> EffectLog {
    let mut log = EffectLog::new();
    for message in messages {
        log.add_entry(message);
    }
    log
}

/// Every outcome shape (value, none, command, error) with and without a context, on a non-default
/// state and a non-empty log.
fn carriers() -> Vec<P<i32>> {
    let outcomes = [
        Ok(CausalEffect::value(7)),
        Ok(CausalEffect::none()),
        Ok(CausalEffect::relay_to(4, CausalEffect::value(7))),
        Err(CausalityError::ValueNotAvailable()),
    ];
    let mut all = Vec::new();
    for outcome in outcomes {
        for context in [None, Some("ctx".to_string())] {
            all.push(PropagatingProcess::new(
                outcome.clone(),
                3,
                context,
                log_of(&["first", "second"]),
            ));
        }
    }
    all
}

/// The Kleisli unit of the state-threading monad: re-emits effect, state and context, logs nothing.
fn eta(v: CausalEffect<i32>, s: i32, c: Option<String>) -> P<i32> {
    PropagatingProcess::new(Ok(v), s, c, EffectLog::new())
}

/// Changes every channel: value, state, context and log.
fn step_f(v: CausalEffect<i32>, s: i32, c: Option<String>) -> P<i32> {
    PropagatingProcess::new(
        Ok(v.map(|x| x + 1)),
        s * 2 + 1,
        Some(format!("{}f", c.unwrap_or_default())),
        log_of(&["f"]),
    )
}

/// Changes every channel, and does not commute with [`step_f`].
fn step_g(v: CausalEffect<i32>, s: i32, c: Option<String>) -> P<i32> {
    PropagatingProcess::new(
        Ok(v.map(|x| x * 10)),
        s * 3,
        Some(format!("{}g", c.unwrap_or_default())),
        log_of(&["g1", "g2"]),
    )
}

/// Changes state, context and log, then raises.
fn step_raise(_: CausalEffect<i32>, s: i32, _: Option<String>) -> P<i32> {
    PropagatingProcess::new(
        Err(CausalityError::MaxStepsExceeded()),
        s + 100,
        None,
        log_of(&["raised"]),
    )
}

/// Binds through the `CausalMonad` bound, the way generic code does.
fn bind_via_trait<M, F>(m: M, f: F) -> PropagatingProcess<i32, M::State, M::Context>
where
    M: CausalMonad,
    F: FnOnce(
        CausalEffect<M::Value>,
        M::State,
        Option<M::Context>,
    ) -> PropagatingProcess<i32, M::State, M::Context>,
{
    m.bind(f)
}

/// Left identity `bind(pure(a), f) == f(a, S::default(), None)`, on every channel.
#[test]
fn test_left_identity_on_every_channel() {
    for f in [step_f, step_g, step_raise, eta] {
        let lhs = <P<i32> as CausalMonad>::pure(5).bind(f);
        assert_eq!(lhs, f(CausalEffect::value(5), 0, None));
    }
}

/// Witness for `THEOREM_MAP: core.causal_monad.right_id`.
///
/// Right identity `bind(m, eta) == m` for every carrier, including errored ones, on which `bind`
/// returns the carrier verbatim. Lean proof: `Core/CausalMonad.lean :: bind_right_id`.
#[test]
fn test_right_identity_unconditional() {
    for m in carriers() {
        assert_eq!(m.clone().bind(eta), m, "bind(m, eta) must equal m verbatim");
    }
}

/// Witness for `THEOREM_MAP: core.causal_monad.assoc`.
///
/// Associativity `bind(bind(m, f), g) == bind(m, |x| bind(f(x), g))` for every carrier shape and
/// every pair of continuations, raising ones included.
/// Lean proof: `Core/CausalMonad.lean :: bind_assoc`.
#[test]
fn test_associativity_across_erroring_continuation() {
    for m in carriers() {
        for f in [step_f, step_g, step_raise, eta] {
            for g in [step_f, step_g, step_raise, eta] {
                let lhs = m.clone().bind(f).bind(g);
                let rhs = m.clone().bind(|v, s, c| f(v, s, c).bind(g));
                assert_eq!(lhs, rhs);
            }
        }
    }
}

/// The laws compare two runs of `bind`; this pins the value of each channel after a chain.
#[test]
fn test_bind_chain_threads_every_channel() {
    let m: P<i32> = PropagatingProcess::new(
        Ok(CausalEffect::value(7)),
        3,
        Some("c".to_string()),
        log_of(&["m"]),
    );

    let out = m.bind(step_f).bind(step_g);

    assert_eq!(out.value(), Some(&80)); // (7 + 1) * 10
    assert_eq!(*out.state(), 21); // (3 * 2 + 1) * 3
    assert_eq!(out.context().as_deref(), Some("cfg"));
    assert_eq!(
        out.logs().messages().collect::<Vec<_>>(),
        ["m", "f", "g1", "g2"]
    );
}

/// A raise inside the chain keeps the state, context and log it was raised with, and stops the
/// rest of the chain.
#[test]
fn test_raise_keeps_its_channels_and_stops_the_chain() {
    let m: P<i32> = PropagatingProcess::new(
        Ok(CausalEffect::value(7)),
        3,
        Some("c".to_string()),
        log_of(&["m"]),
    );

    let out = m
        .bind(step_raise)
        .bind(|_, _, _| -> P<i32> { panic!("ran after a raise") });

    assert_eq!(out.error(), Some(&CausalityError::MaxStepsExceeded()));
    assert_eq!(*out.state(), 103);
    assert_eq!(out.context(), &None);
    assert_eq!(out.logs().messages().collect::<Vec<_>>(), ["m", "raised"]);
}

/// The trait operation and the inherent method are one bind.
#[test]
fn test_bind_via_trait_equals_inherent_bind() {
    for m in carriers() {
        for f in [step_f, step_g, step_raise, eta] {
            assert_eq!(bind_via_trait(m.clone(), f), m.clone().bind(f));
        }
    }
}

// --- `bind_or_error` ------------------------------------------------------------------------------

#[test]
fn test_bind_or_error_equals_bind_on_a_value() {
    let m: P<i32> = PropagatingProcess::new(
        Ok(CausalEffect::value(7)),
        3,
        Some("c".to_string()),
        log_of(&["m"]),
    );

    let out = m
        .clone()
        .bind_or_error(|v, s, c| step_g(CausalEffect::value(v), s, c), "unused");

    assert_eq!(out, m.bind(step_g));
    assert_eq!(out.value(), Some(&70));
}

/// Without a value to run on, `bind_or_error` raises `err_msg`; an upstream error keeps its own
/// identity. State, context and log survive in both cases.
#[test]
fn test_bind_or_error_without_a_value() {
    for m in carriers() {
        if m.value().is_some() {
            continue;
        }
        let expected_error = m
            .error()
            .cloned()
            .unwrap_or_else(|| CausalityError::Custom("no value"));

        let out: P<i32> = m
            .clone()
            .bind_or_error(|_, _, _| panic!("ran without a value"), "no value");

        assert_eq!(out.error(), Some(&expected_error));
        assert_eq!(out.state(), m.state());
        assert_eq!(out.context(), m.context());
        assert_eq!(out.logs(), m.logs());
    }
}
