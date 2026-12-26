/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! An evolved model and its causaloids share one context: the evolved one.

use deep_causality::{
    AggregateLogic, CausableGraph, CausalityError, Causaloid, CausaloidGraph, LambdaEdges, Model,
    MonadicCausable, MonadicCausableGraphReasoning, OpTree, Operation, PropagatingEffect,
    PropagatingProcess,
};
use deep_causality_context::{
    BaseContext, BaseContextoid, ContextoidType, ContextuableGraph, Data,
};
use deep_causality_core::CausalEffect;
use std::sync::{Arc, RwLock};
use ultragraph::GraphView;

type Ctx = Arc<RwLock<BaseContext>>;
type TestCausaloid = Causaloid<f64, f64, (), Ctx>;
type TestModel = Model<f64, f64, BaseContext>;
type TestOperation = Operation<f64, f64, BaseContext, BaseContextoid>;

const DATA_ID: u64 = 7;

/// Adds the data of contextoid 7 to the input.
fn add_data(
    input: CausalEffect<f64>,
    _state: (),
    ctx: Option<Ctx>,
) -> PropagatingProcess<f64, (), Ctx> {
    let sum = ctx
        .as_ref()
        .and_then(|c| c.read().ok()?.get_data_by_id(DATA_ID))
        .zip(input.into_value())
        .map(|(data, value)| CausalEffect::value(value + data))
        .ok_or_else(|| CausalityError::Custom("no data"));
    PropagatingProcess::new(sum, (), ctx, Default::default())
}

fn datoid(data: f64) -> BaseContextoid {
    BaseContextoid::new(DATA_ID, ContextoidType::Datoid(Data::new(DATA_ID, data)))
}

/// Context `id` whose contextoid 7 holds `data`.
fn context(id: u64, data: f64) -> Ctx {
    let mut context = BaseContext::with_capacity(id, "base", 4);
    context.add_node(datoid(data)).expect("7 is new");
    Arc::new(RwLock::new(context))
}

fn reader(id: u64, ctx: &Ctx) -> TestCausaloid {
    Causaloid::new_with_context(id, add_data, ctx.clone(), "reader")
}

fn model(causaloid: TestCausaloid, ctx: &Ctx) -> TestModel {
    Model::new(1, "a", "d", None, Arc::new(causaloid), Some(ctx.clone()))
}

/// Sets the data of contextoid 7 in context 100.
fn set_data(data: f64) -> TestOperation {
    Operation::UpdateContextoidInContext {
        context_id: 100,
        existing_contextoid: DATA_ID,
        new_contextoid: datoid(data),
    }
}

fn evolve(model: &TestModel, op: TestOperation) -> TestModel {
    model.evolve(&OpTree::new(op)).expect("the model evolves").0
}

/// The value for the input 1.
fn eval(causaloid: &TestCausaloid) -> Option<f64> {
    causaloid
        .evaluate(&PropagatingEffect::from_value(1.0))
        .value_cloned()
}

fn holds(causaloid: &TestCausaloid, ctx: &Ctx) -> bool {
    causaloid.context().is_some_and(|c| Arc::ptr_eq(c, ctx))
}

#[test]
fn test_singleton_reads_the_evolved_context() {
    let old = context(100, 0.5);
    let original = model(reader(1, &old), &old);

    let evolved = evolve(&original, set_data(2.0));

    assert_eq!(eval(evolved.causaloid()), Some(3.0));
    let new = evolved.context().expect("the model keeps a context");
    assert!(holds(evolved.causaloid(), new));

    // A later write to the context of the evolved model reaches its causaloid only.
    new.write()
        .expect("the lock is sound")
        .update_node(DATA_ID, datoid(4.0))
        .expect("7 exists");
    assert_eq!(eval(evolved.causaloid()), Some(5.0));

    assert_eq!(eval(original.causaloid()), Some(1.5));
    assert!(holds(original.causaloid(), &old));
}

#[test]
fn test_replacement_causaloid_reads_the_evolved_context() {
    let old = context(100, 0.5);
    let original = model(
        Causaloid::new(1, PropagatingEffect::from_value, "identity"),
        &old,
    );

    let ops = vec![
        OpTree::new(Operation::UpdateCausaloid(1, reader(1, &old))),
        OpTree::new(set_data(2.0)),
    ];
    let tree = OpTree::with_children(Operation::Sequence, ops);
    let (evolved, _) = original.evolve(&tree).expect("the model evolves");

    assert_eq!(eval(evolved.causaloid()), Some(3.0));
}

/// A collection inside a collection. Causaloid 4 reads a context of its own, and keeps it although
/// that context has the ID of the model's.
#[test]
fn test_nested_collections_read_the_evolved_context() {
    let old = context(100, 0.5);
    let other = context(100, 8.0);
    let inner = Causaloid::from_causal_collection_with_context(
        2,
        Arc::new(vec![reader(3, &old), reader(4, &other)]),
        old.clone(),
        "inner",
        AggregateLogic::Some(1),
        0.25,
    );
    let outer = Causaloid::from_causal_collection(
        1,
        Arc::new(vec![inner, reader(5, &old)]),
        "outer",
        AggregateLogic::Any,
        0.75,
    );

    let evolved = evolve(&model(outer, &old), set_data(2.0));

    let new = evolved.context().expect("the model keeps a context");
    let outer = evolved.causaloid();
    assert_eq!(outer.id(), 1);
    assert_eq!(outer.description(), "outer");
    assert!(outer.context().is_none());
    assert_eq!(outer.coll_aggregate_logic(), Some(&AggregateLogic::Any));
    assert_eq!(outer.coll_threshold_value(), Some(&0.75));

    let items = outer.causal_collection().expect("a collection");
    assert_eq!(items.iter().map(|c| c.id()).collect::<Vec<_>>(), [2, 5]);
    assert_eq!(eval(&items[1]), Some(3.0));

    let inner = &items[0];
    assert!(holds(inner, new));
    let items = inner.causal_collection().expect("a collection");
    assert_eq!(items.iter().map(|c| c.id()).collect::<Vec<_>>(), [3, 4]);
    assert_eq!(eval(&items[0]), Some(3.0));
    assert_eq!(eval(&items[1]), Some(9.0));
    assert!(holds(&items[1], &other));
}

/// A graph 0 -> 2 -> 3 whose node 1 is removed. Node 3 is a collection. A freeze moves 2 and 3 to
/// 1 and 2.
fn graph(ctx: &Ctx) -> CausaloidGraph<TestCausaloid> {
    let mut graph = CausaloidGraph::new(9);
    let root = graph.add_root_causaloid(reader(10, ctx)).expect("a node");
    let removed = graph.add_causaloid(reader(11, ctx)).expect("a node");
    let middle = graph.add_causaloid(reader(12, ctx)).expect("a node");
    let coll = Causaloid::from_causal_collection(
        13,
        Arc::new(vec![reader(14, ctx)]),
        "leaf",
        AggregateLogic::All,
        0.5,
    );
    let leaf = graph.add_causaloid(coll).expect("a node");
    graph.remove_causaloid(removed).expect("node 1 exists");
    graph
        .add_edg_with_weight(root, middle, 21)
        .expect("an edge");
    graph
        .add_edg_with_weight(middle, leaf, 22)
        .expect("an edge");
    graph
}

#[test]
fn test_nested_graph_reads_the_evolved_context() {
    for frozen in [true, false] {
        let old = context(100, 0.5);
        let mut graph = graph(&old);
        if frozen {
            graph.freeze();
        }
        let (middle, leaf) = if frozen { (1, 2) } else { (2, 3) };
        let lambdas = Arc::new(LambdaEdges::new().with_lambda(0, middle, |v| v));
        let root = Causaloid::from_causal_graph_with_lambda_edges(
            1,
            "graph",
            Arc::new(graph),
            lambdas.clone(),
        );

        let evolved = evolve(&model(root, &old), set_data(2.0));

        let kept = evolved.causaloid().graph_lambda_edges();
        assert!(kept.is_some_and(|l| Arc::ptr_eq(l, &lambdas)));

        let graph = evolved.causaloid().causal_graph().expect("a graph");
        assert_eq!(graph.is_frozen(), frozen);
        assert_eq!(graph.get_root_index(), Some(0));
        assert_eq!(graph.number_nodes(), 3);
        assert_eq!(graph.contains_causaloid(1), frozen);
        assert_eq!(graph.number_edges(), 2);
        assert_eq!(graph.get_graph().get_edges(0), Some(vec![(middle, &21)]));
        assert_eq!(graph.get_graph().get_edges(middle), Some(vec![(leaf, &22)]));

        let node = |index| graph.get_causaloid(index).expect("a node");
        assert_eq!([0, middle, leaf].map(|i| node(i).id()), [10, 12, 13]);
        assert_eq!(eval(node(0)), Some(3.0));
        assert_eq!(eval(node(middle)), Some(3.0));
        let items = node(leaf).causal_collection().expect("a collection");
        assert_eq!(eval(&items[0]), Some(3.0));

        if frozen {
            // 1 + 2 at node 0, and 2 more at the middle node.
            let path = graph.evaluate_shortest_path_between_causes(
                0,
                middle,
                &PropagatingEffect::from_value(1.0),
            );
            assert_eq!(path.value_cloned(), Some(5.0));
        }
    }
}

/// Without a context a context-aware causaloid has nothing to read.
#[test]
fn test_deleted_context_is_an_evaluation_error() {
    let old = context(100, 0.5);
    let original = model(reader(1, &old), &old);

    let evolved = evolve(&original, Operation::DeleteContext(100));

    assert!(evolved.context().is_none());
    assert!(evolved.causaloid().context().is_none());
    let effect = evolved
        .causaloid()
        .evaluate(&PropagatingEffect::from_value(1.0));
    assert_eq!(effect.error(), Some(&CausalityError::MissingContext()));
}

/// A model without a context leaves the context of its causaloid alone.
#[test]
fn test_model_without_context_keeps_the_context_of_its_causaloid() {
    let own = context(100, 0.5);
    let original = Model::new(1, "a", "d", None, Arc::new(reader(1, &own)), None);

    let evolved = evolve(&original, Operation::NoOp);

    assert!(evolved.context().is_none());
    assert!(holds(evolved.causaloid(), &own));
    assert_eq!(eval(evolved.causaloid()), Some(1.5));
}
