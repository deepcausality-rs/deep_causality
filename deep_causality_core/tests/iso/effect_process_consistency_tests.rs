/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Consistency tests between the three HKT witnesses that project to the
//! same `CausalEffectPropagationProcess<T, (), (), CausalityError, EffectLog>`
//! carrier:
//!
//! - `PropagatingEffectWitness<CausalityError, EffectLog>` (from
//!   `propagating_effect/hkt.rs`)
//! - `PropagatingProcessWitness<(), ()>` (from `propagating_process/hkt.rs`)
//! - `CausalEffectPropagationProcessWitness<(), (), CausalityError, EffectLog>` (from
//!   `causal_effect_propagation_process/hkt.rs`)
//!
//! Each witness ships its own independently-written `Functor`, `Pure` and
//! `Applicative` impls. Since they project to the same
//! concrete type, their methods must produce identical results on the
//! shared carrier. A future refactor of one impl must not silently diverge
//! from the others; these tests pin that consistency.
//!
//! No iso wrapper is used. The carrier is literally the same type
//! (`PropagatingEffect<T>` and `PropagatingProcess<T, (), ()>` are type
//! aliases for the same `CausalEffectPropagationProcess<...>`), so any
//! `NaturalIso` between two of the witnesses would have identity bodies and
//! add no information. The three witnesses are three dispatch paths into the
//! same operations, and these must agree.
//!
//! See `openspec/changes/archive/2026-05-20-implement-isomorphism/design.md` D7 for the
//! rationale.

use deep_causality_core::{
    CausalEffect, CausalEffectPropagationProcessWitness, CausalFlow, CausalityError, EffectLog,
    PropagatingEffect, PropagatingEffectWitness, PropagatingProcess, PropagatingProcessWitness,
};
use deep_causality_haft::{Applicative, Functor, HKT, Monad, Pure};

type EffectW = PropagatingEffectWitness<CausalityError, EffectLog>;
type ProcessW = PropagatingProcessWitness<(), ()>;
type GenericW = CausalEffectPropagationProcessWitness<(), (), CausalityError, EffectLog>;
type IntFn = fn(i32) -> i32;

/// Every outcome shape with and without the unit context, each with a one-entry log. The errored
/// carriers hold `error`.
fn carriers<T: Clone>(value: T, error: CausalityError, message: &str) -> Vec<PropagatingEffect<T>> {
    let outcomes = [
        Ok(CausalEffect::value(value.clone())),
        Ok(CausalEffect::none()),
        Ok(CausalEffect::relay_to(2, CausalEffect::value(value))),
        Err(error),
    ];
    let mut all = Vec::new();
    for outcome in outcomes {
        for context in [None, Some(())] {
            all.push(PropagatingEffect::new(
                outcome.clone(),
                (),
                context,
                EffectLog::from(message),
            ));
        }
    }
    all
}

fn arguments() -> Vec<PropagatingEffect<i32>> {
    carriers(7, CausalityError::ValueNotAvailable(), "argument")
}

fn functions() -> Vec<PropagatingEffect<IntFn>> {
    carriers(
        (|x| x * 3) as IntFn,
        CausalityError::MaxStepsExceeded(),
        "function",
    )
}

/// `fmap(m, id) == m` and `fmap(fmap(m, f), g) == fmap(m, g . f)` on every channel.
fn assert_functor_laws<W>()
where
    W: Functor<W> + HKT<Type<i32> = PropagatingEffect<i32>>,
{
    for m in arguments() {
        assert_eq!(W::fmap(m.clone(), |x: i32| x), m, "identity");
        let stepwise: PropagatingEffect<i32> =
            W::fmap(W::fmap(m.clone(), |x: i32| x + 1), |x: i32| x * 10);
        assert_eq!(stepwise, W::fmap(m, |x: i32| (x + 1) * 10), "composition");
    }
}

#[test]
fn functor_laws_hold_for_every_witness() {
    assert_functor_laws::<EffectW>();
    assert_functor_laws::<ProcessW>();
    assert_functor_laws::<GenericW>();
}

/// `fmap` is one function: the three witnesses, the inherent method and `CausalFlow::map`.
#[test]
fn fmap_agrees_on_every_carrier_shape() {
    let f = |x: i32| x + 1;
    for m in arguments() {
        let inherent = m.clone().fmap(f);
        assert_eq!(<EffectW as Functor<EffectW>>::fmap(m.clone(), f), inherent);
        assert_eq!(
            <ProcessW as Functor<ProcessW>>::fmap(m.clone(), f),
            inherent
        );
        assert_eq!(
            <GenericW as Functor<GenericW>>::fmap(m.clone(), f),
            inherent
        );
        assert_eq!(CausalFlow::from(m).map(f).into_effect(), inherent);
    }
}

/// `apply` is one function across the three witnesses. Its channels: a value iff both operands
/// carry one, else the function's error, else the argument's error, else absence; the function's
/// log before the argument's; a context if either operand has one.
///
/// Two of these rows record the present behaviour, not a law: a command in either operand is
/// lost, and an absent function with an errored argument yields the argument's error, where a
/// `bind` on the absent function would yield absence.
#[test]
fn apply_agrees_on_every_pair_of_carrier_shapes() {
    for func in functions() {
        for arg in arguments() {
            let expected_outcome = match (func.outcome(), arg.outcome()) {
                (Err(e), _) | (_, Err(e)) => Err(e.clone()),
                (Ok(f), Ok(a)) if f.is_value() && a.is_value() => Ok(CausalEffect::value(21)),
                _ => Ok(CausalEffect::none()),
            };
            let has_context = func.context().is_some() || arg.context().is_some();

            let out = <EffectW as Applicative<EffectW>>::apply(func.clone(), arg.clone());

            assert_eq!(out.outcome(), &expected_outcome);
            assert_eq!(out.context().is_some(), has_context);
            assert_eq!(
                out.logs().messages().collect::<Vec<_>>(),
                ["function", "argument"]
            );
            assert_eq!(
                <ProcessW as Applicative<ProcessW>>::apply(func.clone(), arg.clone()),
                out
            );
            assert_eq!(
                <GenericW as Applicative<GenericW>>::apply(func.clone(), arg),
                out
            );
        }
    }
}

/// The value-only `Monad` of `PropagatingEffectWitness` on every shape but the command, which the
/// reasoning engine folds before a value-level bind.
#[test]
fn effect_witness_monad_laws_hold_off_commands() {
    let f = |x: i32| {
        PropagatingEffect::new(
            Ok(CausalEffect::value(x + 1)),
            (),
            None,
            EffectLog::from("f"),
        )
    };
    let g = |x: i32| {
        PropagatingEffect::new(
            Ok(CausalEffect::value(x * 10)),
            (),
            Some(()),
            EffectLog::from("g"),
        )
    };
    let raise = |_: i32| -> PropagatingEffect<i32> {
        PropagatingEffect::new(
            Err(CausalityError::MaxStepsExceeded()),
            (),
            None,
            EffectLog::from("raised"),
        )
    };

    assert_eq!(EffectW::bind(EffectW::pure(5), f), f(5), "left identity");
    assert_eq!(EffectW::bind(EffectW::pure(5), g), g(5), "left identity");

    for m in arguments() {
        if m.command_target().is_some() {
            continue;
        }
        assert_eq!(EffectW::bind(m.clone(), EffectW::pure), m, "right identity");
        assert_eq!(
            EffectW::bind(EffectW::bind(m.clone(), f), g),
            EffectW::bind(m.clone(), |x| EffectW::bind(f(x), g)),
            "associativity"
        );
        assert_eq!(
            EffectW::bind(EffectW::bind(m.clone(), raise), g),
            EffectW::bind(m, |x| EffectW::bind(raise(x), g)),
            "associativity across a raise"
        );
    }
}

/// `fmap` consistency on a same-type closure (`i32 -> i32`).
#[test]
fn fmap_same_type_agrees_across_witnesses() {
    let val: PropagatingEffect<i32> = EffectW::pure(42);
    let proc: PropagatingProcess<i32, (), ()> = val.clone();

    let via_effect = <EffectW as Functor<EffectW>>::fmap(val, |x| x * 2);
    let via_process = <ProcessW as Functor<ProcessW>>::fmap(proc, |x| x * 2);

    assert_eq!(
        via_effect, via_process,
        "fmap diverges between PropagatingEffectWitness and PropagatingProcessWitness \
         on the shared carrier (same-type closure)"
    );
}

/// `fmap` consistency on a type-changing closure (`i32 -> bool`). The two
/// impls take different code paths for the same operation; they must still
/// produce the same output on the shared carrier.
#[test]
fn fmap_type_changing_agrees_across_witnesses() {
    let val: PropagatingEffect<i32> = EffectW::pure(7);
    let proc: PropagatingProcess<i32, (), ()> = val.clone();

    let via_effect = <EffectW as Functor<EffectW>>::fmap(val, |x| x % 2 == 0);
    let via_process = <ProcessW as Functor<ProcessW>>::fmap(proc, |x| x % 2 == 0);

    assert_eq!(
        via_effect, via_process,
        "fmap diverges between PropagatingEffectWitness and PropagatingProcessWitness \
         on the shared carrier (type-changing closure)"
    );
}

/// `fmap` consistency on a `None` (absence) carrier — the case that used to diverge
/// (`InternalLogicError`). Both witnesses are now total: a `None` effect passes through unchanged.
#[test]
fn fmap_on_none_agrees_across_witnesses() {
    let val: PropagatingEffect<i32> =
        PropagatingEffect::new(Ok(CausalEffect::none()), (), None, EffectLog::new());
    let proc: PropagatingProcess<i32, (), ()> = val.clone();

    let via_effect = <EffectW as Functor<EffectW>>::fmap(val, |x| x * 2);
    let via_process = <ProcessW as Functor<ProcessW>>::fmap(proc, |x| x * 2);

    assert!(via_effect.is_ok() && via_effect.value().is_none());
    assert_eq!(
        via_effect, via_process,
        "fmap on a `None` carrier diverges between the two witnesses"
    );
}

/// `fmap` consistency on a command (`RelayTo`) carrier — the case that used to diverge. Both
/// witnesses are now total: the command is preserved (its value leaf mapped through the tree).
#[test]
fn fmap_on_command_agrees_across_witnesses() {
    let cmd = || CausalEffect::relay_to(2, CausalEffect::value(7_i32));
    let val: PropagatingEffect<i32> = PropagatingEffect::new(Ok(cmd()), (), None, EffectLog::new());
    let proc: PropagatingProcess<i32, (), ()> = val.clone();

    let via_effect = <EffectW as Functor<EffectW>>::fmap(val, |x| x + 1);
    let via_process = <ProcessW as Functor<ProcessW>>::fmap(proc, |x| x + 1);

    // The command survives with its target intact and its leaf mapped: RelayTo(2, value(8)).
    // Assert the mapped leaf independently: if `map` were silently skipped on command carriers,
    // both witnesses would produce `RelayTo(2, value(7))` and the cross-witness equality below
    // would still pass. Pin the leaf value so that regression is caught.
    let (target, inner) = via_effect
        .effect()
        .cloned()
        .and_then(CausalEffect::into_command)
        .expect("fmap dropped the command carrier");
    assert_eq!(target, 2);
    assert_eq!(
        inner.into_value(),
        Some(8),
        "fmap did not map the command's value leaf from 7 to 8"
    );
    assert_eq!(
        via_effect, via_process,
        "fmap on a command carrier diverges between the two witnesses"
    );
}

// NOTE: a `Monad::bind` consistency test across the two witnesses was removed.
// `PropagatingProcessWitness` no longer implements the value-only `Monad` trait, because that bind
// cannot thread the Markovian `State` channel. The canonical state-threading bind is the
// `CausalMonad` trait; see `types/causal_monad/causal_monad_tests.rs`.

/// `Pure::pure` consistency. Lifting a value through either witness produces
/// the same carrier.
#[test]
fn pure_agrees_across_witnesses() {
    let via_effect: PropagatingEffect<i32> = EffectW::pure(99);
    let via_process: PropagatingProcess<i32, (), ()> = ProcessW::pure(99);

    assert_eq!(
        via_effect, via_process,
        "pure diverges between PropagatingEffectWitness and PropagatingProcessWitness"
    );
}
