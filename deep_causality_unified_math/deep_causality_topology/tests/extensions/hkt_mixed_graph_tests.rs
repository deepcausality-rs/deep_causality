/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CoMonad, Functor};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{GraphTopology, MixedGraph, MixedGraphWitness};

fn graph_i32(values: Vec<i32>) -> MixedGraph<i32> {
    let n = values.len();
    let data = CausalTensor::new(values, vec![n]).unwrap();
    MixedGraph::new(n, data, 0).unwrap()
}

#[test]
fn functor_maps_payload_and_preserves_structure() {
    let mut g = graph_i32(vec![1, 2, 3]);
    g.add_arc(0, 1).unwrap();
    g.add_undirected(1, 2).unwrap();

    let mapped = MixedGraphWitness::fmap(g, |x| x * 10);
    assert_eq!(mapped.data().as_slice(), &[10, 20, 30]);
    // Edge structure is carried over unchanged.
    assert_eq!(mapped.num_edges(), 2);
    assert!(mapped.is_adjacent(0, 1));
    assert!(mapped.is_adjacent(1, 2));
}

#[test]
fn extract_returns_focused_payload() {
    let data = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    let g = MixedGraph::new(3, data, 2).unwrap();
    assert_eq!(MixedGraphWitness::extract(&g), 30);
}

#[test]
fn extend_maps_neighborhood_aware_function() {
    // Sum of directed-arc parents' payloads at each focus.
    let mut g = graph_i32(vec![5, 7, 11]);
    g.add_arc(0, 1).unwrap(); // 0 → 1
    g.add_arc(0, 2).unwrap(); // 0 → 2

    let extended = MixedGraphWitness::extend(&g, |w: &MixedGraph<i32>| {
        let v = w.cursor();
        w.parents(v)
            .iter()
            .map(|&p| w.data().as_slice()[p])
            .sum::<i32>()
    });
    // node 0: no parents -> 0; node 1: parent {0}=5; node 2: parent {0}=5
    assert_eq!(extended.data().as_slice(), &[0, 5, 5]);
    assert_eq!(extended.cursor(), 0);
    assert_eq!(extended.num_edges(), 2);
}

#[test]
fn comonad_associativity_law() {
    // extend(extend(w, g), f) == extend(w, |w'| f(&extend(w', g)))
    let mut w = graph_i32(vec![5, 7, 11]);
    w.add_arc(0, 1).unwrap();
    w.add_arc(0, 2).unwrap();

    // g: sum of the focused node's directed-arc parents' payloads.
    let g = |w: &MixedGraph<i32>| {
        let v = w.cursor();
        w.parents(v)
            .iter()
            .map(|&p| w.data().as_slice()[p])
            .sum::<i32>()
    };
    // f: focused payload plus its first child's payload (0 if no child).
    let f = |w: &MixedGraph<i32>| {
        let v = w.cursor();
        let here = w.data().as_slice()[v];
        let child = w.children(v).first().map_or(0, |&c| w.data().as_slice()[c]);
        here + child
    };

    let lhs = MixedGraphWitness::extend(&MixedGraphWitness::extend(&w, g), f);
    let rhs = MixedGraphWitness::extend(&w, |wp: &MixedGraph<i32>| {
        f(&MixedGraphWitness::extend(wp, g))
    });

    assert_eq!(lhs.data().as_slice(), rhs.data().as_slice());
}

#[test]
fn comonad_duplicate_focuses_each_position() {
    // duplicate(w) yields a graph whose payload at p is `w` focused at p.
    let mut w = graph_i32(vec![2, 9, 4]);
    w.add_undirected(0, 1).unwrap();

    let dup: MixedGraph<MixedGraph<i32>> = MixedGraphWitness::duplicate(&w);
    assert_eq!(dup.num_vertices(), 3);
    for p in 0..3 {
        let inner = &dup.data().as_slice()[p];
        // Each inner copy is focused at its own position and carries `w`'s payload.
        assert_eq!(inner.cursor(), p);
        assert_eq!(inner.data().as_slice(), w.data().as_slice());
        // extract on the inner copy returns the payload at p.
        assert_eq!(MixedGraphWitness::extract(inner), w.data().as_slice()[p]);
    }
}

// ---------------------------------------------------------------------------------------------
// The laws at every focus, with arrows that read the neighbourhood
// ---------------------------------------------------------------------------------------------

/// `0 → 1 — 2 ↔ 3`.
fn focused(focus: usize) -> MixedGraph<i32> {
    let data = CausalTensor::new(vec![2, 7, 11, 17], vec![4]).unwrap();
    let mut g = MixedGraph::new(4, data, focus).unwrap();
    g.add_arc(0, 1).unwrap();
    g.add_undirected(1, 2).unwrap();
    g.add_bidirected(2, 3).unwrap();
    g
}

/// The focused payload and a position-weighted sum over the neighbours, so an arrow notices a
/// dropped edge, a moved focus and a reordered payload.
fn weigh(w: &MixedGraph<i32>) -> i32 {
    let here = w.cursor();
    let data = w.data().as_slice();
    let around = w.get_neighbors(here).expect("the focus is a node");
    3 * data[here]
        + around
            .iter()
            .map(|&n| (n as i32 + 1) * data[n])
            .sum::<i32>()
}

fn shift(w: &MixedGraph<i32>) -> i32 {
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
            MixedGraphWitness::extend(&w, MixedGraphWitness::extract),
            w,
            "extend(extract) = id at {focus}"
        );
        let extended = MixedGraphWitness::extend(&w, weigh);
        assert_eq!(MixedGraphWitness::extract(&extended), weigh(&w));
        assert_eq!(
            MixedGraphWitness::extend(&extended, shift),
            MixedGraphWitness::extend(&w, |v| shift(&MixedGraphWitness::extend(v, weigh))),
            "associativity at {focus}"
        );
    }
}

#[test]
fn functor_laws_hold_and_the_structure_is_untouched() {
    for focus in 0..4 {
        let w = focused(focus);
        assert_eq!(
            MixedGraphWitness::fmap(w.clone(), |x| x),
            w,
            "identity at {focus}"
        );
        let two_steps =
            MixedGraphWitness::fmap(MixedGraphWitness::fmap(w.clone(), |x| x + 3), |x| x * 5);
        let one_step = MixedGraphWitness::fmap(w.clone(), |x| (x + 3) * 5);
        assert_eq!(two_steps, one_step, "composition at {focus}");
        assert_eq!(one_step.data().as_slice(), &[25, 50, 70, 100]);
        assert_eq!(one_step.cursor(), focus);
    }
}
