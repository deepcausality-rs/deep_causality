---
title: Context
description: The explicit hypergraph that a dynamic causal rule reasons against.
sidebar:
  order: 3
---

A `Context` is the explicit environment a [Causaloid](/concepts/causaloid/) reasons against. It is the half of dynamic causality that holds the world while the rules hold the structure.

Concretely, a Context is a typed weighted hypergraph whose nodes are `Contextoid`s. Most production work uses one Context per system, mutated in place across the lifetime of a run.

## The type

The Rust definition lives in [`deep_causality_context/src/types/context_types/context_graph/mod.rs`](https://github.com/deepcausality-rs/deep_causality/blob/main/deep_causality_context/src/types/context_types/context_graph/mod.rs):

```rust
pub struct Context<D, S, T, ST>
where
    D: Datable + Clone,
    S: Spatial + Clone,
    T: Temporal + Clone,
    ST: SpaceTemporal + Clone,
{
    id: ContextId,
    name: String,
    base_context: UltraGraphWeighted<Contextoid<D, S, T, ST>, RelationKind>,
    id_to_index_map: IdMap<ContextoidId, usize>,
    extra_contexts: Option<ExtraContextMap<D, S, T, ST>>,
    extra_context_id: ContextId,
    highest_extra_context_id: ContextId,
    current_data_map: IdMap<usize, usize>,
    previous_data_map: IdMap<usize, usize>,
    current_index_map: IdMap<usize, usize>,
    previous_index_map: IdMap<usize, usize>,
}
```

Four generic parameters keep `Context` polymorphic across data payloads (`D`), spatial geometries (`S`), time scales (`T`), and spacetimes (`ST`). `Context` lives in the separate [`deep_causality_context`](https://github.com/deepcausality-rs/deep_causality/tree/main/deep_causality_context) crate so models without context do not link it. The `BaseContext` alias pins all four parameters to classical Euclidean/Newtonian defaults (`Data<NumericalValue>`, `EuclideanSpace<FloatType>`, `NewtonianTime<FloatType>`, `NewtonianSpacetime<FloatType>`), while `UniformContext` uses the `SpaceKind`, `TimeKind`, and `SpaceTimeKind` enums when geometries vary at runtime.

## Contextoids

A `Contextoid` is the atomic unit of context. It carries an id and a typed payload:

- **`Datoid`**: arbitrary data payload (`Data<T>`) carrying an id and value. The everyday case for tunable thresholds, model parameters, current state snapshots.
- **`Spaceoid`**: a spatial position or region in the chosen space type.
- **`Tempoid`**: a temporal position or interval.
- **`SpaceTempoid`**: a combined spacetime point or extent.
- **`Root`**: the root anchor node of a context graph (`Root::new(id)`).

Contextoids are *not* recursive. A Contextoid cannot contain another Contextoid. The monograph treats this as a deliberate guard against self-referential paradox; the engineering payoff is that walking the graph stays predictable.

## Adding nodes and edges

```rust
use deep_causality_context::{
    BaseContext, Context, Contextoid, ContextoidType, ContextuableGraph, Data,
    NewtonianTime, RelationKind, TimeScale,
};

let mut ctx: BaseContext = Context::with_capacity(1, "trading", 64);

let threshold = Contextoid::new(
    10,
    ContextoidType::Datoid(Data::new(10, 1_500.0)),
);
let now = Contextoid::new(
    20,
    ContextoidType::Tempoid(NewtonianTime::new(20, TimeScale::Second, 0.0)),
);

let i_thresh = ctx.add_node(threshold)?;
let i_now = ctx.add_node(now)?;
ctx.add_edge(i_thresh, i_now, RelationKind::Temporal)?;
```

Nodes are addressed by id (`ContextoidId` / `u64`) at the public surface; the library maintains a private id→index map so queries stay O(1) regardless of insertion order. Edges carry a `RelationKind` weight (`Datial`, `Temporal`, `Spatial`, or `SpaceTemporal`), classifying the kind of link between two nodes.

## Mutating in place

This is what makes the model dynamic.

```rust
let updated = Contextoid::new(
    10,
    ContextoidType::Datoid(Data::new(10, 3_000.0)),
);
ctx.update_node(10, updated)?;
```

The Causaloids that read from this Context do not need to be rebuilt. They evaluate against whatever the Context currently holds. The `previous_data_map` field on `Context` preserves a one-step history, so a rule can compare *now* against *just-before-now* when the change itself is the relevant signal.

## Adjusting nodes in place

Mutation by full replacement is the coarse case. Production systems often need something finer: the Context graph is structurally fixed, but the incoming sensor data is irregular. A feed drops packets. A reading drifts. A reading arrives but is known to be biased. You want to correct what is already in the node rather than rebuild the node.

The [`Adjustable`](https://github.com/deepcausality-rs/deep_causality/blob/main/deep_causality_context/src/traits/adjustable/mod.rs) trait is the seam for that. Each Contextoid payload that admits correction implements two methods:

- `update`: replace the stored value outright with a value supplied from an `ArrayGrid`. The default implementation under [`context_node_types`](https://github.com/deepcausality-rs/deep_causality/tree/main/deep_causality_context/src/types/context_node_types) sanity-checks the incoming value and rejects it if it is the type's default (a zero sentinel), preventing accidental wipes. Use this when you have detected the stored value is invalid and you want to overwrite it.
- `adjust`: apply a correction relative to the stored value. The default implementation adds a delta from the supplied `ArrayGrid` and rejects the result if it would go negative. Use this when the stored value is approximately right but a drift has been observed and needs correcting.

Both methods are const-generic over the grid dimensions (`WIDTH`, `HEIGHT`, `DEPTH`, `TIME`), so the correction data can be 1D for a scalar, 2D for a spatial frame, 3D for a volumetric field, or 4D for a spacetime patch. The trait default does nothing, so a node type that should never be touched at runtime is correct by default.

A companion trait, [`UncertainAdjustable`](https://github.com/deepcausality-rs/deep_causality/blob/main/deep_causality_context/src/traits/adjustable/mod.rs), covers nodes whose payload is an `Uncertain<R>` rather than a fixed value. It takes a typed `Data` argument instead of an `ArrayGrid` and is the right hook when the correction itself carries uncertainty.

The split between *update* and *adjust* is deliberate. Replacement is destructive and asymmetric. Adjustment is incremental and preserves whatever calibration was already in the node. Mixing them at the same call site would obscure intent, so the trait surfaces them as two separate methods and lets the caller pick by name.

## Counterfactuals via extra contexts

The `extra_contexts` field carries parallel hypothetical contexts managed through the `ExtendableContextuableGraph` trait. Create an extra context with `extra_ctx_add_new` (pass `true` to make it the active extra context), populate it with counterfactual nodes and edges, and switch or unset it with `extra_ctx_set_current_id` / `extra_ctx_unset_current_id`:

```rust
use deep_causality_context::{
    Contextoid, ContextoidType, Data, ExtendableContextuableGraph,
};

let alt_id = ctx.extra_ctx_add_new("counterfactual", 8, true);
ctx.extra_ctx_add_node(Contextoid::new(
    10,
    ContextoidType::Datoid(Data::new(10, 3_000.0)),
))?;
// Switch back to the base context when done:
ctx.extra_ctx_unset_current_id()?;
```

Nothing on the primary `base_context` graph is disturbed. The library treats counterfactual context branches as a configuration of the same `Context` container rather than as a separate engine.

## When to add to the Context

A value belongs in the Context when one of these is true:

- The value changes during a run, and the rules need to see the change.
- The value is set externally and tunable by an operator.
- The value is something a counterfactual run might want to replace.
- The value is a shared piece of state that more than one Causaloid reads from.

Values that fail every test stay in the closure. The Context is the structured shared state for a causal model and is designed to be accessed from multiple Causaloids. It is also a foundational pillar of dynamic causality.

## Where to look next

[Causaloid](/concepts/causaloid/) is the rule that reads the Context. [Effect Propagation Process](/concepts/effect-propagation-process/) is what the rule produces. [Effect Ethos](/concepts/effect-ethos/) is what verifies the rule's output before it commits.
