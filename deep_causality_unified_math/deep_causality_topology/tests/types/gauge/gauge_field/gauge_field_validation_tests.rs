/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::Metric;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    GaugeField, GaugeGroup, Manifold, SU2, Simplex, SimplicialComplexBuilder, SimplicialManifold,
    TopologyError, TopologyErrorEnum, U1,
};

// Helper to create valid inputs
fn create_test_data() -> (SimplicialManifold<f64, f64>, CausalTensor<f64>) {
    // Create a 0D manifold (single point) which is a valid manifold
    let mut builder = SimplicialComplexBuilder::new(0);
    builder
        .add_simplex(Simplex::new(vec![0]))
        .expect("Adding simplex");
    let complex = builder.build::<f64>().expect("Building complex");

    // 1 simplex (vertex 0)
    let data = CausalTensor::zeros(&[1]);
    let manifold = Manifold::new(complex, data, 0).expect("Manifold");

    // Valid tensor dummy for reusing
    let tensor = CausalTensor::zeros(&[1]);
    (manifold, tensor)
}

#[test]
fn test_gauge_field_new_connection_mismatch() {
    let (manifold, _) = create_test_data();
    // U1: spacetime_dim=4, lie_dim=1. Total elements = num_points(1) * 4 * 1 = 4.
    // Provide tensor with just 2 elements.
    let connection = CausalTensor::zeros(&[1, 2, 1]); // Wrong shape
    let field_strength = CausalTensor::zeros(&[1, 4, 4, 1]); // Correct shape

    let result: Result<GaugeField<U1, f64, f64>, _> =
        GaugeField::new(manifold, Metric::Minkowski(4), connection, field_strength);

    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::GaugeFieldError(msg))) => {
            assert!(msg.contains("Connection shape mismatch"));
        }
        _ => panic!("Expected GaugeFieldError"),
    }
}

#[test]
fn test_gauge_field_new_field_strength_mismatch() {
    let (manifold, _) = create_test_data();
    // U1: num*4*4*1 = 16 elements.
    let connection = CausalTensor::zeros(&[1, 4, 1]); // Correct
    let field_strength = CausalTensor::zeros(&[1, 2, 2, 1]); // Wrong shape/elements => 4 elements

    let result: Result<GaugeField<U1, f64, f64>, _> =
        GaugeField::new(manifold, Metric::Minkowski(4), connection, field_strength);

    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::GaugeFieldError(msg))) => {
            assert!(msg.contains("Field strength shape mismatch"));
        }
        _ => panic!("Expected GaugeFieldError"),
    }
}

// Dummy Gauge Group for testing generic properties or defaults
#[derive(Clone, Debug)]
struct TestGroup;
impl GaugeGroup for TestGroup {
    const LIE_ALGEBRA_DIM: usize = 1;
    const IS_ABELIAN: bool = true;
    fn name() -> &'static str {
        "TestGroup"
    }
}

#[test]
fn test_gauge_group_defaults() {
    // Default structure constant should be 0.0
    assert_eq!(TestGroup::structure_constant(0, 0, 0), 0.0);
}

/// Three cells and three generators: the connection holds `3 * 4 * 3` elements and the field
/// strength `3 * 4 * 4 * 3`.
#[test]
fn test_expected_sizes_count_points_axes_and_generators() {
    let edge = || {
        let mut builder = SimplicialComplexBuilder::new(1);
        builder
            .add_simplex(Simplex::new(vec![0, 1]))
            .expect("Adding simplex");
        let complex = builder.build::<f64>().expect("Building complex");
        Manifold::new(complex, CausalTensor::zeros(&[3]), 0).expect("Manifold")
    };
    let build = |connection: &[usize], strength: &[usize]| {
        GaugeField::<SU2, f64, f64>::new(
            edge(),
            Metric::Minkowski(4),
            CausalTensor::zeros(connection),
            CausalTensor::zeros(strength),
        )
    };

    assert!(build(&[3, 4, 3], &[3, 4, 4, 3]).is_ok());
    let error = build(&[1, 4, 3], &[3, 4, 4, 3]).unwrap_err().to_string();
    assert!(error.contains("got [1, 4, 3] (12 elements)"), "{error}");
    assert!(error.contains("(36 elements)"), "{error}");
    let error = build(&[3, 4, 3], &[3, 4, 4, 1]).unwrap_err().to_string();
    assert!(error.contains("got [3, 4, 4, 1] (48 elements)"), "{error}");
    assert!(error.contains("(144 elements)"), "{error}");
}
