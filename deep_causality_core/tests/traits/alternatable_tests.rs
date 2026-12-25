/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_core::*;

#[derive(Clone, Debug, Default, PartialEq)]
struct St {
    counter: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct Cfg {
    label: &'static str,
}

// Generic helper that requires the full triple capability. If the blanket
// `impl<T, V, C, S> Alternatable<V, C, S> for T where T: AlternatableValue<V>
// + AlternatableContext<C> + AlternatableState<S>` is wired correctly, any
// carrier supporting all three sub-traits will satisfy this bound without an
// explicit impl.
fn triple_alternate<T, V, C, S>(carrier: T, v: V, c: C, s: S) -> T
where
    T: Alternatable<V, C, S>,
{
    carrier
        .alternate_value(v)
        .alternate_context(c)
        .alternate_state(s)
}

/// On an errored carrier all three alternations together leave every channel as it was; on any
/// success carrier they replace all three and append one entry each, after the existing log.
fn assert_alternation_contract<T>(channels: impl Fn(T) -> Channels, seed: impl Fn(Outcome) -> T)
where
    T: Alternatable<i32, Cfg, St>,
{
    let alternate = |outcome| {
        channels(triple_alternate(
            seed(outcome),
            99,
            Cfg { label: "new" },
            St { counter: 9 },
        ))
    };
    let error = || Err(CausalityError::MissingContext());

    assert_eq!(alternate(error()), channels(seed(error())));

    for effect in [
        CausalEffect::value(1),
        CausalEffect::none(),
        CausalEffect::relay_to(3, CausalEffect::value(1)),
    ] {
        let value_entry = format!("!!ValueAlternation!!: {effect:?} replaced with Value(99)");
        let process = alternate(Ok(effect));
        assert_eq!(process.outcome(), &Ok(CausalEffect::value(99)));
        assert_eq!(process.state(), &St { counter: 9 });
        assert_eq!(process.context(), &Some(Cfg { label: "new" }));
        assert_eq!(
            process.logs().messages().collect::<Vec<_>>(),
            [
                "upstream",
                value_entry.as_str(),
                "!!ContextAlternation!!: context replaced",
                "!!StateAlternation!!: state replaced",
            ]
        );
    }
}

type Channels = PropagatingProcess<i32, St, Cfg>;
type Outcome = Result<CausalEffect<i32>, CausalityError>;

fn seed_process(outcome: Outcome) -> Channels {
    PropagatingProcess::new(
        outcome,
        St { counter: 3 },
        Some(Cfg { label: "old" }),
        EffectLog::from("upstream"),
    )
}

/// The process and the flow facade are two carriers of one contract.
#[test]
fn test_every_carrier_meets_the_alternation_contract() {
    assert_alternation_contract(|p: Channels| p, seed_process);
    assert_alternation_contract(CausalFlow::into_process, |outcome| {
        CausalFlow::from(seed_process(outcome))
    });
}

#[test]
fn test_propagating_process_satisfies_full_alternatable_via_blanket_impl() {
    let initial = PropagatingProcess::pure(1_i32);
    let process = PropagatingProcess::with_state(initial, St::default(), Some(Cfg { label: "a" }));

    let new_state = St { counter: 7 };
    let new_cfg = Cfg { label: "b" };
    let alternated = triple_alternate(process, 99_i32, new_cfg.clone(), new_state.clone());

    if let Some(v) = alternated.value() {
        assert_eq!(*v, 99);
    } else {
        panic!("Expected Value(99)");
    }
    assert_eq!(alternated.context().clone().unwrap(), new_cfg);
    assert_eq!(*alternated.state(), new_state);
    assert!(alternated.is_ok());
}

#[test]
fn test_propagating_effect_also_satisfies_full_alternatable_via_unit_channels() {
    // The unit-channel impls mean PropagatingEffect satisfies the super-trait
    // too; calling alternate_context(()) and alternate_state(()) is well-typed
    // and observable only in the audit log.
    let effect = PropagatingEffect::pure(1_i32);
    let alternated = triple_alternate(effect, 42_i32, (), ());

    if let Some(v) = alternated.value() {
        assert_eq!(*v, 42);
    } else {
        panic!("Expected Value(42)");
    }
}
