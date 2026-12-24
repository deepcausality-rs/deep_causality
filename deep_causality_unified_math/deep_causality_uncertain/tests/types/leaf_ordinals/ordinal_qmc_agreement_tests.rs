/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The two pre-passes agree about which leaves draw.
//!
//! `LeafOrdinals` assigns a Monte-Carlo address and `QmcSampler` assigns a Sobol dimension, by the
//! same rule over the same traversal. Nothing forces them to stay in step, so this measures it: a
//! leaf counted by one and not the other would mean one sampler drawing where the other does not.

use deep_causality_uncertain::{LeafOrdinals, QmcSampler, Uncertain, UncertainBool};

const SEED: u64 = 0x5EED_2026;

fn two_leaf_graph() -> Uncertain<f64> {
    Uncertain::<f64>::normal(10.0, 1.0) + Uncertain::<f64>::uniform(0.0, 1.0)
}

#[test]
fn both_pre_passes_count_the_same_drawing_leaves() {
    for (name, graph) in [
        ("two leaves", two_leaf_graph()),
        ("one leaf", Uncertain::<f64>::normal(0.0, 1.0)),
        (
            "three leaves",
            Uncertain::<f64>::normal(0.0, 1.0)
                + Uncertain::<f64>::uniform(0.0, 1.0)
                + Uncertain::<f64>::normal(5.0, 2.0),
        ),
        (
            "a point leaf among them",
            Uncertain::<f64>::normal(0.0, 1.0) + Uncertain::<f64>::point(3.0),
        ),
    ] {
        let ordinals = LeafOrdinals::new(&graph);
        let qmc = QmcSampler::new(&graph, Some(SEED)).unwrap();

        assert_eq!(
            ordinals.len(),
            qmc.dimension(),
            "{name}: the ordinal pre-pass and the Sobol pre-pass disagree on how many leaves draw"
        );
    }
}

#[test]
fn both_pre_passes_count_the_leaves_of_a_boolean_graph() {
    let x = Uncertain::<f64>::normal(0.0, 1.0);
    let y = Uncertain::<f64>::uniform(0.0, 1.0);
    let coin = UncertainBool::<f64>::bernoulli(0.5);
    let graph = (x.greater_than(0.0) & coin.clone()) | !(x.lt_uncertain(&y) ^ coin);

    assert_eq!(LeafOrdinals::for_bool(&graph).len(), 3);
    let qmc = QmcSampler::for_bool(&graph, Some(SEED)).unwrap();
    assert_eq!(qmc.dimension(), 3);
}

#[test]
fn a_shared_leaf_counts_once_in_both() {
    let x = Uncertain::<f64>::normal(10.0, 1.0);
    let doubled = x.clone() + x;

    let ordinals = LeafOrdinals::new(&doubled);
    let qmc = QmcSampler::new(&doubled, Some(SEED)).unwrap();

    assert_eq!(ordinals.len(), 1);
    assert_eq!(qmc.dimension(), 1);
}
