/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CoMonad, Functor};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::utils_tests::create_triangle_complex;
use deep_causality_topology::{Topology, TopologyWitness};
use std::sync::Arc;

#[test]
fn test_topology_functor() {
    let complex = Arc::new(create_triangle_complex());
    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let topology = Topology::new(Arc::clone(&complex), 1, data, 2).unwrap();

    let mapped = TopologyWitness::<f64>::fmap(topology, |x| x * 10.0);

    assert_eq!(mapped.data().as_slice(), &[10.0, 20.0, 30.0]);
    assert!(Arc::ptr_eq(mapped.complex(), &complex));
    assert_eq!(mapped.grade(), 1);
    assert_eq!(mapped.cursor(), 2);
}

#[test]
fn test_topology_extract() {
    let complex = Arc::new(create_triangle_complex());
    let data = CausalTensor::new(vec![10.0, 20.0, 30.0], vec![3]).unwrap();
    let topology = Topology::new(complex, 0, data, 2).unwrap(); // Cursor at 2

    let val = TopologyWitness::<f64>::extract(&topology);
    assert_eq!(val, 30.0);
}

#[test]
fn test_topology_extend() {
    let complex = Arc::new(create_triangle_complex());
    let data = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let topology = Topology::new(Arc::clone(&complex), 1, data, 0).unwrap();

    // Extend: Value + Cursor
    let extended = TopologyWitness::<f64>::extend(&topology, |w: &Topology<f64, f64>| {
        let val = TopologyWitness::<f64>::extract(w);
        val + (w.cursor() as f64)
    });

    assert_eq!(extended.data().as_slice(), &[1.0, 2.0, 3.0]);
    assert!(Arc::ptr_eq(extended.complex(), &complex));
    assert_eq!(extended.grade(), 1);
}

#[test]
fn comonad_right_identity_holds_for_nonzero_focus() {
    // extract(extend(w, f)) == f(w) must hold when the focus is not vertex 0.
    let complex = Arc::new(create_triangle_complex());
    let data = CausalTensor::new(vec![3.0, 4.0, 5.0], vec![3]).unwrap();
    let topology = Topology::new(complex, 0, data, 2).unwrap();
    let f = |w: &Topology<f64, f64>| w.data().as_slice()[w.cursor()] + 100.0;
    let extended = TopologyWitness::<f64>::extend(&topology, f);
    assert_eq!(extended.cursor(), 2);
    assert_eq!(TopologyWitness::<f64>::extract(&extended), 105.0);
}

#[test]
fn comonad_associativity_law() {
    // extend(extend(w, g), f) == extend(w, |w'| f(&extend(w', g)))
    let complex = Arc::new(create_triangle_complex());
    let data = CausalTensor::new(vec![5.0, 7.0, 11.0], vec![3]).unwrap();
    let w = Topology::new(complex, 0, data, 1).unwrap();
    let g = |w: &Topology<f64, f64>| w.data().as_slice()[w.cursor()] + 1.0;
    let f = |w: &Topology<f64, f64>| w.data().as_slice()[w.cursor()] * 10.0;

    let lhs = TopologyWitness::<f64>::extend(&TopologyWitness::<f64>::extend(&w, g), f);
    let rhs = TopologyWitness::<f64>::extend(&w, |wp: &Topology<f64, f64>| {
        f(&TopologyWitness::<f64>::extend(wp, g))
    });

    assert_eq!(lhs.data().as_slice(), rhs.data().as_slice());
}

/// extend(w, extract) == w, at every focus.
#[test]
fn comonad_left_identity_law() {
    let complex = Arc::new(create_triangle_complex());
    for cursor in 0..3 {
        let data = CausalTensor::new(vec![3.0, 4.0, 5.0], vec![3]).unwrap();
        let w = Topology::new(Arc::clone(&complex), 0, data, cursor).unwrap();
        let out = TopologyWitness::<f64>::extend(&w, TopologyWitness::<f64>::extract);
        assert_eq!(out.data(), w.data());
        assert_eq!(out.cursor(), cursor);
    }
}
