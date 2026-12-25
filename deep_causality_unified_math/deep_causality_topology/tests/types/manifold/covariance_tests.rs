/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for Manifold covariance analysis

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Manifold, PointCloud, SimplicialManifold};

/// Helper to create a valid manifold with specified data values
fn setup_manifold_with_data(data_values: Vec<f64>) -> SimplicialManifold<f64, f64> {
    // Create a simple triangle from points
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 1.0, 1.0], vec![3]).unwrap();
    let point_cloud = PointCloud::new(points, metadata, 0).unwrap();

    let complex = point_cloud.triangulate(1.2).unwrap();
    // Complex has 3 vertices, 3 edges, 1 face. Total 7 simplices.
    let data = CausalTensor::new(data_values, vec![7]).unwrap();

    Manifold::new(complex, data, 0).unwrap()
}

/// The sample variance of `10, 20, …, 70` divides the squared deviations by `n − 1 = 6`:
/// `2 (30² + 20² + 10²) / 6 = 1400 / 3`.
#[test]
fn covariance_is_the_sample_variance_of_the_field() {
    let manifold = setup_manifold_with_data(vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0]);
    let cov = manifold.covariance_matrix().expect("seven samples");
    assert_eq!(cov.len(), 1);
    assert_eq!(cov[0].len(), 1);
    assert!((cov[0][0] - 1400.0 / 3.0).abs() < 1e-10, "{}", cov[0][0]);

    let eigenvalues = manifold.eigen_covariance().expect("seven samples");
    assert_eq!(eigenvalues, cov[0]);
}

#[test]
fn covariance_of_a_constant_field_is_zero() {
    let manifold = setup_manifold_with_data(vec![5.0; 7]);
    let cov = manifold.covariance_matrix().expect("seven samples");
    assert_eq!(cov, vec![vec![0.0]]);
}
