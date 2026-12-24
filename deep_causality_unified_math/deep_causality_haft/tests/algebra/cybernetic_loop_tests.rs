/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CyberneticLoop, HKT5Unbound};

// Mock Cybernetic Loop Structure
// (Sensor, Controller, Actuator, Feedback, Meta)
#[derive(Debug, PartialEq, Clone)]
struct System<S, C, A, F, M>(S, C, A, F, M);

struct SystemWitness;
impl HKT5Unbound for SystemWitness {
    type Type<S, C, A, F, M> = System<S, C, A, F, M>;
}

impl CyberneticLoop<SystemWitness> for SystemWitness {
    fn control_step<S, B, C, A, E, FObserve, FDecide>(
        agent: System<S, B, C, A, E>,
        sensor_input: S,
        observe_fn: FObserve,
        decide_fn: FDecide,
    ) -> Result<A, E>
    where
        FObserve: Fn(S, &C) -> B,
        FDecide: Fn(B, &C) -> A,
    {
        // The agent carries the single context (its 3rd component). Both the
        // observe and decide steps borrow it, so no context value needs to be
        // fabricated.
        let System(_sensor, _belief, context, _action, _entropy) = agent;
        let belief = observe_fn(sensor_input, &context);
        let action = decide_fn(belief, &context);
        Ok(action)
    }
}

#[test]
fn test_cybernetic_loop() {
    let sys = System(1, 2, 3, 4, 100);

    // Test control_step
    let result = SystemWitness::control_step(
        sys,
        10,           // sensor input
        |s, c| s + c, // observe: sensor -> belief
        |b, c| b * c, // decide: belief -> action
    );

    assert_eq!(result, Ok(39)); // context 3: (10 + 3) * 3 = 39
}
