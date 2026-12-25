/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::utils_test::test_utils;
use deep_causality::utils_test::test_utils_csm;
use deep_causality::{
    ActionError, BaseCausaloid, CSM, CausalAction, CausalState, CsmError, CsmEvaluable,
    PropagatingEffect, UncertainParameter,
};
use deep_causality_context::BaseContext;
use std::fmt::Debug;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

/// The machine's own log entry of every state, in evaluation order.
fn machine_entries<O>(csm: &CSM<f64, O, Arc<RwLock<BaseContext>>>) -> Vec<String>
where
    O: CsmEvaluable + Default + Debug + Clone + Send + Sync + 'static,
{
    csm.eval_all_states()
        .expect("every state evaluates")
        .iter()
        .filter_map(|(_, effect)| effect.logs().messages().last().map(str::to_string))
        .collect()
}

#[test]
fn eval_all_states_inactive_state_fires_nothing() {
    let data = test_utils::get_test_single_data(0.23f64);
    let causaloid = test_utils::get_test_causaloid_deterministic(23);
    let cs = CausalState::new(42, 1, data, causaloid, None);
    // The action fails when it is fired.
    let ca = test_utils_csm::get_test_error_action();
    let csm = CSM::new(&[(&cs, &ca)]);

    let results = csm.eval_all_states().expect("the action is not fired");

    assert_eq!(results.len(), 1);
    let (id, effect) = &results[0];
    assert_eq!(*id, 42);
    assert_eq!(effect.value(), Some(&false));
    assert_eq!(
        effect.logs().messages().last(),
        Some("CSM state 42 (version 1): inactive")
    );
}

#[test]
fn update_all_states_replaces_every_previous_state() {
    let causaloid = test_utils::get_test_causaloid_deterministic(23);
    let state = |id, version| {
        let data = test_utils::get_test_single_data(0.23f64);
        CausalState::new(id, version, data, causaloid.clone(), None)
    };
    let ca = test_utils_csm::get_test_action();
    let csm = CSM::new(&[(&state(42, 1), &ca), (&state(2, 1), &ca)]);

    let res = csm.update_all_states(&[(&state(2, 7), &ca), (&state(3, 8), &ca)]);
    assert!(res.is_ok());

    assert_eq!(csm.len(), 2);
    assert_eq!(
        machine_entries(&csm),
        [
            "CSM state 2 (version 7): inactive",
            "CSM state 3 (version 8): inactive"
        ]
    );
}

/// A state ID given twice is refused, and the machine keeps the states it has.
#[test]
fn update_all_states_refuses_a_repeated_id() {
    let causaloid = test_utils::get_test_causaloid_deterministic(23);
    let state = |id, version| {
        let data = test_utils::get_test_single_data(0.23f64);
        CausalState::new(id, version, data, causaloid.clone(), None)
    };
    let ca = test_utils_csm::get_test_action();
    let csm = CSM::new(&[(&state(42, 1), &ca)]);

    let res = csm.update_all_states(&[
        (&state(2, 7), &ca),
        (&state(3, 8), &ca),
        (&state(2, 9), &ca),
    ]);

    let err = res.expect_err("state 2 is given twice");
    assert_eq!(err.0, "State 2 is given more than once.");
    assert_eq!(
        machine_entries(&csm),
        ["CSM state 42 (version 1): inactive"]
    );
}

/// States 1 and 4 are active, state 2 is not, and state 3 is active with an action that fails.
/// The evaluation stops at state 3: only the action of state 1 has fired.
#[test]
fn eval_all_states_stops_at_the_first_failure() {
    static FIRED: AtomicUsize = AtomicUsize::new(0);
    fn count() -> Result<(), ActionError> {
        FIRED.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    let state = |id, data| {
        CausalState::new(
            id,
            1,
            test_utils::get_test_single_data(data),
            test_utils::get_test_causaloid_deterministic(23),
            None,
        )
    };
    let count = CausalAction::new(count, "count", 1);
    let fail = test_utils_csm::get_test_error_action();
    let (s1, s2, s3, s4) = (state(1, 0.6), state(2, 0.1), state(3, 0.6), state(4, 0.6));

    let csm = CSM::new(&[(&s4, &count), (&s3, &fail), (&s2, &count), (&s1, &count)]);
    let err = csm.eval_all_states().unwrap_err();
    assert!(matches!(err, CsmError::Action(_)), "{err:?}");
    assert_eq!(FIRED.load(Ordering::SeqCst), 1);

    // Without state 3 the actions of both active states fire.
    assert!(csm.remove_single_state(3).is_ok());
    assert_eq!(csm.eval_all_states().map(|r| r.len()).ok(), Some(3));
    assert_eq!(FIRED.load(Ordering::SeqCst), 3);
}

#[test]
fn eval_all_states_error_eval_fails() {
    let id = 42;
    let version = 1;
    let data = PropagatingEffect::from_value(true);
    let causaloid = test_utils_csm::get_test_error_causaloid();

    let cs = CausalState::new(id, version, data, causaloid, None);
    let ca = test_utils_csm::get_test_action();
    let state_action = &[(&cs, &ca)];
    let csm = CSM::new(state_action);

    let res = csm.eval_all_states();

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    // The error message depends on validation.
    // Since we pass bool, it matches expected. The error is from causaloid itself "Error".
    assert!(err_msg.contains("CSM Causal Error"));
}

#[test]
fn eval_all_states_error_action_fails() {
    let id = 42;
    let version = 1;
    let data = PropagatingEffect::from_value(0.60f64);
    let causaloid = test_utils::get_test_causaloid_deterministic(23);

    let cs = CausalState::new(id, version, data, causaloid, None);
    let ca = test_utils_csm::get_test_error_action();
    let state_action = &[(&cs, &ca)];
    let csm = CSM::new(state_action);

    let res = csm.eval_all_states();

    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("CSM Action Error: ActionError: Error"));
}

/// State 1 with the value 0.6 is active and fires, state 2 with the value 0.23 is not.
fn check_uncertain_states<O>(causaloid: BaseCausaloid<f64, O>)
where
    O: CsmEvaluable + Default + Debug + Clone + Send + Sync + 'static,
{
    let state = |id, data| {
        CausalState::new(
            id,
            1,
            PropagatingEffect::from_value(data),
            causaloid.clone(),
            Some(UncertainParameter::new(0.9, 0.99, 0.01, 100)),
        )
    };
    let ca = test_utils_csm::get_test_action();
    let csm = CSM::new(&[(&state(1, 0.6), &ca), (&state(2, 0.23), &ca)]);

    assert_eq!(
        machine_entries(&csm),
        [
            "CSM state 1 (version 1): active; fired 'Test action' (version 1)",
            "CSM state 2 (version 1): inactive"
        ]
    );
}

#[test]
fn eval_all_states_uncertain_bool() {
    check_uncertain_states(test_utils::get_test_causaloid_uncertain_bool());
}

#[test]
fn eval_all_states_uncertain_float() {
    check_uncertain_states(test_utils::get_test_causaloid_uncertain_float());
}

// Eight states inserted out of order: an unordered map returns them sorted by chance once in
// 40,320 runs, so the assertion pins the ordering rather than the hash seed.
#[test]
fn eval_all_states_returns_every_effect_in_ascending_id_order() {
    let states: Vec<_> = [9usize, 2, 7, 4, 1, 8, 3, 6]
        .into_iter()
        .map(|id| {
            CausalState::new(
                id,
                1,
                test_utils::get_test_single_data(0.60f64),
                test_utils::get_test_causaloid_deterministic(id as u64),
                None,
            )
        })
        .collect();
    let ca = test_utils_csm::get_test_action();
    let pairs: Vec<_> = states.iter().map(|s| (s, &ca)).collect();
    let csm = CSM::new(&pairs);

    let results = csm.eval_all_states().expect("every state evaluates");

    let ids: Vec<usize> = results.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, vec![1, 2, 3, 4, 6, 7, 8, 9]);
    for (id, effect) in &results {
        assert_eq!(effect.value(), Some(&true));
        let expected =
            format!("CSM state {id} (version 1): active; fired 'Test action' (version 1)");
        assert_eq!(effect.logs().messages().last(), Some(expected.as_str()));
    }
}
