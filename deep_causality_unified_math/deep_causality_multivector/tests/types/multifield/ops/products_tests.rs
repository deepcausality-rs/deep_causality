/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `inner_product`, `outer_product`, `cross` and `hodge_dual` of `CausalMultiField`.
//!
//! The commutators are covered in `algebra/algebra_tests.rs`.

use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiField, CausalMultiVector, MultiVector};
use deep_causality_tensor::CausalTensor;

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

/// Six cells holding vectors of Cl(3), with the components of each.
fn vectors(seed: u64) -> (Vec<[f64; 3]>, CausalMultiField<f64>) {
    let metric = Metric::Euclidean(3);
    let mvs: Vec<_> = random_mvs(seed, 6, metric)
        .iter()
        .map(|mv| mv.grade_projection(1))
        .collect();
    let components = mvs
        .iter()
        .map(|mv| [mv.data()[1], mv.data()[2], mv.data()[4]])
        .collect();
    (components, field(&mvs))
}

fn cl3(data: [f64; 8]) -> CausalMultiVector<f64> {
    CausalMultiVector::new(data.to_vec(), Metric::Euclidean(3)).expect("2^n coefficients")
}

// =============================================================================
// inner_product()
// =============================================================================

#[test]
fn test_inner_product_is_the_scalar_part_of_the_product() {
    for n in 0..=3 {
        let metric = Metric::Euclidean(n);
        let (a, b) = (random_mvs(7, 6, metric), random_mvs(29, 6, metric));
        let expected: Vec<_> = a
            .iter()
            .zip(&b)
            .map(|(a, b)| CausalMultiVector::scalar((a * b).data()[0], metric))
            .collect();
        assert_field(&field(&a).inner_product(&field(&b)), &expected);
    }
}

#[test]
fn test_inner_product_of_vectors_is_the_dot_product() {
    let ((a, fa), (b, fb)) = (vectors(7), vectors(29));
    let expected: Vec<_> = a
        .iter()
        .zip(&b)
        .map(|(a, b)| {
            let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            CausalMultiVector::scalar(dot, Metric::Euclidean(3))
        })
        .collect();
    assert_field(&fa.inner_product(&fb), &expected);
}

// =============================================================================
// outer_product()
// =============================================================================

#[test]
fn test_outer_product_adds_the_grades_of_its_factors() {
    // A ∧ B = Σ_rs ⟨⟨A⟩_r ⟨B⟩_s⟩_{r+s}
    for n in 0..=3 {
        let metric = Metric::Euclidean(n);
        let (a, b) = (random_mvs(7, 6, metric), random_mvs(29, 6, metric));
        let expected: Vec<_> = a
            .iter()
            .zip(&b)
            .map(|(a, b)| {
                let mut sum = CausalMultiVector::scalar(0.0, metric);
                for r in 0..=n as u32 {
                    for s in 0..=n as u32 {
                        let product = &a.grade_projection(r) * &b.grade_projection(s);
                        sum = &sum + &product.grade_projection(r + s);
                    }
                }
                sum
            })
            .collect();
        assert_field(&field(&a).outer_product(&field(&b)), &expected);
    }
}

// =============================================================================
// cross()
// =============================================================================

#[test]
fn test_cross_of_vectors_is_the_vector_cross_product() {
    let ((a, fa), (b, fb)) = (vectors(7), vectors(29));
    let expected: Vec<_> = a
        .iter()
        .zip(&b)
        .map(|(a, b)| {
            let x = a[1] * b[2] - a[2] * b[1];
            let y = a[2] * b[0] - a[0] * b[2];
            let z = a[0] * b[1] - a[1] * b[0];
            cl3([0.0, x, y, 0.0, z, 0.0, 0.0, 0.0])
        })
        .collect();
    assert_field(&fa.cross(&fb), &expected);
}

// =============================================================================
// hodge_dual()
// =============================================================================

#[test]
fn test_hodge_dual_multiplies_by_the_inverse_pseudoscalar() {
    // I⁻¹ = -e123 in Cl(3) and -e12 in Cl(2).
    for n in [2, 3] {
        let metric = Metric::Euclidean(n);
        let a = random_mvs(7, 6, metric);
        let inverse = CausalMultiVector::pseudoscalar(metric) * -1.0;
        let expected: Vec<_> = a.iter().map(|a| a * &inverse).collect();
        assert_field(&field(&a).hodge_dual(), &expected);
    }
}

#[test]
fn test_hodge_dual_of_basis_blades() {
    // 1 -> -e123, e1 -> -e23, e12 -> e3, e123 -> 1
    let blade = |i: usize, s: f64| {
        let mut data = [0.0; 8];
        data[i] = s;
        vec![cl3(data); 6]
    };
    assert_field(&field(&blade(0, 1.0)).hodge_dual(), &blade(7, -1.0));
    assert_field(&field(&blade(1, 1.0)).hodge_dual(), &blade(6, -1.0));
    assert_field(&field(&blade(3, 1.0)).hodge_dual(), &blade(4, 1.0));
    assert_field(&field(&blade(7, 1.0)).hodge_dual(), &blade(0, 1.0));
}

#[test]
fn test_double_hodge_dual_negates_in_cl3() {
    // I² = -1, so (A I⁻¹) I⁻¹ = -A for every grade.
    let a = field(&random_mvs(7, 6, Metric::Euclidean(3)));
    assert_eq!(a.hodge_dual().hodge_dual(), -a);
}

#[test]
#[should_panic(expected = "No matrix representation for metric PGA(3)")]
fn test_hodge_dual_of_a_degenerate_metric_panics() {
    let [x, y, z] = SHAPE;
    let data = CausalTensor::<f64>::zeros(&[x, y, z, 4, 4]);
    CausalMultiField::from((data, Metric::PGA(3), DX, SHAPE)).hodge_dual();
}

// =============================================================================
// Mismatched operands
// =============================================================================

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
    test_inner_product_shape_mismatch, test_inner_product_metric_mismatch: inner_product;
    test_outer_product_shape_mismatch, test_outer_product_metric_mismatch: outer_product;
    test_cross_shape_mismatch, test_cross_metric_mismatch: cross;
}

/// Fields on grids of different spacing are not on the same grid.
#[test]
fn test_binary_operations_refuse_a_different_spacing() {
    type Op = fn(&CausalMultiField<f64>, &CausalMultiField<f64>) -> CausalMultiField<f64>;
    let ops: [(&str, Op); 11] = [
        ("add", |a, b| a + b),
        ("sub", |a, b| a - b),
        ("mul", |a, b| a * b),
        ("add owned", |a, b| a.clone() + b.clone()),
        ("sub owned", |a, b| a.clone() - b.clone()),
        ("mul owned", |a, b| a.clone() * b.clone()),
        ("mul mixed", |a, b| a.clone() * b),
        ("inner", |a, b| a.inner_product(b)),
        ("outer", |a, b| a.outer_product(b)),
        ("lie", |a, b| a.commutator_lie(b)),
        ("geometric", |a, b| a.commutator_geometric(b)),
    ];
    let ones = |dx| CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(3), dx).unwrap();
    let (a, b) = (ones(DX), ones([DX[0], DX[1], 2.0 * DX[2]]));
    for (name, op) in ops {
        let _ = op(&a, &a);
        let result = std::panic::catch_unwind(|| op(&a, &b));
        assert!(result.is_err(), "{name}");
    }
}

/// The stored matrices multiply as the algebra does only for a Euclidean metric of dimension 0 to
/// 3. A field built from its carrier with another metric is refused, not computed.
#[test]
fn test_products_refuse_a_metric_without_matrices() {
    type Op = fn(&CausalMultiField<f64>) -> CausalMultiField<f64>;
    let ops: [(&str, Op); 6] = [
        ("mul", |a| a * a),
        ("inner", |a| a.inner_product(a)),
        ("lie", |a| a.commutator_lie(a)),
        ("geometric", |a| a.commutator_geometric(a)),
        ("gradient", |a| a.gradient()),
        ("reversion", |a| a.reversion()),
    ];
    let [x, y, z] = SHAPE;
    let data = CausalTensor::<f64>::zeros(&[x, y, z, 2, 2]);
    let field = |metric| CausalMultiField::from((data.clone(), metric, DX, SHAPE));
    for (name, op) in ops {
        let _ = op(&field(Metric::Euclidean(2)));
        let refused = field(Metric::NonEuclidean(2));
        assert!(std::panic::catch_unwind(|| op(&refused)).is_err(), "{name}");
    }
}

/// A field built from its carrier with a tensor that does not hold one matrix per cell is refused
/// as either operand. The tensors here broadcast, or multiply block by block, without the check.
#[test]
fn test_operations_refuse_a_tensor_of_another_shape() {
    type Op = fn(&CausalMultiField<f64>, &CausalMultiField<f64>) -> CausalMultiField<f64>;
    let sums: [(&str, Op); 2] = [("add", |a, b| a + b), ("sub", |a, b| a.clone() - b.clone())];
    let products: [(&str, Op); 7] = [
        ("mul", |a, b| a * b),
        ("inner", |a, b| a.inner_product(b)),
        ("outer", |a, b| a.outer_product(b)),
        ("lie", |a, b| a.commutator_lie(b)),
        ("geometric", |a, b| a.commutator_geometric(b)),
        ("gradient", |a, _| a.gradient()),
        ("reversion", |a, _| a.reversion()),
    ];
    let refused = |name: &str, op: Op, a: &CausalMultiField<f64>, b: &CausalMultiField<f64>| {
        let panic = std::panic::catch_unwind(|| op(a, b)).expect_err(name);
        let message = panic.downcast_ref::<String>().expect("a formatted message");
        assert!(
            message.contains("Tensor shape mismatch"),
            "{name}: {message}"
        );
    };

    let [x, y, z] = SHAPE;
    let good = CausalMultiField::<f64>::ones(SHAPE, Metric::Euclidean(3), DX).unwrap();
    for shape in [[x, y, z, 1, 1], [x, y, z, 2, 2], [x * y * z, 1, 1, 4, 4]] {
        let data = CausalTensor::<f64>::zeros(&shape);
        let bad = CausalMultiField::from((data, Metric::Euclidean(3), DX, SHAPE));
        for (name, op) in sums {
            refused(name, op, &good, &bad);
            refused(name, op, &bad, &good);
        }
        for (name, op) in products {
            refused(name, op, &bad, &bad);
        }
    }
}
