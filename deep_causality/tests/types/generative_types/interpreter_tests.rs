/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::{
    CausalSystemState, Causaloid, Interpreter, ModelValidationError, OpStatus, OpTree, Operation,
};
use deep_causality_context::{
    BaseContext, BaseContextoid, ContextoidType, ContextuableGraph, Data,
};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

// Type aliases
type TestInput = i32;
type TestOutput = i32;
type TestContext = BaseContext;
type TestNode = BaseContextoid;
type TestState = CausalSystemState<TestInput, TestOutput, TestContext>;

// Helper function for Causaloid. Must be a fn pointer.
fn dummy_causal_fn(_: TestInput) -> deep_causality::PropagatingEffect<TestOutput> {
    deep_causality::PropagatingEffect::from_value(1)
}

// Helpers
fn create_dummy_causaloid(
    id: u64,
) -> Causaloid<TestInput, TestOutput, (), Arc<RwLock<TestContext>>> {
    Causaloid::new(id, dummy_causal_fn, "test_causaloid")
}

fn create_dummy_contextoid(id: u64) -> TestNode {
    TestNode::new(id, ContextoidType::Datoid(Data::new(id, 0.0)))
}

fn create_sys_state() -> TestState {
    CausalSystemState::new()
}

#[test]
fn test_interpreter_default_trait_impl() {
    // Exercises the `Default` impl, which delegates to `Interpreter::new()`.
    // Use the fully-qualified form so clippy does not rewrite it back to the
    // bare unit-struct literal (which would bypass the `Default` impl).
    let interpreter: Interpreter = Default::default();
    let state = create_sys_state();
    let id = 1;
    let causaloid = create_dummy_causaloid(id);
    let op = Operation::CreateCausaloid(id, causaloid);
    let tree = OpTree::new(op);

    let effect = interpreter.execute(&tree, state);
    assert!(effect.error.is_none());
}

#[test]
fn test_create_causaloid() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 1;
    let causaloid = create_dummy_causaloid(id);
    let op = Operation::CreateCausaloid(id, causaloid);
    let tree = OpTree::new(op);

    // Success
    let result = interpreter.execute(&tree, state.clone());
    assert!(result.value.is_some());
    assert!(result.error.is_none());
    assert!(!result.logs.is_empty());
    assert_eq!(result.value.as_ref().unwrap().causaloids.len(), 1);
    assert!(result.value.unwrap().causaloids.contains_key(&id));

    // Failure: Duplicate
    // First, execute successfully to get a state with the causaloid
    let state_with_c = interpreter.execute(&tree, state).value.unwrap();
    // Try to create the same causaloid again
    let result_fail = interpreter.execute(&tree, state_with_c);
    assert!(result_fail.error.is_some());
    match result_fail.error.unwrap() {
        ModelValidationError::DuplicateCausaloidID { id: err_id } => assert_eq!(err_id, id),
        _ => panic!("Expected DuplicateCausaloidID error"),
    }
}

#[test]
fn test_update_causaloid() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 1;
    let causaloid = create_dummy_causaloid(id);

    // Add Causaloid first
    let create_tree = OpTree::new(Operation::CreateCausaloid(id, causaloid.clone()));
    let state_with_c = interpreter
        .execute(&create_tree, state.clone())
        .value
        .unwrap();

    // Success
    let update_op = Operation::UpdateCausaloid(id, causaloid);
    let update_tree = OpTree::new(update_op);
    let result = interpreter.execute(&update_tree, state_with_c);
    assert!(result.value.is_some());
    assert!(result.error.is_none());
    assert!(result.value.unwrap().causaloids.contains_key(&id));

    // Failure: Not Found
    let result_fail = interpreter.execute(&update_tree, state); // Empty state
    assert!(result_fail.error.is_some());
    match result_fail.error.unwrap() {
        ModelValidationError::UpdateNodeError { .. } => (),
        _ => panic!("Expected UpdateNodeError"),
    }
}

#[test]
fn test_delete_causaloid() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 1;
    let causaloid = create_dummy_causaloid(id);

    // Add Causaloid first
    let create_tree = OpTree::new(Operation::CreateCausaloid(id, causaloid));
    let state_with_c = interpreter
        .execute(&create_tree, state.clone())
        .value
        .unwrap();

    // Success
    let delete_op = Operation::DeleteCausaloid(id);
    let delete_tree = OpTree::new(delete_op);
    let result = interpreter.execute(&delete_tree, state_with_c);
    assert!(result.value.is_some());
    assert!(result.error.is_none());
    assert!(result.value.unwrap().causaloids.is_empty());

    // Failure: Not Found
    let result_fail = interpreter.execute(&delete_tree, state); // Empty state
    assert!(result_fail.error.is_some());
    match result_fail.error.unwrap() {
        ModelValidationError::RemoveNodeError { .. } => (),
        _ => panic!("Expected RemoveNodeError"),
    }
}

#[test]
fn test_create_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 100;
    let name = "TestContext".to_string();
    let capacity = 10;
    let op = Operation::CreateContext {
        id,
        name: name.clone(),
        capacity,
    };
    let tree = OpTree::new(op);

    // Success
    let result = interpreter.execute(&tree, state.clone());
    assert!(result.value.is_some());
    assert!(result.error.is_none());
    assert!(result.value.unwrap().contexts.contains_key(&id));

    // Failure: Duplicate
    let state_with_ctx = interpreter.execute(&tree, state).value.unwrap();
    let result_fail = interpreter.execute(&tree, state_with_ctx);
    assert!(result_fail.error.is_some());
    match result_fail.error.unwrap() {
        ModelValidationError::DuplicateContextId { id: err_id } => assert_eq!(err_id, id),
        _ => panic!("Expected DuplicateContextId error"),
    }
}

#[test]
fn test_create_extra_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let ctx_id = 100;
    let extra_id = 101;

    // Check parent exists
    let create_extra_op = Operation::CreateExtraContext {
        context_id: ctx_id,
        extra_context_id: extra_id,
        capacity: 10,
    };
    let tree = OpTree::new(create_extra_op.clone());

    // Failure: Parent Not Found
    let result_fail_parent = interpreter.execute(&tree, state.clone());
    assert!(result_fail_parent.error.is_some());
    match result_fail_parent.error.unwrap() {
        ModelValidationError::TargetContextNotFound { id } => assert_eq!(id, ctx_id),
        _ => panic!("Expected TargetContextNotFound"),
    }

    // Prepare state with parent context
    let create_ctx_op = Operation::CreateContext {
        id: ctx_id,
        name: "C1".into(),
        capacity: 10,
    };
    let state_with_parent = interpreter
        .execute(&OpTree::new(create_ctx_op), state)
        .value
        .unwrap();

    // Success
    let result = interpreter.execute(&tree, state_with_parent.clone());
    assert!(result.value.is_some());
    assert!(result.error.is_none());
    assert!(result.value.unwrap().contexts.contains_key(&extra_id));

    // Failure: Duplicate Context ID
    // Create extra context first
    let state_with_extra = interpreter.execute(&tree, state_with_parent).value.unwrap();
    // Try to create it again
    let result_fail_dup = interpreter.execute(&tree, state_with_extra);
    assert!(result_fail_dup.error.is_some());
    match result_fail_dup.error.unwrap() {
        ModelValidationError::DuplicateContextId { id } => assert_eq!(id, extra_id),
        _ => panic!("Expected DuplicateContextId"),
    }
}

#[test]
fn test_update_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 100;

    // Add context first
    let create_tree = OpTree::new(Operation::CreateContext {
        id,
        name: "Old".into(),
        capacity: 10,
    });
    let state_with_ctx = interpreter
        .execute(&create_tree, state.clone())
        .value
        .unwrap();

    // Success
    let update_op = Operation::UpdateContext {
        id,
        new_name: Some("New".into()),
    };
    let update_tree = OpTree::new(update_op);
    let result = interpreter.execute(&update_tree, state_with_ctx);
    assert!(result.value.is_some());
    assert!(
        result
            .value
            .as_ref()
            .unwrap()
            .contexts
            .get(&id)
            .unwrap()
            .name()
            == "New"
    );

    // Failure: Not Found
    let result_fail = interpreter.execute(&update_tree, state);
    assert!(result_fail.error.is_some());
    match result_fail.error.unwrap() {
        ModelValidationError::TargetContextNotFound { .. } => (),
        _ => panic!("Expected TargetContextNotFound"),
    }
}

#[test]
fn test_delete_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 100;

    // Add context first
    let create_tree = OpTree::new(Operation::CreateContext {
        id,
        name: "DeleteMe".into(),
        capacity: 10,
    });
    let state_with_ctx = interpreter
        .execute(&create_tree, state.clone())
        .value
        .unwrap();

    // Success
    let delete_op = Operation::DeleteContext(id);
    let delete_tree = OpTree::new(delete_op);
    let result = interpreter.execute(&delete_tree, state_with_ctx);
    assert!(result.value.is_some());
    assert!(!result.value.unwrap().contexts.contains_key(&id));

    // Failure: Not Found
    let result_fail = interpreter.execute(&delete_tree, state);
    assert!(result_fail.error.is_some());
    match result_fail.error.unwrap() {
        ModelValidationError::TargetContextNotFound { .. } => (),
        _ => panic!("Expected TargetContextNotFound"),
    }
}

#[test]
fn test_add_contextoid_to_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let ctx_id = 100;
    let node_id = 1;
    let node = create_dummy_contextoid(node_id);

    // Prepare state with context
    let create_ctx_tree = OpTree::new(Operation::CreateContext {
        id: ctx_id,
        name: "C1".into(),
        capacity: 10,
    });
    let state_with_ctx = interpreter
        .execute(&create_ctx_tree, state.clone())
        .value
        .unwrap();

    let op = Operation::AddContextoidToContext {
        context_id: ctx_id,
        contextoid: node.clone(),
    };
    let tree = OpTree::new(op);

    // Success
    let result = interpreter.execute(&tree, state_with_ctx.clone());
    assert!(result.value.is_some());
    assert!(
        result
            .value
            .as_ref()
            .unwrap()
            .contexts
            .get(&ctx_id)
            .unwrap()
            .get_node_index_by_id(node_id)
            .is_some()
    );

    // Failure: Context Not Found
    let result_fail_ctx = interpreter.execute(&tree, state);
    assert!(result_fail_ctx.error.is_some());
    match result_fail_ctx.error.unwrap() {
        ModelValidationError::TargetContextNotFound { id } => assert_eq!(id, ctx_id),
        _ => panic!("Expected TargetContextNotFound"),
    }

    // Failure: Duplicate Node
    let state_with_node = result.value.unwrap();
    let result_fail_dup = interpreter.execute(&tree, state_with_node);
    assert!(result_fail_dup.error.is_some());
    match result_fail_dup.error.unwrap() {
        ModelValidationError::AddContextoidError { .. } => (),
        _ => panic!("Expected AddContextoidError"),
    }
}

#[test]
fn test_update_contextoid_in_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let ctx_id = 100;
    let node_id = 1;
    let node = create_dummy_contextoid(node_id);
    let new_node = create_dummy_contextoid(node_id); // Same ID

    // Prepare state with context and node
    let create_ctx_op = Operation::CreateContext {
        id: ctx_id,
        name: "C1".into(),
        capacity: 10,
    };
    let add_node_op = Operation::AddContextoidToContext {
        context_id: ctx_id,
        contextoid: node,
    };

    // Sequence to build state
    let root = OpTree::new(Operation::Sequence)
        .add_child(OpTree::new(create_ctx_op))
        .add_child(OpTree::new(add_node_op));

    let state_prepared = interpreter.execute(&root, state.clone()).value.unwrap();

    let update_op = Operation::UpdateContextoidInContext {
        context_id: ctx_id,
        existing_contextoid: node_id,
        new_contextoid: new_node,
    };
    let update_tree = OpTree::new(update_op.clone());

    // Success
    let result = interpreter.execute(&update_tree, state_prepared);
    assert!(result.value.is_some());
    assert!(result.error.is_none());

    // Failure: Context Not Found
    let result_fail_ctx = interpreter.execute(&update_tree, state.clone());
    match result_fail_ctx.error.unwrap() {
        ModelValidationError::TargetContextNotFound { .. } => (),
        _ => panic!("Expected TargetContextNotFound"),
    }

    // Failure: Node Not Found (Context exists but empty)
    let create_empty_ctx_tree = OpTree::new(Operation::CreateContext {
        id: ctx_id,
        name: "C1".into(),
        capacity: 10,
    });
    let state_empty_ctx = interpreter
        .execute(&create_empty_ctx_tree, state)
        .value
        .unwrap();
    let result_fail_node = interpreter.execute(&update_tree, state_empty_ctx);
    match result_fail_node.error.unwrap() {
        ModelValidationError::UpdateNodeError { .. } => (),
        _ => panic!("Expected UpdateNodeError"),
    }
}

#[test]
fn test_delete_contextoid_from_context() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let ctx_id = 100;
    let node_id = 1;
    let node = create_dummy_contextoid(node_id);

    // Prepare state
    let root = OpTree::new(Operation::Sequence)
        .add_child(OpTree::new(Operation::CreateContext {
            id: ctx_id,
            name: "C1".into(),
            capacity: 10,
        }))
        .add_child(OpTree::new(Operation::AddContextoidToContext {
            context_id: ctx_id,
            contextoid: node,
        }));

    let state_prepared = interpreter.execute(&root, state.clone()).value.unwrap();

    let delete_op = Operation::DeleteContextoidFromContext {
        context_id: ctx_id,
        contextoid_id: node_id,
    };
    let delete_tree = OpTree::new(delete_op.clone());

    // Success
    let result = interpreter.execute(&delete_tree, state_prepared);
    assert!(result.value.is_some());
    assert!(
        result
            .value
            .unwrap()
            .contexts
            .get(&ctx_id)
            .unwrap()
            .get_node_index_by_id(node_id)
            .is_none()
    );

    // Failure: Context Not Found
    let result_fail_ctx = interpreter.execute(&delete_tree, state.clone());
    match result_fail_ctx.error.unwrap() {
        ModelValidationError::TargetContextNotFound { .. } => (),
        _ => panic!("Expected TargetContextNotFound"),
    }

    // Failure: Node Not Found
    let create_empty_ctx_tree = OpTree::new(Operation::CreateContext {
        id: ctx_id,
        name: "C1".into(),
        capacity: 10,
    });
    let state_empty_ctx = interpreter
        .execute(&create_empty_ctx_tree, state)
        .value
        .unwrap();
    let result_fail_node = interpreter.execute(&delete_tree, state_empty_ctx);
    match result_fail_node.error.unwrap() {
        ModelValidationError::RemoveNodeError { .. } => (),
        _ => panic!("Expected RemoveNodeError"),
    }
}

#[test]
fn test_noop_and_sequence() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();

    // NoOp does nothing
    let no_op_tree = OpTree::new(Operation::NoOp);
    let result_noop = interpreter.execute(&no_op_tree, state.clone());
    assert!(result_noop.value.is_some());
    assert!(result_noop.value.unwrap().causaloids.is_empty());

    // Sequence execution
    let id1 = 1;
    let id2 = 2;
    let seq_tree = OpTree::new(Operation::Sequence)
        .add_child(OpTree::new(Operation::CreateCausaloid(
            id1,
            create_dummy_causaloid(id1),
        )))
        .add_child(OpTree::new(Operation::CreateCausaloid(
            id2,
            create_dummy_causaloid(id2),
        )));

    let result_seq = interpreter.execute(&seq_tree, state.clone());
    assert!(result_seq.value.is_some());
    let final_state = result_seq.value.unwrap();
    assert!(final_state.causaloids.contains_key(&id1));
    assert!(final_state.causaloids.contains_key(&id2));

    // Sequence Short-circuit
    // Create id1, then try to create id1 again (fail)
    let fail_seq_tree = OpTree::new(Operation::Sequence)
        .add_child(OpTree::new(Operation::CreateCausaloid(
            id1,
            create_dummy_causaloid(id1),
        )))
        .add_child(OpTree::new(Operation::CreateCausaloid(
            id1,
            create_dummy_causaloid(id1),
        )));

    let result_fail_seq = interpreter.execute(&fail_seq_tree, state);
    assert!(result_fail_seq.error.is_some());
    match result_fail_seq.error.unwrap() {
        ModelValidationError::DuplicateCausaloidID { .. } => (),
        _ => panic!("Expected DuplicateCausaloidID"),
    }
}

#[test]
fn test_causal_system_state_defaults() {
    let state = CausalSystemState::<TestInput, TestOutput, TestContext>::default();
    assert!(state.causaloids.is_empty());
    assert!(state.contexts.is_empty());

    let state_new = CausalSystemState::<TestInput, TestOutput, TestContext>::new();
    assert!(state_new.causaloids.is_empty());

    // Test Clone
    let mut state_clone = state.clone();
    assert!(state_clone.contexts.is_empty());

    // Modify clone to ensure deep copy (though HashMap is deep copy by default)
    state_clone
        .contexts
        .insert(1, BaseContext::with_capacity(1, "test", 10));
    assert!(!state_clone.contexts.is_empty());
    assert!(state.contexts.is_empty());

    // Test Debug
    let debug_str = format!("{:?}", state);
    assert!(debug_str.contains("CausalSystemState"));
    assert!(debug_str.contains("causaloids"));
    assert!(debug_str.contains("contexts"));
}

#[test]
fn test_interpreter_default() {
    let interpreter = Interpreter;
    let state = create_sys_state();
    // Just verify it works
    let op = Operation::NoOp;
    let tree = OpTree::new(op);
    let res = interpreter.execute(&tree, state);
    assert!(res.value.is_some());
}

#[test]
fn test_update_context_no_change() {
    let interpreter = Interpreter::new();
    let state = create_sys_state();
    let id = 100;

    // Add context first
    let create_tree = OpTree::new(Operation::CreateContext {
        id,
        name: "Old".into(),
        capacity: 10,
    });
    let state_with_ctx = interpreter
        .execute(&create_tree, state.clone())
        .value
        .unwrap();

    // Update with None name (no change)
    let update_op = Operation::UpdateContext { id, new_name: None };
    let update_tree = OpTree::new(update_op);
    let result = interpreter.execute(&update_tree, state_with_ctx);

    assert!(result.value.is_some());
    // Name should remain "Old"
    assert_eq!(
        result.value.unwrap().contexts.get(&id).unwrap().name(),
        "Old"
    );
}

type TestOperation = Operation<TestInput, TestOutput, TestContext, TestNode>;

/// What a state holds: the description of each causaloid, and for each context its name, its
/// number of contextoids and the data of contextoid 7.
type Content = (
    BTreeMap<u64, String>,
    BTreeMap<u64, (String, usize, Option<f64>)>,
);

fn content(state: &TestState) -> Content {
    let causaloids = state
        .causaloids
        .iter()
        .map(|(id, c)| (*id, c.description().to_string()))
        .collect();
    let contexts = state
        .contexts
        .iter()
        .map(|(id, c)| {
            let row = (
                c.name().to_string(),
                c.number_of_nodes(),
                c.get_data_by_id(7),
            );
            (*id, row)
        })
        .collect();
    (causaloids, contexts)
}

fn causaloid(id: u64, description: &str) -> Causaloid<i32, i32, (), Arc<RwLock<TestContext>>> {
    Causaloid::new(id, dummy_causal_fn, description)
}

fn datoid(id: u64, data: f64) -> TestNode {
    TestNode::new(id, ContextoidType::Datoid(Data::new(id, data)))
}

/// Causaloid 1 and context 100 with contextoid 7 holding 0.5.
fn populated_state() -> TestState {
    let mut state = create_sys_state();
    state.causaloids.insert(1, causaloid(1, "first"));
    let mut context = BaseContext::with_capacity(100, "base", 4);
    context.add_node(datoid(7, 0.5)).expect("7 is new");
    state.contexts.insert(100, context);
    state
}

/// Every successful operation changes what it names and nothing else, and logs one success with
/// its name and target.
#[test]
fn test_each_operation_changes_its_target_only() {
    let base = |name: &str, nodes, data| (100, (name.to_string(), nodes, data));
    let first = || (1, "first".to_string());
    let full = || base("base", 1, Some(0.5));

    let cases: Vec<(TestOperation, &str, &str, Content)> = vec![
        (
            Operation::CreateCausaloid(2, causaloid(2, "second")),
            "CreateCausaloid",
            "2",
            (
                BTreeMap::from([first(), (2, "second".to_string())]),
                BTreeMap::from([full()]),
            ),
        ),
        (
            Operation::UpdateCausaloid(1, causaloid(1, "updated")),
            "UpdateCausaloid",
            "1",
            (
                BTreeMap::from([(1, "updated".to_string())]),
                BTreeMap::from([full()]),
            ),
        ),
        (
            Operation::DeleteCausaloid(1),
            "DeleteCausaloid",
            "1",
            (BTreeMap::new(), BTreeMap::from([full()])),
        ),
        (
            Operation::CreateContext {
                id: 200,
                name: "second".into(),
                capacity: 4,
            },
            "CreateContext",
            "200",
            (
                BTreeMap::from([first()]),
                BTreeMap::from([full(), (200, ("second".to_string(), 0, None))]),
            ),
        ),
        (
            Operation::CreateExtraContext {
                context_id: 100,
                extra_context_id: 200,
                capacity: 4,
            },
            "CreateExtraContext",
            "200",
            (
                BTreeMap::from([first()]),
                BTreeMap::from([full(), (200, ("ExtraContext_200".to_string(), 0, None))]),
            ),
        ),
        (
            Operation::UpdateContext {
                id: 100,
                new_name: Some("renamed".into()),
            },
            "UpdateContext",
            "100",
            (
                BTreeMap::from([first()]),
                BTreeMap::from([base("renamed", 1, Some(0.5))]),
            ),
        ),
        (
            Operation::DeleteContext(100),
            "DeleteContext",
            "100",
            (BTreeMap::from([first()]), BTreeMap::new()),
        ),
        (
            Operation::AddContextoidToContext {
                context_id: 100,
                contextoid: datoid(8, 0.25),
            },
            "AddContextoidToContext",
            "100",
            (
                BTreeMap::from([first()]),
                BTreeMap::from([base("base", 2, Some(0.5))]),
            ),
        ),
        (
            Operation::UpdateContextoidInContext {
                context_id: 100,
                existing_contextoid: 7,
                new_contextoid: datoid(7, 0.75),
            },
            "UpdateContextoidInContext",
            "100",
            (
                BTreeMap::from([first()]),
                BTreeMap::from([base("base", 1, Some(0.75))]),
            ),
        ),
        (
            Operation::DeleteContextoidFromContext {
                context_id: 100,
                contextoid_id: 7,
            },
            "DeleteContextoidFromContext",
            "100",
            (
                BTreeMap::from([first()]),
                BTreeMap::from([base("base", 0, None)]),
            ),
        ),
    ];

    for (op, name, target, expected) in cases {
        let result = Interpreter::new().execute(&OpTree::new(op), populated_state());
        assert_eq!(result.error, None, "{name}");
        let state = result
            .value
            .expect("a successful operation returns a state");
        assert_eq!(content(&state), expected, "{name}");

        assert_eq!(result.logs.len(), 1, "{name}");
        let entry = &result.logs.entries[0];
        assert_eq!(entry.operation_name, name);
        assert_eq!(entry.target_id, target, "{name}");
        assert_eq!(entry.status, OpStatus::Success, "{name}");
    }
}

/// Every failing operation reports its error, logs one failure under its name, and hands back no
/// state that differs from the one it was given.
#[test]
fn test_each_failing_operation_is_logged_and_changes_nothing() {
    use ModelValidationError as E;
    let missing_context = || E::TargetContextNotFound { id: 9 };

    let cases: Vec<(TestOperation, &str, &str, Option<ModelValidationError>)> = vec![
        (
            Operation::CreateCausaloid(1, causaloid(1, "again")),
            "CreateCausaloid",
            "1",
            Some(E::DuplicateCausaloidID { id: 1 }),
        ),
        (
            Operation::UpdateCausaloid(9, causaloid(9, "none")),
            "UpdateCausaloid",
            "9",
            Some(E::UpdateNodeError {
                err: "Causaloid with ID 9 not found".into(),
            }),
        ),
        (
            Operation::DeleteCausaloid(9),
            "DeleteCausaloid",
            "9",
            Some(E::RemoveNodeError {
                err: "Causaloid with ID 9 not found.".into(),
            }),
        ),
        (
            Operation::CreateContext {
                id: 100,
                name: "again".into(),
                capacity: 4,
            },
            "CreateContext",
            "100",
            Some(E::DuplicateContextId { id: 100 }),
        ),
        (
            Operation::CreateExtraContext {
                context_id: 9,
                extra_context_id: 200,
                capacity: 4,
            },
            "CreateExtraContext",
            "9",
            Some(missing_context()),
        ),
        (
            Operation::CreateExtraContext {
                context_id: 100,
                extra_context_id: 100,
                capacity: 4,
            },
            "CreateExtraContext",
            "100",
            Some(E::DuplicateContextId { id: 100 }),
        ),
        (
            Operation::UpdateContext {
                id: 9,
                new_name: Some("none".into()),
            },
            "UpdateContext",
            "9",
            Some(missing_context()),
        ),
        (
            Operation::DeleteContext(9),
            "DeleteContext",
            "9",
            Some(missing_context()),
        ),
        (
            Operation::AddContextoidToContext {
                context_id: 9,
                contextoid: datoid(8, 0.25),
            },
            "AddContextoidToContext",
            "9",
            Some(missing_context()),
        ),
        (
            Operation::AddContextoidToContext {
                context_id: 100,
                contextoid: datoid(7, 0.25),
            },
            "AddContextoidToContext",
            "7",
            Some(E::AddContextoidError {
                err: "Duplicate contextoid ID".into(),
            }),
        ),
        (
            Operation::UpdateContextoidInContext {
                context_id: 9,
                existing_contextoid: 7,
                new_contextoid: datoid(7, 0.25),
            },
            "UpdateContextoidInContext",
            "9",
            Some(missing_context()),
        ),
        // The message of the next two errors comes from the context crate.
        (
            Operation::UpdateContextoidInContext {
                context_id: 100,
                existing_contextoid: 8,
                new_contextoid: datoid(8, 0.25),
            },
            "UpdateContextoidInContext",
            "100",
            None,
        ),
        (
            Operation::DeleteContextoidFromContext {
                context_id: 100,
                contextoid_id: 8,
            },
            "DeleteContextoidFromContext",
            "100",
            None,
        ),
        (
            Operation::DeleteContextoidFromContext {
                context_id: 9,
                contextoid_id: 7,
            },
            "DeleteContextoidFromContext",
            "9",
            Some(missing_context()),
        ),
    ];

    for (op, name, target, expected) in cases {
        let before = populated_state();
        let result = Interpreter::new().execute(&OpTree::new(op), before.clone());
        assert!(result.error.is_some(), "{name}");
        if expected.is_some() {
            assert_eq!(result.error, expected, "{name}");
        }
        if let Some(after) = &result.value {
            assert_eq!(content(after), content(&before), "{name}");
        }

        assert_eq!(result.logs.len(), 1, "{name}");
        let entry = &result.logs.entries[0];
        assert_eq!(entry.operation_name, name);
        assert_eq!(entry.target_id, target, "{name}");
        assert_eq!(entry.status, OpStatus::Failure, "{name}");
    }
}

/// A frozen context accepts no contextoid. The refusal is logged like every other failure.
#[test]
fn test_adding_to_a_frozen_context_is_logged() {
    let mut state = populated_state();
    state
        .contexts
        .get_mut(&100)
        .expect("context 100 exists")
        .freeze();
    let op = Operation::AddContextoidToContext {
        context_id: 100,
        contextoid: datoid(8, 0.25),
    };

    let result = Interpreter::new().execute(&OpTree::new(op), state);

    assert!(matches!(
        result.error,
        Some(ModelValidationError::AddContextoidError { .. })
    ));
    assert_eq!(result.logs.len(), 1);
    let entry = &result.logs.entries[0];
    assert_eq!(entry.operation_name, "AddContextoidToContext");
    assert_eq!(entry.target_id, "100");
    assert_eq!(entry.status, OpStatus::Failure);
}

/// A sequence runs its children in order, nested sequences included, and stops at the first
/// failure. The log holds the entries up to that failure.
#[test]
fn test_sequence_logs_in_order_and_stops_at_the_first_failure() {
    let create = |id| OpTree::new(Operation::CreateCausaloid(id, causaloid(id, "new")));
    let names = |tree: &OpTree<i32, i32, TestContext, TestNode>| {
        let result = Interpreter::new().execute(tree, populated_state());
        let log: Vec<(String, OpStatus)> = result
            .logs
            .iter()
            .map(|e| (e.target_id.clone(), e.status.clone()))
            .collect();
        (log, result.error)
    };
    let success = |id: &str| (id.to_string(), OpStatus::Success);

    let nested = OpTree::new(Operation::Sequence)
        .add_child(create(3))
        .add_child(create(4));
    let tree = OpTree::new(Operation::Sequence)
        .add_child(create(2))
        .add_child(nested)
        .add_child(create(5));
    let expected = vec![success("2"), success("3"), success("4"), success("5")];
    assert_eq!(names(&tree), (expected, None));

    let tree = OpTree::new(Operation::Sequence)
        .add_child(create(2))
        .add_child(create(1))
        .add_child(create(3));
    let expected = vec![success("2"), ("1".to_string(), OpStatus::Failure)];
    assert_eq!(
        names(&tree),
        (
            expected,
            Some(ModelValidationError::DuplicateCausaloidID { id: 1 })
        )
    );
}
