/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::Metric;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    GaugeField, GaugeGroup, Manifold, SO3_1, SU2, SU3, Simplex, SimplicialComplexBuilder,
    SimplicialManifold, U1,
};

fn create_test_manifold() -> SimplicialManifold<f64, f64> {
    let mut builder = SimplicialComplexBuilder::new(0);
    builder
        .add_simplex(Simplex::new(vec![0]))
        .expect("Failed to add simplex");
    let complex = builder.build::<f64>().expect("Failed to build complex");

    // Create dummy data for manifold
    let data = CausalTensor::zeros(&[1]); // 1 vertex

    Manifold::new(complex, data, 0).expect("Failed to create manifold")
}

#[test]
fn test_gauge_field_new() {
    let manifold = create_test_manifold();
    // 1 point, 4D spacetime, 1D lie algebra
    let connection = CausalTensor::from_vec(
        vec![
            Complex::new(1.0, 0.0),
            Complex::new(2.0, 0.0),
            Complex::new(3.0, 0.0),
            Complex::new(4.0, 0.0),
        ],
        &[1, 4, 1],
    );
    // 1 point, 4D spacetime, 4D spacetime, 1D lie algebra
    let field_strength = CausalTensor::from_vec(vec![Complex::new(0.0, 0.0); 16], &[1, 4, 4, 1]);

    let field: GaugeField<U1, Complex<f64>, f64> =
        GaugeField::new(manifold, Metric::Minkowski(4), connection, field_strength)
            .expect("Failed to create U1 gauge field");

    assert_eq!(field.metric(), Metric::Minkowski(4));
    assert_eq!(field.gauge_group_name(), "U(1)");
    assert_eq!(field.lie_algebra_dim(), 1);
    assert_eq!(field.spacetime_dim(), 4);
    assert!(field.is_abelian());
}

/// A field on one point whose tensors hold `0, 1, 2, ..` and `100, 101, ..`.
fn counting_field<G: GaugeGroup>(metric: Metric) -> GaugeField<G, f64, f64> {
    let lie = G::LIE_ALGEBRA_DIM;
    let connection = (0..4 * lie).map(|k| k as f64).collect();
    let strength = (0..16 * lie).map(|k| 100.0 + k as f64).collect();
    GaugeField::new(
        create_test_manifold(),
        metric,
        CausalTensor::from_vec(connection, &[1, 4, lie]),
        CausalTensor::from_vec(strength, &[1, 4, 4, lie]),
    )
    .expect("matching shapes")
}

#[test]
fn test_getters_return_what_was_stored() {
    let field = counting_field::<SU2>(Metric::Euclidean(4));
    assert_eq!(field.metric(), Metric::Euclidean(4));
    assert_eq!(field.connection().shape(), &[1, 4, 3]);
    assert_eq!(field.field_strength().shape(), &[1, 4, 4, 3]);
    let connection: Vec<f64> = (0..12).map(f64::from).collect();
    let strength: Vec<f64> = (100..148).map(f64::from).collect();
    assert_eq!(field.connection().as_slice(), connection);
    assert_eq!(field.field_strength().as_slice(), strength);
    assert_eq!(field.base().complex().skeletons().len(), 1);
}

#[test]
fn test_group_getters_follow_the_group() {
    let su3 = counting_field::<SU3>(Metric::Minkowski(4));
    assert_eq!(su3.gauge_group_name(), "SU(3)");
    assert_eq!(su3.lie_algebra_dim(), 8);
    assert_eq!(su3.spacetime_dim(), 4);
    assert!(!su3.is_abelian());
}

#[test]
fn test_with_default_metric_uses_the_metric_of_the_group() {
    let u1: GaugeField<U1, f64, f64> = GaugeField::with_default_metric(
        create_test_manifold(),
        CausalTensor::from_vec(vec![1.0; 4], &[1, 4, 1]),
        CausalTensor::from_vec(vec![2.0; 16], &[1, 4, 4, 1]),
    )
    .expect("matching shapes");
    assert_eq!(u1.metric(), Metric::Minkowski(4));

    let lorentz: GaugeField<SO3_1, f64, f64> = GaugeField::with_default_metric(
        create_test_manifold(),
        CausalTensor::from_vec(vec![1.0; 24], &[1, 4, 6]),
        CausalTensor::from_vec(vec![0.0; 96], &[1, 4, 4, 6]),
    )
    .expect("matching shapes");
    assert_eq!(lorentz.metric(), SO3_1::default_metric());
    assert!(lorentz.is_east_coast());
    assert!(!lorentz.is_west_coast());
}

/// East Coast is `(-, +, ..)` and West Coast `(+, -, ..)` on the first two axes.
#[test]
fn test_coast_conventions_read_the_first_two_signs() {
    for (metric, east, west) in [
        (Metric::Lorentzian(4), true, false),
        (Metric::Minkowski(4), false, true),
        (Metric::Lorentzian(2), true, false),
        (Metric::Minkowski(2), false, true),
        // One sign throughout, or no space axis: neither convention.
        (Metric::Euclidean(4), false, false),
        (Metric::NonEuclidean(4), false, false),
        (Metric::Lorentzian(1), false, false),
        (Metric::Minkowski(1), false, false),
        (Metric::PGA(4), false, false),
    ] {
        let field = counting_field::<U1>(metric);
        assert_eq!(field.is_east_coast(), east, "{metric:?}");
        assert_eq!(field.is_west_coast(), west, "{metric:?}");
    }
}
