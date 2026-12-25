/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CoMonad, Functor};
use deep_causality_linear::CsrMatrix;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{GraphTopology, Hypergraph, HypergraphTopology, HypergraphWitness};

#[test]
fn test_hypergraph_functor() {
    // 3 nodes, 2 hyperedges
    // H1: {0, 1}, H2: {1, 2}
    let incidence =
        CsrMatrix::from_triplets(3, 2, &[(0, 0, 1), (1, 0, 1), (1, 1, 1), (2, 1, 1)]).unwrap();
    let data = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let hypergraph = Hypergraph::new(incidence, data, 0).unwrap();

    let mapped = HypergraphWitness::fmap(hypergraph, |x| x * 10);

    assert_eq!(mapped.data().as_slice(), &[10, 20, 30]);
}

#[test]
fn test_hypergraph_extract() {
    let incidence = CsrMatrix::from_triplets(2, 1, &[(0, 0, 1), (1, 0, 1)]).unwrap();
    let data = CausalTensor::new(vec![100, 200], vec![2]).unwrap();
    let hypergraph = Hypergraph::new(incidence, data, 1).unwrap(); // Cursor at 1

    let val = HypergraphWitness::extract(&hypergraph);
    assert_eq!(val, 200);
}

#[test]
fn test_hypergraph_extend() {
    // 3 nodes, 2 hyperedges {0, 1} and {1}
    let incidence = CsrMatrix::from_triplets(3, 2, &[(0, 0, 1), (1, 0, 1), (1, 1, 1)]).unwrap();
    let data = CausalTensor::new(vec![1, 1, 1], vec![3]).unwrap();
    let hypergraph = Hypergraph::new(incidence, data, 0).unwrap();

    // Extend: Count how many hyperedges the current node belongs to
    // (This is a structural property, not dependent on data values, but shows access to structure)
    let extended = HypergraphWitness::extend(&hypergraph, |w: &Hypergraph<i32>| {
        let current_node = w.cursor();
        w.hyperedges_on_node(current_node).unwrap().len() as i32
    });

    // Node 1 is in both hyperedges, node 2 in neither.
    assert_eq!(extended.data().as_slice(), &[1, 2, 0]);
}

// ---------------------------------------------------------------------------------------------
// The laws at every focus, with arrows that read the neighbourhood
// ---------------------------------------------------------------------------------------------

/// Hyperedges {0, 1, 2} and {2, 3}.
fn focused(focus: usize) -> Hypergraph<i32> {
    let members = [(0, 0, 1), (1, 0, 1), (2, 0, 1), (2, 1, 1), (3, 1, 1)];
    let incidence = CsrMatrix::from_triplets(4, 2, &members).unwrap();
    let data = CausalTensor::new(vec![2, 7, 11, 17], vec![4]).unwrap();
    Hypergraph::new(incidence, data, focus).unwrap()
}

/// The focused payload and a position-weighted sum over the neighbours, so an arrow notices a
/// dropped edge, a moved focus and a reordered payload.
fn weigh(w: &Hypergraph<i32>) -> i32 {
    let here = w.cursor();
    let data = w.data().as_slice();
    let around = w.get_neighbors(here).expect("the focus is a node");
    3 * data[here]
        + around
            .iter()
            .map(|&n| (n as i32 + 1) * data[n])
            .sum::<i32>()
}

fn shift(w: &Hypergraph<i32>) -> i32 {
    let here = w.cursor();
    let data = w.data().as_slice();
    let around = w.get_neighbors(here).expect("the focus is a node");
    data[here] - 7 * around.iter().map(|&n| data[n]).sum::<i32>() + here as i32
}

#[test]
fn comonad_laws_hold_at_every_focus() {
    for focus in 0..4 {
        let w = focused(focus);
        assert_eq!(
            HypergraphWitness::extend(&w, HypergraphWitness::extract),
            w,
            "extend(extract) = id at {focus}"
        );
        let extended = HypergraphWitness::extend(&w, weigh);
        assert_eq!(HypergraphWitness::extract(&extended), weigh(&w));
        assert_eq!(
            HypergraphWitness::extend(&extended, shift),
            HypergraphWitness::extend(&w, |v| shift(&HypergraphWitness::extend(v, weigh))),
            "associativity at {focus}"
        );
    }
}

#[test]
fn functor_laws_hold_and_the_structure_is_untouched() {
    for focus in 0..4 {
        let w = focused(focus);
        assert_eq!(
            HypergraphWitness::fmap(w.clone(), |x| x),
            w,
            "identity at {focus}"
        );
        let two_steps =
            HypergraphWitness::fmap(HypergraphWitness::fmap(w.clone(), |x| x + 3), |x| x * 5);
        let one_step = HypergraphWitness::fmap(w.clone(), |x| (x + 3) * 5);
        assert_eq!(two_steps, one_step, "composition at {focus}");
        assert_eq!(one_step.data().as_slice(), &[25, 50, 70, 100]);
        assert_eq!(one_step.cursor(), focus);
    }
}
