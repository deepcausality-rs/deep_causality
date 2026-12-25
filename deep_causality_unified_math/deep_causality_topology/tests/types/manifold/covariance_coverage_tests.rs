/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the under-sampled error path of the Manifold covariance
//! analysis: sample variance needs at least two observations, so a manifold
//! whose field carries fewer than two samples must return `InvalidInput`.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::Simplex;
use deep_causality_topology::{Manifold, SimplicialComplex, Skeleton, TopologyErrorEnum};

/// A minimal valid manifold carrying a single 0-simplex (one sample).
fn single_vertex_manifold() -> Manifold<SimplicialComplex<f64>, f64> {
    let skeletons = vec![Skeleton::new(0, vec![Simplex::new(vec![0])])];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(skeletons, vec![], vec![], Vec::new());
    let data = CausalTensor::new(vec![42.0], vec![1]).unwrap();
    Manifold::new(complex, data, 0).unwrap()
}

#[test]
fn covariance_with_one_sample_is_rejected() {
    let manifold = single_vertex_manifold();
    let err = manifold.covariance_matrix().unwrap_err();
    match err.0 {
        TopologyErrorEnum::InvalidInput(ref msg) => {
            assert!(
                msg.contains("at least 2"),
                "error should mention the two-sample minimum: {msg}"
            );
        }
        ref other => panic!("expected InvalidInput, got {other:?}"),
    }
}

#[test]
fn eigen_covariance_with_one_sample_propagates_the_error() {
    let manifold = single_vertex_manifold();
    let err = manifold.eigen_covariance().unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::InvalidInput(_)));
}

/// Two samples are the fewest that define a sample variance: `(1, 5)` has `(4 + 4) / 1 = 8`.
#[test]
fn covariance_with_two_samples_is_defined() {
    let skeletons = vec![Skeleton::new(
        0,
        vec![Simplex::new(vec![0]), Simplex::new(vec![1])],
    )];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(skeletons, vec![], vec![], Vec::new());
    let data = CausalTensor::new(vec![1.0, 5.0], vec![2]).unwrap();
    let manifold = Manifold::new(complex, data, 0).unwrap();
    assert_eq!(manifold.covariance_matrix().unwrap(), vec![vec![8.0]]);
    assert_eq!(manifold.eigen_covariance().unwrap(), vec![8.0]);
}
