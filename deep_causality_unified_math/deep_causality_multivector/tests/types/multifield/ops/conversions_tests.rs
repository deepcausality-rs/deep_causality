/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `zeros`, `ones`, `from_coefficients` and `to_coefficients` of `CausalMultiField`.

use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiField, CausalMultiVector, CausalMultiVectorError};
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
    for n in 0..=3 {
        let metric = Metric::Euclidean(n);
        let d = 1 << n.div_ceil(2);
        for (field, value) in [
            (CausalMultiField::zeros(SHAPE, metric, DX).unwrap(), 0.0),
            (CausalMultiField::ones(SHAPE, metric, DX).unwrap(), 1.0),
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
    let field = CausalMultiField::from_coefficients(&mvs, SHAPE, DX).unwrap();

    assert_eq!(field.shape(), &SHAPE);
    assert_eq!(field.dx(), &DX);
    for ix in 0..2 {
        for iy in 0..3 {
            for iz in 0..4 {
                let matrix = mvs[ix * 12 + iy * 4 + iz].to_matrix().unwrap();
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
fn test_from_coefficients_rejects_a_wrong_count() {
    let mvs = random_mvs(5, 23, Metric::Euclidean(3));
    assert_eq!(
        CausalMultiField::from_coefficients(&mvs, SHAPE, DX),
        Err(CausalMultiVectorError::data_length_mismatch(24, 23))
    );
}

#[test]
fn test_from_coefficients_rejects_an_empty_list() {
    // An empty list has the length of an empty grid, but no metric.
    assert_eq!(
        CausalMultiField::<f64>::from_coefficients(&[], [0, 0, 0], [1.0, 1.0, 1.0]),
        Err(CausalMultiVectorError::empty_multivector())
    );
}

#[test]
fn test_from_coefficients_rejects_mixed_metrics() {
    // Cl(2) and Cl(1,1) have the same number of coefficients.
    let (left, right) = (Metric::Euclidean(2), Metric::from_signature(1, 1, 0));
    let mut mvs = random_mvs(5, 24, left);
    mvs[23] = random_mvs(5, 1, right).remove(0);
    assert_eq!(
        CausalMultiField::from_coefficients(&mvs, SHAPE, DX),
        Err(CausalMultiVectorError::metric_mismatch(left, right))
    );
}

/// The matrices represent the geometric product in Cl(0) to Cl(3) only.
#[test]
fn test_metrics_without_a_matrix_representation_are_rejected() {
    for metric in [
        Metric::Euclidean(4),
        Metric::NonEuclidean(1),
        Metric::Minkowski(2),
        Metric::Minkowski(4),
        Metric::PGA(3),
        Metric::from_signature(2, 0, 1),
    ] {
        let expected = Err(CausalMultiVectorError::unsupported_matrix_metric(metric));
        assert_eq!(CausalMultiField::zeros(SHAPE, metric, DX), expected);
        assert_eq!(CausalMultiField::ones(SHAPE, metric, DX), expected);
        let mvs = random_mvs(5, 24, metric);
        assert_eq!(
            CausalMultiField::from_coefficients(&mvs, SHAPE, DX),
            expected
        );
    }
}

// =============================================================================
// Round trips
// =============================================================================

#[test]
fn test_coefficients_round_trip() {
    for metric in (0..=3).map(Metric::Euclidean) {
        let mvs = random_mvs(5, 24, metric);
        let field = CausalMultiField::from_coefficients(&mvs, SHAPE, DX).unwrap();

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

    let rebuilt = CausalMultiField::from_coefficients(&field.to_coefficients(), shape, DX).unwrap();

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
