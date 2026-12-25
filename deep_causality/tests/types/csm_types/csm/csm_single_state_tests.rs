/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::utils_test::test_utils;
use deep_causality::utils_test::test_utils_csm;
use deep_causality::{
    ActionError, BaseCausaloid, CSM, CausalAction, CausalEffect, CausalState, Causaloid,
    CsmEvaluable, PropagatingEffect, UncertainParameter,
};
use deep_causality_context::BaseContext;
use std::fmt::Debug;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, RwLock};

type TestCsm = CSM<f64, bool, Arc<RwLock<BaseContext>>>;
type TestState = CausalState<f64, bool, Arc<RwLock<BaseContext>>>;

/// A state that is active for data at or above 0.55. Its own data is 0.23.
fn state(id: usize, version: usize) -> TestState {
    CausalState::new(
        id,
        version,
        PropagatingEffect::from_value(0.23f64),
        test_utils::get_test_causaloid_deterministic(23),
        None,
    )
}

/// The machine's own log entry for the evaluation of `id` with `data`, or the error text.
fn machine_entry<O>(csm: &CSM<f64, O, Arc<RwLock<BaseContext>>>, id: usize, data: f64) -> String
where
    O: CsmEvaluable + Default + Debug + Clone + Send + Sync + 'static,
{
    match csm.eval_single_state(id, &PropagatingEffect::from_value(data)) {
        Ok(effect) => effect.logs().messages().last().unwrap_or("").to_string(),
        Err(err) => err.to_string(),
    }
}

#[test]
fn add_single_state() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &ca)]);
    let added = CausalAction::new(test_utils_csm::state_action, "added", 3);

    assert!(csm.add_single_state((state(2, 5), added)).is_ok());

    assert_eq!(csm.len(), 2);
    assert_eq!(
        machine_entry(&csm, 2, 0.6),
        "CSM state 2 (version 5): active; fired 'added' (version 3)"
    );
    assert_eq!(
        machine_entry(&csm, 42, 0.6),
        "CSM state 42 (version 1): active; fired 'Test action' (version 1)"
    );
}

#[test]
fn add_single_state_err_already_exists() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &ca)]);

    let err = csm.add_single_state((state(42, 2), ca)).unwrap_err();

    assert!(err.to_string().contains("State 42 already exists"));
    // The state that was there first stays.
    assert_eq!(csm.len(), 1);
    assert_eq!(
        machine_entry(&csm, 42, 0.23),
        "CSM state 42 (version 1): inactive"
    );
}

#[test]
fn update_single_state() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &ca)]);
    let updated = CausalAction::new(test_utils_csm::state_action, "updated", 3);

    assert!(csm.update_single_state((state(42, 2), updated)).is_ok());

    // Both the state and its action are replaced.
    assert_eq!(csm.len(), 1);
    assert_eq!(
        machine_entry(&csm, 42, 0.6),
        "CSM state 42 (version 2): active; fired 'updated' (version 3)"
    );
}

#[test]
fn update_single_state_err_not_found() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &ca)]);

    let err = csm.update_single_state((state(99, 2), ca)).unwrap_err();

    assert!(err.to_string().contains("State 99 does not exist"));
    assert_eq!(csm.len(), 1);
    assert_eq!(
        machine_entry(&csm, 42, 0.23),
        "CSM state 42 (version 1): inactive"
    );
    assert!(machine_entry(&csm, 99, 0.23).contains("State 99 does not exist"));
}

#[test]
fn remove_single_state() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &ca), (&state(2, 2), &ca)]);
    assert_eq!(csm.len(), 2);

    assert!(csm.remove_single_state(2).is_ok());

    assert_eq!(csm.len(), 1);
    assert!(machine_entry(&csm, 2, 0.23).contains("State 2 does not exist"));
    assert_eq!(
        machine_entry(&csm, 42, 0.23),
        "CSM state 42 (version 1): inactive"
    );

    assert!(csm.remove_single_state(42).is_ok());
    assert!(csm.is_empty());
}

#[test]
fn remove_single_state_err_not_found() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &ca)]);

    let err = csm.remove_single_state(99).unwrap_err();

    assert!(
        err.to_string()
            .contains("State 99 does not exist and cannot be removed")
    );
    assert_eq!(csm.len(), 1);
}

#[test]
fn eval_single_state_fires_the_action_of_an_active_state_once() {
    static FIRED: AtomicUsize = AtomicUsize::new(0);
    fn count() -> Result<(), ActionError> {
        FIRED.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    let action = CausalAction::new(count, "count", 1);
    let other = test_utils_csm::get_test_error_action();
    let csm: TestCsm = CSM::new(&[(&state(42, 1), &action), (&state(7, 1), &other)]);

    // The threshold 0.55 is part of the active range.
    for (data, fired) in [(0.23, 0), (0.55, 1), (0.54, 1), (0.60, 2)] {
        let res = csm.eval_single_state(42, &PropagatingEffect::from_value(data));
        assert!(res.is_ok(), "{res:?}");
        assert_eq!(FIRED.load(Ordering::SeqCst), fired, "after {data}");
    }
}

// Test for the case where the state does not exist.
#[test]
fn eval_single_state_error_not_found() {
    let id = 42;
    let version = 1;
    let data = PropagatingEffect::from_value(0.23f64);
    let causaloid = test_utils::get_test_causaloid_deterministic(23);

    let cs = CausalState::new(id, version, data, causaloid, None);
    let ca = test_utils_csm::get_test_action();
    let state_action = &[(&cs, &ca)];
    let csm = CSM::new(state_action);

    let eval_data = PropagatingEffect::from_value(0.23f64);
    // Use a non-existent ID
    let res = csm.eval_single_state(99, &eval_data);

    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("State 99 does not exist")
    );
}

// This test covers the case where the state evaluation itself fails.
// It adds coverage for the branch you identified.
#[test]
fn eval_single_state_error_eval_fails() {
    let id = 42;
    let version = 1;
    let data = PropagatingEffect::from_value(true);
    // This causaloid's causal_fn always returns an error.
    let causaloid = test_utils_csm::get_test_error_causaloid();

    let cs = CausalState::new(id, version, data, causaloid, None);
    let ca = test_utils_csm::get_test_action(); // Action won't be reached
    let state_action = &[(&cs, &ca)];
    let csm = CSM::new(state_action);

    let eval_data = PropagatingEffect::from_value(true);
    // Use the correct ID to ensure we get past the 'not found' check.
    let res = csm.eval_single_state(id, &eval_data);

    // The result should be an error because state.eval_with_data failed.
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("CSM Causal Error"));
}

// This test covers the case where the action fails to fire.
#[test]
fn eval_single_state_error_action_fails() {
    let id = 42;
    let version = 1;
    // Use data that makes the state active (0.60 > 0.55 threshold in test_causaloid)
    let data = PropagatingEffect::from_value(0.60f64);
    let causaloid = test_utils::get_test_causaloid_deterministic(23); // Returns Boolean(true)

    let cs = CausalState::new(id, version, data, causaloid, None);
    // Use an action that is designed to fail.
    let ca = test_utils_csm::get_test_error_action();
    let state_action = &[(&cs, &ca)];
    let csm = CSM::new(state_action);

    // Data that will make the state active
    let eval_data = test_utils::get_test_single_data(0.60f64);
    // Use the correct ID
    let res = csm.eval_single_state(id, &eval_data);

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("CSM Action Error: ActionError: Error"));
}

// A causaloid whose effect is a `RelayTo` (neither a plain `Value` nor an
// error). This drives the `_ => false` arm in `evaluate_and_fire_action`:
// the state is treated as inactive, so the (failing) action is never fired and
// the overall result is `Ok`.
fn relay_causaloid() -> BaseCausaloid<bool, bool> {
    fn causal_fn(_: bool) -> PropagatingEffect<bool> {
        PropagatingEffect::relay_to(7, CausalEffect::value(true))
    }
    Causaloid::new(55, causal_fn, "Relay Causaloid")
}

#[test]
fn eval_single_state_relay_effect_is_inactive_no_action() {
    let id = 42;
    let version = 1;
    let data = PropagatingEffect::from_value(true);
    let causaloid = relay_causaloid();

    let cs = CausalState::new(id, version, data, causaloid, None);
    // An action that would fail if fired, proving the relay effect is inactive.
    let ca = test_utils_csm::get_test_error_action();
    let state_action = &[(&cs, &ca)];
    let csm = CSM::new(state_action);

    let eval_data = PropagatingEffect::from_value(true);
    let res = csm.eval_single_state(id, &eval_data);

    // The relay value is not active, so the failing action is never fired.
    let effect = res.expect("the failing action is not fired");
    assert_eq!(effect.command_target(), Some(7));
    assert_eq!(
        effect.logs().messages().last(),
        Some("CSM state 42 (version 1): inactive")
    );
}

#[test]
fn eval_single_state_uncertain_bool() {
    let causaloid = test_utils::get_test_causaloid_uncertain_bool();
    let params = Some(UncertainParameter::new(0.9, 0.99, 0.01, 100));
    let data = PropagatingEffect::from_value(0.23f64);
    let cs = CausalState::new(1, 1, data, causaloid, params);
    let ca = test_utils_csm::get_test_action();
    let csm = CSM::new(&[(&cs, &ca)]);

    assert_eq!(
        machine_entry(&csm, 1, 0.6),
        "CSM state 1 (version 1): active; fired 'Test action' (version 1)"
    );
    assert_eq!(
        machine_entry(&csm, 1, 0.1),
        "CSM state 1 (version 1): inactive"
    );
}

#[test]
fn eval_single_state_uncertain_float() {
    let causaloid = test_utils::get_test_causaloid_uncertain_float();
    let params = Some(UncertainParameter::new(0.9, 0.99, 0.01, 100));
    let data = PropagatingEffect::from_value(0.23f64);
    let cs = CausalState::new(1, 1, data, causaloid, params);
    let ca = test_utils_csm::get_test_action();
    let csm = CSM::new(&[(&cs, &ca)]);

    assert_eq!(
        machine_entry(&csm, 1, 0.6),
        "CSM state 1 (version 1): active; fired 'Test action' (version 1)"
    );
    assert_eq!(
        machine_entry(&csm, 1, 0.1),
        "CSM state 1 (version 1): inactive"
    );
}

// The state version (2) and the action version (7) differ, so a swap between them shows.
fn versioned_machine() -> TestCsm {
    let causaloid = test_utils::get_test_causaloid_deterministic(23);
    let cs = CausalState::new(
        42,
        2,
        PropagatingEffect::from_value(0.23f64),
        causaloid,
        None,
    );
    let ca = CausalAction::new(test_utils_csm::state_action, "open valve", 7);
    CSM::new(&[(&cs, &ca)])
}

#[test]
fn eval_single_state_returns_the_effect_and_records_the_fired_action() {
    let csm = versioned_machine();

    let effect = csm
        .eval_single_state(42, &PropagatingEffect::from_value(0.60f64))
        .expect("state 42 exists and its action succeeds");

    assert_eq!(effect.value(), Some(&true));
    let messages: Vec<&str> = effect.logs().messages().collect();
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("Causaloid 23: Incoming effect")),
        "the causaloid's own entries are kept: {messages:?}"
    );
    assert_eq!(
        messages.last(),
        Some(&"CSM state 42 (version 2): active; fired 'open valve' (version 7)")
    );
}

#[test]
fn eval_single_state_records_an_inactive_state() {
    let csm = versioned_machine();

    let effect = csm
        .eval_single_state(42, &PropagatingEffect::from_value(0.23f64))
        .expect("state 42 exists");

    assert_eq!(effect.value(), Some(&false));
    assert_eq!(
        effect.logs().messages().last(),
        Some("CSM state 42 (version 2): inactive")
    );
}

/// Eight threads add the same state id at the same moment. Exactly one of them succeeds, and the
/// state it added is the one that stays.
#[test]
fn add_single_state_admits_one_of_many_concurrent_adds() {
    const THREADS: usize = 8;
    for _ in 0..200 {
        let csm: TestCsm = CSM::new(&[]);
        let barrier = Barrier::new(THREADS);
        let winners: Vec<usize> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..THREADS)
                .map(|version| {
                    let state = state(5, version);
                    let (csm, barrier) = (&csm, &barrier);
                    s.spawn(move || {
                        barrier.wait();
                        csm.add_single_state((state, test_utils_csm::get_test_action()))
                            .is_ok()
                            .then_some(version)
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().expect("the thread does not panic"))
                .collect()
        });

        assert_eq!(winners.len(), 1, "{winners:?}");
        let expected = format!(
            "CSM state 5 (version {}): active; fired 'Test action' (version 1)",
            winners[0]
        );
        assert_eq!(machine_entry(&csm, 5, 0.6), expected);
    }
}

/// One thread adds and removes state 5 while four others update it without pause. An update that
/// finds no state is refused, so the state is gone after every removal.
#[test]
fn update_single_state_does_not_bring_back_a_removed_state() {
    let ca = test_utils_csm::get_test_action();
    let csm: TestCsm = CSM::new(&[]);
    let done = AtomicBool::new(false);
    let barrier = Barrier::new(5);
    let reappeared = std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                barrier.wait();
                while !done.load(Ordering::SeqCst) {
                    let _ = csm.update_single_state((state(5, 2), ca.clone()));
                }
            });
        }
        barrier.wait();
        let reappeared = (0..20_000)
            .filter(|_| {
                let added = csm.add_single_state((state(5, 1), ca.clone())).is_ok();
                let removed = csm.remove_single_state(5).is_ok();
                !(added && removed && csm.is_empty())
            })
            .count();
        done.store(true, Ordering::SeqCst);
        reappeared
    });
    assert_eq!(reappeared, 0);
}
