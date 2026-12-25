/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the arithmetic operators of `CausalMultiField` against cell-wise arithmetic on
//! `CausalMultiVector`, which works on blade coefficients and shares no code with the matrices.

use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiField, CausalMultiVector};
use deep_causality_num::Zero;

const SHAPE: [usize; 3] = [2, 1, 3];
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

/// Two independent operands per algebra whose matrix representation is faithful.
fn operand_pairs() -> Vec<[Vec<CausalMultiVector<f64>>; 2]> {
    (0..=3)
        .map(|n| [11, 23].map(|seed| random_mvs(seed + n as u64, 6, Metric::Euclidean(n))))
        .collect()
}

fn field(mvs: &[CausalMultiVector<f64>]) -> CausalMultiField<f64> {
    CausalMultiField::from_coefficients(mvs, SHAPE, DX).unwrap()
}

fn cellwise(
    a: &[CausalMultiVector<f64>],
    b: &[CausalMultiVector<f64>],
    op: impl Fn(&CausalMultiVector<f64>, &CausalMultiVector<f64>) -> CausalMultiVector<f64>,
) -> Vec<CausalMultiVector<f64>> {
    a.iter().zip(b).map(|(a, b)| op(a, b)).collect()
}

/// Compares every coefficient and the geometry.
fn assert_field(actual: &CausalMultiField<f64>, expected: &[CausalMultiVector<f64>]) {
    assert_eq!(actual.to_coefficients(), expected);
    assert_eq!(actual.shape(), &SHAPE);
    assert_eq!(actual.dx(), &DX);
    assert_eq!(actual.metric(), expected[0].metric());
}

// =============================================================================
// Zero
// =============================================================================

#[test]
fn test_is_zero_reads_every_coefficient_of_every_cell() {
    let metric = Metric::Euclidean(2);
    assert!(
        CausalMultiField::<f64>::zeros(SHAPE, metric, DX)
            .unwrap()
            .is_zero()
    );

    for cell in 0..6 {
        for blade in 0..4 {
            let mvs: Vec<_> = (0..6)
                .map(|c| {
                    let data = (0..4).map(|b| if (c, b) == (cell, blade) { 1.0 } else { 0.0 });
                    CausalMultiVector::new(data.collect(), metric).expect("2^n coefficients")
                })
                .collect();
            assert!(!field(&mvs).is_zero(), "cell {cell}, blade {blade}");
        }
    }
}

#[test]
#[should_panic(expected = "requires shape and metric")]
fn test_zero_trait_panics() {
    let _: CausalMultiField<f32> = Zero::zero();
}

// =============================================================================
// Add, Sub, Neg, Mul
// =============================================================================

#[test]
fn test_add_is_cellwise() {
    for [a, b] in operand_pairs() {
        let expected = cellwise(&a, &b, |a, b| a + b);
        assert_field(&(&field(&a) + &field(&b)), &expected);
        assert_field(&(field(&a) + field(&b)), &expected);
    }
}

#[test]
fn test_sub_is_cellwise() {
    for [a, b] in operand_pairs() {
        let expected = cellwise(&a, &b, |a, b| a - b);
        assert_field(&(&field(&a) - &field(&b)), &expected);
        assert_field(&(field(&a) - field(&b)), &expected);
    }
}

#[test]
fn test_neg_is_cellwise() {
    for [a, _] in operand_pairs() {
        let expected: Vec<_> = a.iter().map(|a| a * -1.0).collect();
        assert_field(&-field(&a), &expected);
    }
}

#[test]
fn test_mul_is_the_cellwise_geometric_product() {
    for [a, b] in operand_pairs() {
        let expected = cellwise(&a, &b, |a, b| a * b);
        assert_field(&(&field(&a) * &field(&b)), &expected);
        assert_field(&(field(&a) * field(&b)), &expected);
        assert_field(&(field(&a) * &field(&b)), &expected);
    }
}

#[test]
fn test_ones_is_the_two_sided_identity_of_mul() {
    for [a, _] in operand_pairs() {
        let one = CausalMultiField::ones(SHAPE, a[0].metric(), DX).unwrap();
        assert_field(&(&one * &field(&a)), &a);
        assert_field(&(&field(&a) * &one), &a);
    }
}

// =============================================================================
// Mismatched operands
// =============================================================================

/// Each operand pair has tensors that would broadcast or match without the check: a single cell
/// against a grid, and two algebras of the same dimension.
macro_rules! mismatch_panics {
    ($($shape_test:ident, $metric_test:ident: |$a:ident, $b:ident| $op:expr;)*) => {$(
        #[test]
        #[should_panic(expected = "Shape mismatch")]
        fn $shape_test() {
            let $a = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(3), DX).unwrap();
            let $b = CausalMultiField::<f64>::ones([1, 1, 1], Metric::Euclidean(3), DX).unwrap();
            let _ = $op;
        }

        #[test]
        #[should_panic(expected = "Metric mismatch")]
        fn $metric_test() {
            let $a = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(3), DX).unwrap();
            let $b = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(2), DX).unwrap();
            let _ = $op;
        }
    )*};
}

mismatch_panics! {
    test_add_owned_shape_mismatch, test_add_owned_metric_mismatch: |a, b| a + b;
    test_add_ref_shape_mismatch, test_add_ref_metric_mismatch: |a, b| &a + &b;
    test_sub_owned_shape_mismatch, test_sub_owned_metric_mismatch: |a, b| a - b;
    test_sub_ref_shape_mismatch, test_sub_ref_metric_mismatch: |a, b| &a - &b;
    test_mul_owned_shape_mismatch, test_mul_owned_metric_mismatch: |a, b| a * b;
    test_mul_ref_shape_mismatch, test_mul_ref_metric_mismatch: |a, b| &a * &b;
    test_mul_owned_ref_shape_mismatch, test_mul_owned_ref_metric_mismatch: |a, b| a * &b;
}
