/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CoMonad, Functor};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{PointCloud, PointCloudWitness};

#[test]
fn test_point_cloud_functor() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    // Map: x -> x * 10
    // We use PointCloudWitness::<f64> because coordinates are f64
    let mapped_pc = PointCloudWitness::<f64>::fmap(pc, |x| x * 10.0);

    assert_eq!(mapped_pc.metadata().as_slice(), &[10.0, 20.0]);
    assert_eq!(mapped_pc.len(), 2);
}

/// Three points with distinct metadata and the focus on the second one.
fn focused_cloud() -> PointCloud<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.5, 1.0, 1.5, 2.0, 2.5], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![5.0, 7.0, 11.0], vec![3]).unwrap();
    PointCloud::new(points, metadata, 1).unwrap()
}

#[test]
fn functor_laws_hold_and_the_points_and_focus_stay() {
    let identity = PointCloudWitness::<f64>::fmap(focused_cloud(), |x| x);
    assert_eq!(identity, focused_cloud());

    let f = |x: f64| x + 1.0;
    let g = |x: f64| x * 3.0;
    let composed = PointCloudWitness::<f64>::fmap(focused_cloud(), |x| g(f(x)));
    let chained =
        PointCloudWitness::<f64>::fmap(PointCloudWitness::<f64>::fmap(focused_cloud(), f), g);
    assert_eq!(composed, chained);
    assert_eq!(composed.metadata().as_slice(), &[18.0, 24.0, 36.0]);
}

#[test]
fn comonad_left_identity_holds() {
    // extend(w, extract) == w
    let w = focused_cloud();
    let extended = PointCloudWitness::<f64>::extend(&w, PointCloudWitness::<f64>::extract);
    assert_eq!(extended, w);
}

#[test]
fn extend_shows_the_whole_cloud_to_the_closure() {
    // Each view carries every point and every metadata item, with only the focus moved.
    let w = focused_cloud();
    let sums = PointCloudWitness::<f64>::extend(&w, |v: &PointCloud<f64, f64>| {
        assert_eq!(v.points(), w.points());
        let total: f64 = v.metadata().as_slice().iter().sum();
        total - PointCloudWitness::<f64>::extract(v)
    });
    assert_eq!(sums.metadata().as_slice(), &[18.0, 16.0, 12.0]);
}

#[test]
fn test_point_cloud_extract() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![10.0, 20.0], vec![2]).unwrap();
    let pc = PointCloud::new(points, metadata, 1).unwrap(); // Cursor at 1

    let val = PointCloudWitness::<f64>::extract(&pc);
    assert_eq!(val, 20.0);
}

#[test]
fn test_point_cloud_extend() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0, 2.0, 2.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    // Extend: sum of metadata + cursor index
    let extended_pc = PointCloudWitness::<f64>::extend(&pc, |w: &PointCloud<f64, f64>| {
        let val = PointCloudWitness::<f64>::extract(w);
        val + (w.cursor() as f64)
    });

    // Index 0: val 1 + 0 = 1
    // Index 1: val 2 + 1 = 3
    // Index 2: val 3 + 2 = 5
    assert_eq!(extended_pc.metadata().as_slice(), &[1.0, 3.0, 5.0]);
}

#[test]
fn comonad_right_identity_holds_for_nonzero_focus() {
    // extract(extend(w, f)) == f(w) must hold when the focus is not index 0.
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0, 2.0, 2.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![3.0, 4.0, 5.0], vec![3]).unwrap();
    let pc = PointCloud::new(points, metadata, 2).unwrap();
    let f = |w: &PointCloud<f64, f64>| w.metadata().as_slice()[w.cursor()] + 100.0;
    let extended = PointCloudWitness::<f64>::extend(&pc, f);
    assert_eq!(extended.cursor(), 2);
    assert_eq!(PointCloudWitness::<f64>::extract(&extended), 105.0);
}

#[test]
fn comonad_associativity_law() {
    // extend(extend(w, g), f) == extend(w, |w'| f(&extend(w', g)))
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0, 2.0, 2.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![5.0, 7.0, 11.0], vec![3]).unwrap();
    let w = PointCloud::new(points, metadata, 1).unwrap();
    let g = |w: &PointCloud<f64, f64>| w.metadata().as_slice()[w.cursor()] + 1.0;
    let f = |w: &PointCloud<f64, f64>| w.metadata().as_slice()[w.cursor()] * 10.0;

    let lhs = PointCloudWitness::<f64>::extend(&PointCloudWitness::<f64>::extend(&w, g), f);
    let rhs = PointCloudWitness::<f64>::extend(&w, |wp: &PointCloud<f64, f64>| {
        f(&PointCloudWitness::<f64>::extend(wp, g))
    });

    assert_eq!(lhs, rhs);
    assert_eq!(lhs.metadata().as_slice(), &[60.0, 80.0, 120.0]);
}
