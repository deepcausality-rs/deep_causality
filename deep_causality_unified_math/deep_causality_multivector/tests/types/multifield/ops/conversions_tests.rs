/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `zeros`, `ones`, `from_coefficients` and `to_coefficients` of `CausalMultiField`.

use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiField, CausalMultiVector};
use deep_causality_tensor::CausalTensor;

const SHAPE: [usize; 3] = [2, 3, 4];
const DX: [f64; 3] = [0.5, 0.25, 2.0];

/// Multivectors with every coefficient set to an integer in `-9..=9`, so sums, products and the
/// division by the power-of-two matrix dimension are exact.
fn random_mvs(seed: u64, count: usize, metric: Metric) -> Vec<CausalMultiVector<f64>> {
    let mut state = seed;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) % 19) as f64 - 9.0
    };
    (0..count)
        .map(|_| {
            let data = (0..1 << metric.dimension()).map(|_| next()).collect();
            CausalMultiVector::new(data, metric).expect("2^n coefficients")
        })
        .collect()
}

// =============================================================================
// zeros() and ones()
// =============================================================================

#[test]
fn test_zeros_and_ones_represent_the_scalars_zero_and_one() {
    for n in 0..=5 {
        let metric = Metric::Euclidean(n);
        let d = 1 << n.div_ceil(2);
        for (field, value) in [
            (CausalMultiField::zeros(SHAPE, metric, DX), 0.0),
            (CausalMultiField::ones(SHAPE, metric, DX), 1.0),
        ] {
            assert_eq!(field.data().shape(), &[2, 3, 4, d, d]);
            assert_eq!(field.shape(), &SHAPE);
            assert_eq!(field.num_cells(), 24);
            assert_eq!(field.dx(), &DX);
            assert_eq!(field.metric(), metric);
            assert_eq!(
                field.to_coefficients(),
                vec![CausalMultiVector::scalar(value, metric); 24]
            );
        }
    }
}

// =============================================================================
// from_coefficients()
// =============================================================================

#[test]
fn test_from_coefficients_stores_cells_in_row_major_order() {
    // The matrix of cell [ix, iy, iz] is the matrix of multivector ix * 12 + iy * 4 + iz.
    let mvs = random_mvs(5, 24, Metric::Euclidean(3));
    let field = CausalMultiField::from_coefficients(&mvs, SHAPE, DX);

    assert_eq!(field.shape(), &SHAPE);
    assert_eq!(field.dx(), &DX);
    for ix in 0..2 {
        for iy in 0..3 {
            for iz in 0..4 {
                let matrix = mvs[ix * 12 + iy * 4 + iz].to_matrix();
                for r in 0..4 {
                    for c in 0..4 {
                        assert_eq!(
                            field.data().get(&[ix, iy, iz, r, c]),
                            matrix.get(&[r, c]),
                            "cell [{ix}, {iy}, {iz}], entry [{r}, {c}]"
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[should_panic(expected = "Expected 24 multivectors, got 23")]
fn test_from_coefficients_wrong_count_panics() {
    let mvs = random_mvs(5, 23, Metric::Euclidean(3));
    CausalMultiField::from_coefficients(&mvs, SHAPE, DX);
}

#[test]
#[should_panic(expected = "Cannot create field from empty")]
fn test_from_coefficients_empty_panics() {
    let mvs: Vec<CausalMultiVector<f32>> = Vec::new();

    let _ = CausalMultiField::<f32>::from_coefficients(&mvs, [0, 0, 0], [1.0, 1.0, 1.0]);
}

// =============================================================================
// Round trips
// =============================================================================

#[test]
fn test_coefficients_round_trip() {
    let metrics = (0..=5)
        .map(Metric::Euclidean)
        .chain([Metric::from_signature(2, 1, 0), Metric::Minkowski(4)]);
    for metric in metrics {
        let mvs = random_mvs(5, 24, metric);
        let field = CausalMultiField::from_coefficients(&mvs, SHAPE, DX);

        assert_eq!(field.metric(), metric);
        assert_eq!(field.to_coefficients(), mvs, "{metric:?}");
    }
}

#[test]
fn test_matrices_round_trip_where_the_blades_span_all_matrices() {
    // Cl(2) has 4 blades and 2 x 2 matrices, so every matrix is a multivector.
    let shape = [2, 1, 1];
    let entries = [1.0, 2.0, 3.0, 4.0, -5.0, 7.0, 0.0, 6.0];
    let tensor = CausalTensor::from_slice(&entries, &[2, 1, 1, 2, 2]);
    let field = CausalMultiField::from((tensor, Metric::Euclidean(2), DX, shape));

    let rebuilt = CausalMultiField::from_coefficients(&field.to_coefficients(), shape, DX);

    assert_eq!(rebuilt, field);
}

// =============================================================================
// compute_matrix_dim()
// =============================================================================

#[test]
fn test_compute_matrix_dim() {
    // 2^ceil(n / 2)
    for (n, dim) in [1, 2, 2, 4, 4, 8, 8].into_iter().enumerate() {
        assert_eq!(
            CausalMultiField::<f32>::compute_matrix_dim(n),
            dim,
            "n = {n}"
        );
    }
}
