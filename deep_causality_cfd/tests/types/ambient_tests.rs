/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `Ambient` — the per-step environment a marcher reads (viscosity, freestream speed,
//! optional body force) and that coupling stages write into between steps.

use deep_causality_cfd::Ambient;
use deep_causality_physics::BodyForceOneForm;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{ChainComplex, CubicalReggeGeometry, LatticeComplex, Manifold};

#[test]
fn test_new_and_getters() {
    let a = Ambient::<f64>::new(0.01, 2.5, None);
    assert_eq!(*a.nu(), 0.01);
    assert_eq!(*a.freestream(), 2.5);
    assert!(a.body_force().is_none());
}

#[test]
fn test_setters_drive_state_between_steps() {
    let mut a = Ambient::<f64>::new(0.01, 2.5, None);

    a.set_nu(0.02);
    assert_eq!(*a.nu(), 0.02);

    a.set_freestream(3.0);
    assert_eq!(*a.freestream(), 3.0);

    // Clearing an already-empty body force is a no-op that still drives the field.
    a.set_body_force(None);
    assert!(a.body_force().is_none());
}

#[test]
fn test_clone_and_debug() {
    let a = Ambient::<f64>::new(0.05, 1.0, None);
    let cloned = a.clone();
    assert_eq!(*cloned.nu(), 0.05);
    assert_eq!(*cloned.freestream(), 1.0);
    assert!(format!("{a:?}").contains("Ambient"));
}

#[test]
fn test_body_force_is_stored_replaced_and_cleared() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_torus(3);
    let n1 = lattice.num_cells(1);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<2, f64> = CubicalReggeGeometry::unit();
    let manifold = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    let force = |scale: f64| {
        let edges: Vec<f64> = (0..n1).map(|i| scale * i as f64).collect();
        BodyForceOneForm::new(CausalTensor::new(edges, vec![n1]).unwrap(), &manifold).unwrap()
    };
    let last = |a: &Ambient<f64>| a.body_force().map(|f| f.as_tensor().as_slice()[n1 - 1]);

    let mut a = Ambient::new(0.01, 2.5, Some(force(1.0)));
    assert_eq!(last(&a), Some((n1 - 1) as f64));
    a.set_body_force(Some(force(-2.0)));
    assert_eq!(last(&a), Some(-2.0 * (n1 - 1) as f64));
    a.set_body_force(None);
    assert!(a.body_force().is_none());
}
