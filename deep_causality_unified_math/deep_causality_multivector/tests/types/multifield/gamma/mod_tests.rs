/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `compute_gamma_element` against explicit matrices.

use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiVectorError, compute_gamma_element};

fn gamma(idx: usize, dim: usize, metric: &Metric) -> Vec<f32> {
    (0..dim * dim)
        .map(|n| compute_gamma_element(idx, n / dim, n % dim, metric).unwrap())
        .collect()
}

#[test]
fn test_compute_gamma_element_is_zero_outside_the_matrix() {
    // The bits of index 5 below the matrix size are those of index 1, where γ_0 is non-zero.
    let metric = Metric::from_signature(2, 0, 0);
    assert_eq!(compute_gamma_element::<f32>(0, 0, 1, &metric).unwrap(), 1.0);
    assert_eq!(compute_gamma_element::<f32>(0, 1, 0, &metric).unwrap(), 1.0);

    for beyond in [2, 4, 8] {
        assert_eq!(
            compute_gamma_element::<f32>(0, beyond, 1, &metric).unwrap(),
            0.0,
            "row {beyond}"
        );
        assert_eq!(
            compute_gamma_element::<f32>(0, 1, beyond, &metric).unwrap(),
            0.0,
            "column {beyond}"
        );
    }
}

#[test]
fn test_cl2_generators_are_the_real_pauli_matrices() {
    let metric = Metric::from_signature(2, 0, 0);
    // σ_x and σ_z
    assert_eq!(gamma(0, 2, &metric), [0.0, 1.0, 1.0, 0.0]);
    assert_eq!(gamma(1, 2, &metric), [1.0, 0.0, 0.0, -1.0]);
}

#[test]
fn test_cl3_generators_are_kronecker_products_of_pauli_matrices() {
    let metric = Metric::from_signature(3, 0, 0);
    // σ_z ⊗ σ_x
    #[rustfmt::skip]
    let g0 = [
        0.0, 1.0, 0.0, 0.0,
        1.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, -1.0,
        0.0, 0.0, -1.0, 0.0,
    ];
    // σ_z ⊗ σ_z
    #[rustfmt::skip]
    let g1 = [
        1.0, 0.0, 0.0, 0.0,
        0.0, -1.0, 0.0, 0.0,
        0.0, 0.0, -1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    // σ_x ⊗ 1
    #[rustfmt::skip]
    let g2 = [
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
    ];
    assert_eq!(gamma(0, 4, &metric), g0);
    assert_eq!(gamma(1, 4, &metric), g1);
    assert_eq!(gamma(2, 4, &metric), g2);
}

#[test]
fn test_metrics_without_a_representation_are_rejected() {
    for metric in [
        Metric::Euclidean(4),
        Metric::NonEuclidean(1),
        Metric::Minkowski(4),
        Metric::PGA(3),
        Metric::Generic { p: 2, q: 0, r: 1 },
    ] {
        assert_eq!(
            compute_gamma_element::<f32>(0, 0, 1, &metric),
            Err(CausalMultiVectorError::unsupported_matrix_metric(metric))
        );
    }
}
