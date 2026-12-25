/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `scale`, `normalize`, `inverse`, `reversion`, `squared_magnitude` and the two
//! commutators of `CausalMultiField`.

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

fn field(mvs: &[CausalMultiVector<f64>]) -> CausalMultiField<f64> {
    CausalMultiField::from_coefficients(mvs, SHAPE, DX).unwrap()
}

/// Compares every coefficient and the geometry.
fn assert_field(actual: &CausalMultiField<f64>, expected: &[CausalMultiVector<f64>]) {
    assert_eq!(actual.to_coefficients(), expected);
    assert_eq!(actual.shape(), &SHAPE);
    assert_eq!(actual.dx(), &DX);
    assert_eq!(actual.metric(), expected[0].metric());
}

/// Largest coefficient difference between two fields of the same shape.
fn max_difference(a: &CausalMultiField<f64>, b: &CausalMultiField<f64>) -> f64 {
    assert_eq!(a.data().shape(), b.data().shape());
    (a - b)
        .to_coefficients()
        .iter()
        .flat_map(|mv| mv.data())
        .fold(0.0, |max, x| {
            assert!(x.is_finite());
            x.abs().max(max)
        })
}

// =============================================================================
// scale()
// =============================================================================

#[test]
fn test_scale_multiplies_every_coefficient() {
    for n in 0..=3 {
        let a = random_mvs(7, 6, Metric::Euclidean(n));
        for s in [0.0, 1.0, 2.0, -1.0, -3.5] {
            let expected: Vec<_> = a.iter().map(|a| a * s).collect();
            assert_field(&field(&a).scale(s), &expected);
        }
    }
}

// =============================================================================
// commutators
// =============================================================================

#[test]
fn test_commutators_match_the_cellwise_products() {
    for n in 0..=3 {
        let metric = Metric::Euclidean(n);
        let (a, b) = (random_mvs(7, 6, metric), random_mvs(29, 6, metric));
        let lie: Vec<_> = a.iter().zip(&b).map(|(a, b)| &(a * b) - &(b * a)).collect();
        let geometric: Vec<_> = lie.iter().map(|c| c * 0.5).collect();

        assert_field(&field(&a).commutator_lie(&field(&b)), &lie);
        assert_field(&field(&a).commutator_geometric(&field(&b)), &geometric);
    }
}

#[test]
fn test_commutator_of_e1_and_e2() {
    // [e1, e2] = 2 e12, and the geometric commutator is e12.
    let metric = Metric::Euclidean(2);
    let blade = |i: usize, s: f64| {
        let data = (0..4).map(|k| if k == i { s } else { 0.0 }).collect();
        vec![CausalMultiVector::new(data, metric).expect("2^n coefficients"); 6]
    };
    let (e1, e2) = (field(&blade(1, 1.0)), field(&blade(2, 1.0)));

    assert_field(&e1.commutator_lie(&e2), &blade(3, 2.0));
    assert_field(&e1.commutator_geometric(&e2), &blade(3, 1.0));
}

#[test]
fn test_commutator_lie_satisfies_the_jacobi_identity() {
    let metric = Metric::Euclidean(3);
    let [a, b, c] = [3, 5, 9].map(|seed| field(&random_mvs(seed, 6, metric)));

    let bracket = |x: &CausalMultiField<f64>, y: &CausalMultiField<f64>| x.commutator_lie(y);
    assert!(!bracket(&a, &bracket(&b, &c)).is_zero());
    let sum = bracket(&a, &bracket(&b, &c))
        + bracket(&b, &bracket(&c, &a))
        + bracket(&c, &bracket(&a, &b));
    assert!(sum.is_zero());
}

/// Each operand pair has tensors that would broadcast or match without the check.
macro_rules! mismatch_panics {
    ($($shape_test:ident, $metric_test:ident: $op:ident;)*) => {$(
        #[test]
        #[should_panic(expected = "Shape mismatch")]
        fn $shape_test() {
            let a = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(3), DX).unwrap();
            let _ = a.$op(&CausalMultiField::ones([1, 1, 1], Metric::Euclidean(3), DX).unwrap());
        }

        #[test]
        #[should_panic(expected = "Metric mismatch")]
        fn $metric_test() {
            let a = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(3), DX).unwrap();
            let _ = a.$op(&CausalMultiField::ones(SHAPE, Metric::Euclidean(2), DX).unwrap());
        }
    )*};
}

mismatch_panics! {
    test_commutator_lie_shape_mismatch, test_commutator_lie_metric_mismatch: commutator_lie;
    test_commutator_geometric_shape_mismatch, test_commutator_geometric_metric_mismatch:
        commutator_geometric;
}

// =============================================================================
// normalize()
// =============================================================================

#[test]
fn test_normalize_has_unit_magnitude_and_keeps_the_direction() {
    let original = field(&random_mvs(7, 6, Metric::Euclidean(3)));
    let magnitude = original.squared_magnitude().sqrt();
    assert!(magnitude > 10.0, "the fixture is far from normalized");

    let normalized = original.normalize();

    // Rounding of one division, one product per entry and the sum of 96 squares.
    assert!((normalized.squared_magnitude() - 1.0).abs() < 1e-13);
    assert!(max_difference(&normalized.scale(magnitude), &original) < 1e-13);
    assert_eq!(normalized.metric(), original.metric());
    assert_eq!(normalized.dx(), original.dx());
    assert_eq!(normalized.shape(), original.shape());
}

#[test]
fn test_normalize_zero_field_is_returned_unchanged() {
    // A zero field has no direction; scaling by 1 / 0 would fill it with NaN.
    let field = CausalMultiField::<f64>::zeros(SHAPE, Metric::Euclidean(3), DX).unwrap();
    assert_eq!(field.normalize(), field);
}

// =============================================================================
// inverse()
// =============================================================================

#[test]
fn test_inverse_of_versors_is_two_sided() {
    // A product of two vectors is a versor with a scalar and a bivector part.
    let metric = Metric::Euclidean(3);
    let vector = |x: f64, y: f64, z: f64| {
        CausalMultiVector::new(vec![0.0, x, y, 0.0, z, 0.0, 0.0, 0.0], metric)
            .expect("2^n coefficients")
    };
    let versors: Vec<_> = (0..6)
        .map(|i| {
            let i = f64::from(i);
            vector(1.0 + i, 2.0, -1.0) * vector(0.5, i - 2.0, 3.0)
        })
        .collect();
    let a = field(&versors);

    let inverse = a.inverse();

    // Rounding of the division by the squared norm and of one matrix product.
    let one = CausalMultiField::ones(SHAPE, metric, DX).unwrap();
    assert!(max_difference(&(&a * &inverse), &one) < 1e-14);
    assert!(max_difference(&(&inverse * &a), &one) < 1e-14);
    assert_eq!(inverse.dx(), &DX);
}

#[test]
fn test_inverse_of_a_scaled_vector() {
    // (2 e1)⁻¹ = e1 / 2 and 4⁻¹ = 1 / 4.
    let metric = Metric::Euclidean(2);
    let mv = |data: [f64; 4]| CausalMultiVector::new(data.to_vec(), metric).expect("2^n");
    let a = CausalMultiField::from_coefficients(
        &[mv([0.0, 2.0, 0.0, 0.0]), mv([4.0, 0.0, 0.0, 0.0])],
        [2, 1, 1],
        DX,
    )
    .unwrap();
    assert_eq!(
        a.inverse().to_coefficients(),
        [mv([0.0, 0.5, 0.0, 0.0]), mv([0.25, 0.0, 0.0, 0.0])]
    );
}

#[test]
#[should_panic(expected = "Failed to invert multivector")]
fn test_inverse_of_a_zero_cell_panics() {
    CausalMultiField::<f64>::zeros(SHAPE, Metric::Euclidean(3), DX)
        .unwrap()
        .inverse();
}

// =============================================================================
// reversion()
// =============================================================================

#[test]
fn test_reversion_signs_by_grade() {
    // Grades 0 and 1 are kept, grades 2 and 3 change sign.
    let signs = [1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, -1.0];
    let a = random_mvs(7, 6, Metric::Euclidean(3));
    let expected: Vec<_> = a
        .iter()
        .map(|mv| {
            let data = mv.data().iter().zip(signs).map(|(x, s)| x * s).collect();
            CausalMultiVector::new(data, mv.metric()).expect("2^n coefficients")
        })
        .collect();
    assert_field(&field(&a).reversion(), &expected);
}

#[test]
fn test_reversion_reverses_products() {
    let metric = Metric::Euclidean(3);
    let [a, b] = [3, 5].map(|seed| field(&random_mvs(seed, 6, metric)));
    assert_eq!((&a * &b).reversion(), b.reversion() * a.reversion());
}

// =============================================================================
// squared_magnitude()
// =============================================================================

#[test]
fn test_squared_magnitude_of_zeros() {
    let field = CausalMultiField::<f64>::zeros(SHAPE, Metric::Euclidean(3), DX).unwrap();
    assert_eq!(field.squared_magnitude(), 0.0);
}

#[test]
fn test_squared_magnitude_is_the_sum_of_the_squared_coefficients() {
    let metric = Metric::Euclidean(2);
    let mv = |data: [f64; 4]| CausalMultiVector::new(data.to_vec(), metric).expect("2^n");
    let single = |data| CausalMultiField::from_coefficients(&[mv(data)], [1, 1, 1], DX).unwrap();

    assert_eq!(single([3.0, 0.0, 0.0, 0.0]).squared_magnitude(), 9.0);
    assert_eq!(single([1.0, 2.0, 3.0, 4.0]).squared_magnitude(), 30.0);

    let both = CausalMultiField::from_coefficients(
        &[mv([3.0, 0.0, 0.0, 0.0]), mv([1.0, 2.0, 3.0, 4.0])],
        [2, 1, 1],
        DX,
    )
    .unwrap();
    assert_eq!(both.squared_magnitude(), 39.0);
}

#[test]
fn test_squared_magnitude_is_quadratic_in_the_scale() {
    let a = field(&random_mvs(7, 6, Metric::Euclidean(3)));
    assert_eq!(
        a.scale(-3.0).squared_magnitude(),
        9.0 * a.squared_magnitude()
    );
}

/// In every dimension the magnitude agrees with the coefficients, and does not leave the range.
#[test]
fn test_magnitude_agrees_with_the_coefficients_in_every_dimension() {
    for dim in 0..=3 {
        let mvs = random_mvs(11, 6, Metric::Euclidean(dim));
        let sum: f64 = mvs.iter().flat_map(|mv| mv.data()).map(|c| c * c).sum();
        assert!(sum > 0.0);
        let field = field(&mvs);
        assert!(
            (field.squared_magnitude() - sum).abs() < 1e-12 * sum,
            "Cl({dim})"
        );
        let unit = field.normalize();
        assert!(max_difference(&field.scale(1e200).normalize(), &unit) < 1e-14);
        assert!(max_difference(&field.scale(1e-200).normalize(), &unit) < 1e-14);
    }
}

/// The norm of the matrix entries is `√D` times that of the coefficients, and leaves the range
/// first.
#[test]
fn test_magnitude_where_the_norm_of_the_matrix_entries_leaves_the_range() {
    for dim in 0..=3 {
        let one = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(dim), DX).unwrap();
        let unit = one.normalize();
        for scale in [f64::MAX, 1e308, 1e-308, 1e-310, 5e-324] {
            let difference = max_difference(&one.scale(scale).normalize(), &unit);
            assert!(difference < 1e-14, "Cl({dim}), scale {scale:e}");
        }

        // One cell: the squared magnitude of the scalar 2^511.5 is 2^1023, that of its matrix D
        // times as much.
        let one = CausalMultiField::<f64>::ones([1, 1, 1], Metric::Euclidean(dim), DX).unwrap();
        let root = 2.0_f64.powi(511) * core::f64::consts::SQRT_2;
        assert_eq!(
            one.scale(root).squared_magnitude(),
            root * root,
            "Cl({dim})"
        );
        assert_eq!(one.scale(1e200).squared_magnitude(), f64::INFINITY);
    }
}

/// Each stored entry is finite and its square is not, while the squared magnitude is in range.
#[test]
fn test_squared_magnitude_where_the_square_of_an_entry_leaves_the_range() {
    // The scalar c and the vector c·e2 share a diagonal entry of 2c in Cl(2).
    let c = 1.2 * 2.0_f64.powi(511);
    let metric = Metric::Euclidean(2);
    let mv = CausalMultiVector::new(vec![c, 0.0, c, 0.0], metric).expect("2^n");
    let field = CausalMultiField::from_coefficients(&[mv], [1, 1, 1], DX).unwrap();
    assert!(
        field
            .data()
            .as_slice()
            .iter()
            .any(|x| (x * x).is_infinite())
    );
    assert_eq!(field.squared_magnitude(), 2.0 * c * c);
}

/// A grid without cells has no coefficients; every operation returns it unchanged.
#[test]
fn test_operations_keep_a_field_without_cells() {
    let empty = CausalMultiField::<f64>::zeros([0, 2, 1], Metric::Euclidean(3), DX).unwrap();
    assert_eq!(empty.reversion(), empty);
    assert_eq!(empty.inverse(), empty);
    assert_eq!(empty.normalize(), empty);
    assert_eq!(empty.grade_project(1), empty);
    assert_eq!(empty.hodge_dual(), empty);
    assert_eq!(empty.outer_product(&empty), empty);
    assert_eq!(empty.inner_product(&empty), empty);
    assert_eq!(empty.cross(&empty), empty);
    assert_eq!(empty.curl(), empty);
}
