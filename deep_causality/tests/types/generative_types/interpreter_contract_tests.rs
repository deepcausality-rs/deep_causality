/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality::{
    CausalSystemState, Causaloid, Interpreter, ModelValidationError, OpStatus, OpTree, Operation,
    PropagatingEffect,
};
use deep_causality_context::{
    BaseContext, BaseContextoid, ContextoidType, ContextuableGraph, Data,
};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

type TestContext = BaseContext;
type TestNode = BaseContextoid;
type TestState = CausalSystemState<i32, i32, TestContext>;

type TestOperation = Operation<i32, i32, TestContext, TestNode>;

/// What a state holds: the description of each causaloid, and for each context its name, its
/// number of contextoids and the data of contextoids 7 and 8.
type Content = (
    BTreeMap<u64, String>,
    BTreeMap<u64, (String, usize, [Option<f64>; 2])>,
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
                [7, 8].map(|contextoid| c.get_data_by_id(contextoid)),
            );
            (*id, row)
        })
        .collect();
    (causaloids, contexts)
}

fn causaloid(id: u64, description: &str) -> Causaloid<i32, i32, (), Arc<RwLock<TestContext>>> {
    Causaloid::new(id, |_| PropagatingEffect::from_value(1), description)
}

fn datoid(id: u64, data: f64) -> TestNode {
    TestNode::new(id, ContextoidType::Datoid(Data::new(id, data)))
}

/// Causaloid 1 and context 100 with contextoid 7 holding 0.5.
fn populated_state() -> TestState {
    let mut state = TestState::new();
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
    let full = || base("base", 1, [Some(0.5), None]);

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
                BTreeMap::from([full(), (200, ("second".to_string(), 0, [None, None]))]),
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
                BTreeMap::from([
                    full(),
                    (200, ("ExtraContext_200".to_string(), 0, [None, None])),
                ]),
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
                BTreeMap::from([base("renamed", 1, [Some(0.5), None])]),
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
                BTreeMap::from([base("base", 2, [Some(0.5), Some(0.25)])]),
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
                BTreeMap::from([base("base", 1, [Some(0.75), None])]),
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
                BTreeMap::from([base("base", 0, [None, None])]),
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

    let cases: Vec<(TestOperation, &str, &str, ModelValidationError)> = vec![
        (
            Operation::CreateCausaloid(1, causaloid(1, "again")),
            "CreateCausaloid",
            "1",
            E::DuplicateCausaloidID { id: 1 },
        ),
        (
            Operation::UpdateCausaloid(9, causaloid(9, "none")),
            "UpdateCausaloid",
            "9",
            E::UpdateNodeError {
                err: "Causaloid with ID 9 not found".into(),
            },
        ),
        (
            Operation::DeleteCausaloid(9),
            "DeleteCausaloid",
            "9",
            E::RemoveNodeError {
                err: "Causaloid with ID 9 not found.".into(),
            },
        ),
        (
            Operation::CreateContext {
                id: 100,
                name: "again".into(),
                capacity: 4,
            },
            "CreateContext",
            "100",
            E::DuplicateContextId { id: 100 },
        ),
        (
            Operation::CreateExtraContext {
                context_id: 9,
                extra_context_id: 200,
                capacity: 4,
            },
            "CreateExtraContext",
            "9",
            missing_context(),
        ),
        (
            Operation::CreateExtraContext {
                context_id: 100,
                extra_context_id: 100,
                capacity: 4,
            },
            "CreateExtraContext",
            "100",
            E::DuplicateContextId { id: 100 },
        ),
        (
            Operation::UpdateContext {
                id: 9,
                new_name: Some("none".into()),
            },
            "UpdateContext",
            "9",
            missing_context(),
        ),
        (
            Operation::DeleteContext(9),
            "DeleteContext",
            "9",
            missing_context(),
        ),
        (
            Operation::AddContextoidToContext {
                context_id: 9,
                contextoid: datoid(8, 0.25),
            },
            "AddContextoidToContext",
            "9",
            missing_context(),
        ),
        (
            Operation::AddContextoidToContext {
                context_id: 100,
                contextoid: datoid(7, 0.25),
            },
            "AddContextoidToContext",
            "7",
            E::AddContextoidError {
                err: "Duplicate contextoid ID".into(),
            },
        ),
        (
            Operation::UpdateContextoidInContext {
                context_id: 9,
                existing_contextoid: 7,
                new_contextoid: datoid(7, 0.25),
            },
            "UpdateContextoidInContext",
            "9",
            missing_context(),
        ),
        (
            Operation::UpdateContextoidInContext {
                context_id: 100,
                existing_contextoid: 8,
                new_contextoid: datoid(8, 0.25),
            },
            "UpdateContextoidInContext",
            "100",
            E::UpdateNodeError { err: "ContextIndexError: Cannot update node. Contextoid with ID 8 not found in context"
                    .into() },
        ),
        (
            Operation::DeleteContextoidFromContext {
                context_id: 100,
                contextoid_id: 8,
            },
            "DeleteContextoidFromContext",
            "100",
            E::RemoveNodeError { err: "ContextIndexError: Cannot remove node. Contextoid with ID 8 not found in context"
                    .into() },
        ),
        (
            Operation::DeleteContextoidFromContext {
                context_id: 9,
                contextoid_id: 7,
            },
            "DeleteContextoidFromContext",
            "9",
            missing_context(),
        ),
    ];

    for (op, name, target, expected) in cases {
        let before = populated_state();
        let result = Interpreter::new().execute(&OpTree::new(op), before.clone());
        assert_eq!(result.error, Some(expected), "{name}");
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
