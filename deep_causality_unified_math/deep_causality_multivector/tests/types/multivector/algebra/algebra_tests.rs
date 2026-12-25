/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::Real;
use deep_causality_multivector::{CausalMultiVector, CausalMultiVectorError, Metric, MultiVector};
use deep_causality_num::Zero;
use deep_causality_num_complex::{Complex, Quaternion};

// Helper for approximate float comparison
const EPSILON: f64 = 1e-9;

// ============================================================================
// Tier 1: The Container (Storage & Linear Combinations) - using f64
// Requirements: AddGroup (Add, Sub, Neg, Zero)
// ============================================================================

#[test]
fn test_zero() {
    let metric = Metric::Euclidean(2);
    let mv_zero = CausalMultiVector::<f64>::zero(metric);
    assert_eq!(mv_zero.data(), &vec![0.0, 0.0, 0.0, 0.0]);
    assert_eq!(mv_zero.metric(), metric);

    let metric_3d = Metric::Euclidean(3);
    let mv_zero_3d = CausalMultiVector::<f64>::zero(metric_3d);
    assert_eq!(mv_zero_3d.data().len(), 8); // 2^3 = 8
    assert!(mv_zero_3d.data().iter().all(|&x| x == 0.0));
}

#[test]
fn test_add() {
    let metric = Metric::Euclidean(2);
    let mv1 = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric).unwrap();
    let mv2 = CausalMultiVector::new(vec![5.0, 6.0, 7.0, 8.0], metric).unwrap();
    let expected = vec![6.0, 8.0, 10.0, 12.0];
    let result = mv1.add(&mv2);
    assert_eq!(result.data(), &expected);
    assert_eq!(result.metric(), metric);
}

#[test]
fn test_add_with_negative_numbers() {
    let metric = Metric::Euclidean(2);
    let mv1 = CausalMultiVector::new(vec![1.0, -2.0, 3.0, -4.0], metric).unwrap();
    let mv2 = CausalMultiVector::new(vec![-5.0, 6.0, -7.0, 8.0], metric).unwrap();
    let expected = vec![-4.0, 4.0, -4.0, 4.0];
    let result = mv1.add(&mv2);
    assert_eq!(result.data(), &expected);
}

#[test]
#[should_panic(expected = "Metric mismatch in add")]
fn test_add_metric_mismatch_panics() {
    let metric1 = Metric::Euclidean(2);
    let metric2 = Metric::Euclidean(3);
    let mv1 = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric1).unwrap();
    let mv2 =
        CausalMultiVector::new(vec![5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0], metric2).unwrap();
    mv1.add(&mv2);
}

#[test]
fn test_sub() {
    let metric = Metric::Euclidean(2);
    let mv1 = CausalMultiVector::new(vec![5.0, 6.0, 7.0, 8.0], metric).unwrap();
    let mv2 = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric).unwrap();
    let expected = vec![4.0, 4.0, 4.0, 4.0];
    let result = mv1.sub(&mv2);
    assert_eq!(result.data(), &expected);
    assert_eq!(result.metric(), metric);
}

#[test]
fn test_sub_resulting_in_negative_numbers() {
    let metric = Metric::Euclidean(2);
    let mv1 = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric).unwrap();
    let mv2 = CausalMultiVector::new(vec![5.0, 6.0, 7.0, 8.0], metric).unwrap();
    let expected = vec![-4.0, -4.0, -4.0, -4.0];
    let result = mv1.sub(&mv2);
    assert_eq!(result.data(), &expected);
}

#[test]
#[should_panic(expected = "Metric mismatch in sub")]
fn test_sub_metric_mismatch_panics() {
    let metric1 = Metric::Euclidean(2);
    let metric2 = Metric::Euclidean(3);
    let mv1 = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric1).unwrap();
    let mv2 =
        CausalMultiVector::new(vec![5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0], metric2).unwrap(); // Different dimension
    mv1.sub(&mv2);
}

// ============================================================================
// Tier 2: The Vector Space (Scaling) - using f64
// Requirements: Module<S> (Vector Space over Scalar S)
// ============================================================================

#[test]
fn test_scale_positive_scalar() {
    let metric = Metric::Euclidean(2);
    let mv = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric).unwrap();
    let scalar = 2.0f64;
    let expected = vec![2.0, 4.0, 6.0, 8.0];
    let result = mv.scale(scalar);
    assert_eq!(result.data(), &expected);
}

#[test]
fn test_scale_negative_scalar() {
    let metric = Metric::Euclidean(2);
    let mv = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric).unwrap();
    let scalar = -1.0f64;
    let expected = vec![-1.0, -2.0, -3.0, -4.0];
    let result = mv.scale(scalar);
    assert_eq!(result.data(), &expected);
}

#[test]
fn test_scale_zero_scalar() {
    let metric = Metric::Euclidean(2);
    let mv = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], metric).unwrap();
    let scalar = 0.0f64;
    let expected = vec![0.0, 0.0, 0.0, 0.0];
    let result = mv.scale(scalar);
    assert_eq!(result.data(), &expected);
}

#[test]
fn test_normalize_non_zero_multivector() {
    let metric = Metric::Euclidean(1); // G(1) -> e0^2 = 1
    let mv = CausalMultiVector::new(vec![0.0, 3.0], metric).unwrap(); // A vector 3e1
    let result = mv.normalize();
    // Magnitude of 3e1 is 3. Normalized should be 1e1
    assert!((result.data()[1] - 1.0).abs() < EPSILON);
    assert!((result.squared_magnitude() - 1.0).abs() < EPSILON); // Check unit magnitude
}

#[test]
fn test_normalize_zero_multivector() {
    let metric = Metric::Euclidean(2);
    let mv = CausalMultiVector::new(vec![0.0, 0.0, 0.0, 0.0], metric).unwrap();
    let result = mv.normalize();
    // Normalizing a zero vector should return itself
    assert_eq!(result.data(), &vec![0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn test_normalize_scalar() {
    let metric = Metric::Euclidean(0); // Scalar only
    let mv = CausalMultiVector::new(vec![5.0], metric).unwrap();
    let result = mv.normalize();
    assert!((result.data()[0] - 1.0).abs() < EPSILON);
    assert!((result.squared_magnitude() - 1.0).abs() < EPSILON);
}

#[test]
fn test_normalize_with_negative_components() {
    let metric = Metric::Euclidean(1);
    let mv = CausalMultiVector::new(vec![0.0, -4.0], metric).unwrap(); // -4e1
    let result = mv.normalize();
    assert!((result.data()[1] - (-1.0)).abs() < EPSILON);
    assert!((result.squared_magnitude() - 1.0).abs() < EPSILON);
}

// ============================================================================
// Tier 3: The Standard Clifford Algebra (Commutative Coefficients) - using f64
// Requirements: Field (Commutative Ring + Division)
// ============================================================================

#[test]
fn test_commutator_scalars() {
    let metric = Metric::Euclidean(0);
    let mv1 = CausalMultiVector::new(vec![5.0], metric).unwrap();
    let mv2 = CausalMultiVector::new(vec![3.0], metric).unwrap();
    // [A, B] = AB - BA. For scalars, AB = BA, so commutator is 0.
    let result = mv1.commutator(&mv2);
    assert!((result.data()[0]).abs() < EPSILON);
}

#[test]
fn test_commutator_vectors_euclidean() {
    let metric = Metric::Euclidean(2); // e1^2=1, e2^2=1
    let mv_e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], metric).unwrap(); // e1
    let mv_e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], metric).unwrap(); // e2

    // For euclidean vectors, e_i e_j = e_ij (i!=j) and e_j e_i = -e_ij
    // So [e1, e2] = e1e2 - e2e1 = e12 - (-e12) = 2e12
    let result = mv_e1.commutator(&mv_e2);
    assert!((result.data()[3] - 2.0).abs() < EPSILON); // e12 component
    assert!((result.data()[0]).abs() < EPSILON);
    assert!((result.data()[1]).abs() < EPSILON);
    assert!((result.data()[2]).abs() < EPSILON);
}

#[test]
fn test_inverse_scalar_non_zero() {
    let metric = Metric::Euclidean(0);
    let mv = CausalMultiVector::new(vec![2.0], metric).unwrap();
    let result = mv.inverse().unwrap();
    assert!((result.data()[0] - 0.5).abs() < EPSILON);
}

#[test]
fn test_inverse_scalar_zero_error() {
    let metric = Metric::Euclidean(0);
    let mv = CausalMultiVector::new(vec![0.0], metric).unwrap();
    let err = mv.inverse().unwrap_err();
    assert_eq!(err, CausalMultiVectorError::zero_magnitude());
}

#[test]
fn test_inverse_vector_euclidean() {
    let metric = Metric::Euclidean(1); // e1^2 = 1
    let mv_e1 = CausalMultiVector::new(vec![0.0, 2.0], metric).unwrap(); // 2e1
    // (2e1)^-1 = (1/2)e1 (because e1^2 = 1)
    let result = mv_e1.inverse().unwrap();
    assert!((result.data()[1] - 0.5).abs() < EPSILON);
}

#[test]
fn test_inverse_bivector_euclidean() {
    let metric = Metric::Euclidean(2); // e1^2=1, e2^2=1 -> e12^2 = -1
    let mv_e12 = CausalMultiVector::new(vec![0.0, 0.0, 0.0, 2.0], metric).unwrap(); // 2e12
    // (2e12)^-1 = (1/2) * e12 / (e12^2) = (1/2) * e12 / -1 = (-1/2)e12
    let result = mv_e12.inverse().unwrap();
    assert!((result.data()[3] - (-0.5)).abs() < EPSILON);
}

#[test]
fn test_geometric_product_scalars() {
    let metric = Metric::Euclidean(0);
    let mv1 = CausalMultiVector::new(vec![2.0], metric).unwrap();
    let mv2 = CausalMultiVector::new(vec![3.0], metric).unwrap();
    let result = mv1.geometric_product(&mv2);
    assert_eq!(result.data(), &vec![6.0]);
}

#[test]
fn test_geometric_product_e1_e2_euclidean() {
    let metric = Metric::Euclidean(2); // e1^2=1, e2^2=1
    let mv_e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], metric).unwrap(); // e1
    let mv_e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], metric).unwrap(); // e2
    // e1 * e2 = e12
    let result = mv_e1.geometric_product(&mv_e2);
    assert!((result.data()[3] - 1.0).abs() < EPSILON); // e12 component
    assert_eq!(result.data().iter().filter(|&&x| x != 0.0).count(), 1);
}

#[test]
fn test_geometric_product_e1_e1_euclidean() {
    let metric = Metric::Euclidean(2); // e1^2=1
    let mv_e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], metric).unwrap(); // e1
    // e1 * e1 = 1
    let result = mv_e1.geometric_product(&mv_e1);
    assert!((result.data()[0] - 1.0).abs() < EPSILON); // scalar component
    assert_eq!(result.data().iter().filter(|&&x| x != 0.0).count(), 1);
}

#[test]
fn test_geometric_product_complex_case() {
    // (1 + 2e1) * (3 + 4e2) in G(2) Euclidean
    // = 3 + 4e2 + 6e1 + 8e1e2
    let metric = Metric::Euclidean(2);
    let mv1 = CausalMultiVector::new(vec![1.0, 2.0, 0.0, 0.0], metric).unwrap(); // 1 + 2e1
    let mv2 = CausalMultiVector::new(vec![3.0, 0.0, 4.0, 0.0], metric).unwrap(); // 3 + 4e2

    let result = mv1.geometric_product(&mv2);
    // Scalar: 1*3 = 3
    // e1: 2*3 = 6
    // e2: 1*4 = 4
    // e12: 2*4 = 8
    let expected_data = [3.0, 6.0, 4.0, 8.0];

    for (i, &expected_val) in expected_data.iter().enumerate() {
        assert!((result.data()[i] - expected_val).abs() < EPSILON);
    }
}

// ============================================================================
// Tier 4: The Generalized Algebra (Non-Commutative Coefficients) - using Complex<f64>
// Requirements: Ring (associative via MulMonoid; no commutativity guaranteed)
// ============================================================================

#[test]
fn test_geometric_product_general_scalars_complex() {
    let metric = Metric::Euclidean(0);
    let mv1 = CausalMultiVector::new(vec![Complex::new(2.0, 1.0)], metric).unwrap(); // 2+i
    let mv2 = CausalMultiVector::new(vec![Complex::new(3.0, 2.0)], metric).unwrap(); // 3+2i
    // (2+i) * (3+2i) = 6 + 4i + 3i - 2 = 4 + 7i
    let expected = Complex::new(4.0, 7.0);

    let result = mv1.geometric_product_general(&mv2);
    assert!((result.data()[0].re - expected.re).abs() < EPSILON);
    assert!((result.data()[0].im - expected.im).abs() < EPSILON);
}

#[test]
fn test_geometric_product_general_e1_e2_euclidean_complex() {
    let metric = Metric::Euclidean(2); // e1^2=1, e2^2=1
    let mv_e1 = CausalMultiVector::new(
        vec![
            Complex::zero(),
            Complex::new(1.0, 0.0),
            Complex::zero(),
            Complex::zero(),
        ],
        metric,
    )
    .unwrap(); // e1
    let mv_e2 = CausalMultiVector::new(
        vec![
            Complex::zero(),
            Complex::zero(),
            Complex::new(1.0, 0.0),
            Complex::zero(),
        ],
        metric,
    )
    .unwrap(); // e2
    // e1 * e2 = e12 (coefficients are 1.0, so same as regular GP)
    let result = mv_e1.geometric_product_general(&mv_e2);
    assert!((result.data()[3].re - 1.0).abs() < EPSILON); // e12 component
    assert!((result.data()[3].im).abs() < EPSILON);
    assert_eq!(
        result
            .data()
            .iter()
            .filter(|&&x| x != Complex::zero())
            .count(),
        1
    );
}

#[test]
fn test_geometric_product_general_complex_case_complex_coefficients() {
    let metric = Metric::Euclidean(2);
    // (C1 + C2 * e1) * (C3 + C4 * e2)
    // C1=1+i, C2=2-i, C3=3+2i, C4=1-2i
    let c1 = Complex::new(1.0, 1.0);
    let c2 = Complex::new(2.0, -1.0);
    let c3 = Complex::new(3.0, 2.0);
    let c4 = Complex::new(1.0, -2.0);

    let mv1 =
        CausalMultiVector::new(vec![c1, c2, Complex::zero(), Complex::zero()], metric).unwrap(); // (1+i) + (2-i)e1
    let mv2 =
        CausalMultiVector::new(vec![c3, Complex::zero(), c4, Complex::zero()], metric).unwrap(); // (3+2i) + (1-2i)e2

    let result = mv1.geometric_product_general(&mv2);

    // Scalar part: C1*C3 = (1+i)*(3+2i) = 3+2i+3i-2 = 1+5i
    let expected_scalar = Complex::new(1.0, 5.0);
    assert!((result.data()[0].re - expected_scalar.re).abs() < EPSILON);
    assert!((result.data()[0].im - expected_scalar.im).abs() < EPSILON);

    // e1 part: C2*C3 = (2-i)*(3+2i) = 6+4i-3i+2 = 8+i
    let expected_e1 = Complex::new(8.0, 1.0);
    assert!((result.data()[1].re - expected_e1.re).abs() < EPSILON);
    assert!((result.data()[1].im - expected_e1.im).abs() < EPSILON);

    // e2 part: C1*C4 = (1+i)*(1-2i) = 1-2i+i+2 = 3-i
    let expected_e2 = Complex::new(3.0, -1.0);
    assert!((result.data()[2].re - expected_e2.re).abs() < EPSILON);
    assert!((result.data()[2].im - expected_e2.im).abs() < EPSILON);

    // e12 part: C2*C4 = (2-i)*(1-2i) = 2-4i-i-2 = -5i
    let expected_e12 = Complex::new(0.0, -5.0);
    assert!((result.data()[3].re - expected_e12.re).abs() < EPSILON);
    assert!((result.data()[3].im - expected_e12.im).abs() < EPSILON);
}

#[test]
#[should_panic(expected = "Metric mismatch")]
fn test_geometric_product_general_metric_mismatch_panics() {
    let metric1 = Metric::Euclidean(2);
    let metric2 = Metric::Euclidean(3);
    let mv1 = CausalMultiVector::new(vec![Complex::new(1.0, 0.0); 4], metric1).unwrap();
    let mv2 = CausalMultiVector::new(vec![Complex::new(1.0, 0.0); 8], metric2).unwrap();

    mv1.geometric_product_general(&mv2);
}

// Additional test for geometric_product_general for sign > 0 and sign < 0
#[test]
fn test_geometric_product_general_sign_handling() {
    let metric = Metric::Euclidean(2); // e1^2=1, e2^2=1, e12^2 = -1
    let c = Complex::new(1.0, 1.0); // 1+i
    let mv_e1 = CausalMultiVector::new(
        vec![Complex::zero(), c, Complex::zero(), Complex::zero()],
        metric,
    )
    .unwrap(); // (1+i)e1
    let mv_e2 = CausalMultiVector::new(
        vec![Complex::zero(), Complex::zero(), c, Complex::zero()],
        metric,
    )
    .unwrap(); // (1+i)e2

    let result = mv_e1.geometric_product_general(&mv_e2);
    // Expected result: (1+i)e1 * (1+i)e2 = (1+i)*(1+i)e12 = (1+2i-1)e12 = 2ie12
    let expected_e12 = Complex::new(0.0, 2.0);

    assert!((result.data()[3].re - expected_e12.re).abs() < EPSILON);
    assert!((result.data()[3].im - expected_e12.im).abs() < EPSILON);

    // Now test a product that results in a negative sign in basis_product, like e2 * e1 = -e12
    let result_rev = mv_e2.geometric_product_general(&mv_e1);
    // Expected result: (1+i)e2 * (1+i)e1 = (1+i)*(1+i)(-e12) = -2ie12
    let expected_e12_rev = Complex::new(0.0, -2.0);

    assert!((result_rev.data()[3].re - expected_e12_rev.re).abs() < EPSILON);
    assert!((result_rev.data()[3].im - expected_e12_rev.im).abs() < EPSILON);
}

#[test]
#[should_panic(expected = "out of range")]
fn test_geometric_product_general_short_rhs_panics() {
    let metric = Metric::Euclidean(2);
    let full = CausalMultiVector::new(vec![1.0; 4], metric).unwrap();
    let short = CausalMultiVector::unchecked(vec![1.0; 3], metric);
    full.geometric_product_general(&short);
}

/// Quaternion coefficients do not commute: `(i e1)(j e2) = (ij) e12 = k e12`, while
/// `(j e2)(i e1) = (ji)(e2 e1) = (-k)(-e12) = k e12`.
#[test]
fn test_geometric_product_general_keeps_the_order_of_the_coefficients() {
    let metric = Metric::Euclidean(2);
    let zero = Quaternion::new(0.0, 0.0, 0.0, 0.0);
    let i = Quaternion::new(0.0, 1.0, 0.0, 0.0);
    let j = Quaternion::new(0.0, 0.0, 1.0, 0.0);
    let k = Quaternion::new(0.0, 0.0, 0.0, 1.0);
    let a = CausalMultiVector::new(vec![zero, i, zero, zero], metric).unwrap();
    let b = CausalMultiVector::new(vec![zero, zero, j, zero], metric).unwrap();

    assert_eq!(
        a.geometric_product_general(&b).data(),
        &[zero, zero, zero, k]
    );
    assert_eq!(
        b.geometric_product_general(&a).data(),
        &[zero, zero, zero, k]
    );
}

/// Normalization depends on the direction only, down to and up to the ends of the f64 range.
#[test]
fn test_normalize_is_independent_of_the_scale() {
    // |3 e1 + 4 e2|² = 25 in Cl(2); |5 e0 + 3 e1|² = 16 in signature (+ -).
    for (metric, coefficients, norm) in [
        (Metric::Euclidean(2), [0.0, 3.0, 4.0, 0.0], 5.0),
        (Metric::Minkowski(2), [0.0, 5.0, 3.0, 0.0], 4.0),
    ] {
        for scale in [1e-310, 1e-200, 1e-9, 1.0, 1e9, 1e200, 1e307] {
            let mv =
                CausalMultiVector::new(coefficients.map(|c| c * scale).to_vec(), metric).unwrap();
            for (got, c) in mv.normalize().data().iter().zip(coefficients) {
                // Subnormal input at 1e-310 carries about 13 digits.
                assert!(
                    (got - c / norm).abs() < 1e-12,
                    "{metric:?} at scale {scale:e}: {got} against {}",
                    c / norm
                );
            }
        }
    }
}

/// No real factor gives a null or a negative-square multivector unit magnitude, so both come back
/// unchanged, whatever their scale.
#[test]
fn test_normalize_returns_null_and_negative_multivectors_unchanged() {
    for data in [
        vec![0.0, 1.0, 1.0, 0.0],
        vec![0.0, 1e6, 1e6, 0.0],
        vec![0.0, 1.0, 2.0, 0.0],
        vec![0.0, 1e-9, 1e-8, 0.0],
    ] {
        let mv = CausalMultiVector::new(data, Metric::Minkowski(2)).unwrap();
        assert_eq!(mv.normalize(), mv);
    }
}

// ============================================================================
// Spatial helpers: x, y, z at indices 2, 3, 4
// ============================================================================

fn spatial(v: [f64; 3]) -> CausalMultiVector<f64> {
    // Every other coefficient is non-zero, so a read from a wrong index changes the result.
    let mut data = vec![100.0; 16];
    data[2..5].copy_from_slice(&v);
    CausalMultiVector::new(data, Metric::Lorentzian(4)).unwrap()
}

#[test]
fn test_euclidean_magnitude_3d() {
    let v = spatial([2.0, -3.0, 6.0]);
    assert_eq!(v.euclidean_squared_magnitude_3d(), 49.0);
    assert_eq!(v.euclidean_magnitude_3d(), 7.0);
    // Without the components at indices 2 to 4 the magnitude is zero.
    let line = CausalMultiVector::new(vec![5.0, 7.0], Metric::Euclidean(1)).unwrap();
    assert_eq!(line.euclidean_squared_magnitude_3d(), 0.0);
}

#[test]
fn test_euclidean_cross_product_3d() {
    let (a, b) = (spatial([1.0, 2.0, 3.0]), spatial([-4.0, 5.0, 7.0]));
    let cross = a.euclidean_cross_product_3d(&b);
    // (2*7 - 3*5, 3*(-4) - 1*7, 1*5 - 2*(-4))
    let mut expected = vec![0.0; 16];
    expected[2..5].copy_from_slice(&[-1.0, -19.0, 13.0]);
    assert_eq!(cross.data(), &expected);
    assert_eq!(cross.metric(), Metric::Lorentzian(4));
    // Lagrange: |a x b|² = |a|² |b|² - (a.b)² = 14 * 90 - 27²
    assert_eq!(cross.euclidean_squared_magnitude_3d(), 531.0);
}

/// The norm of finite coefficients can exceed the range of the scalar; the direction does not.
#[test]
fn test_normalize_when_the_norm_overflows() {
    use deep_causality_multivector::MultiVectorL2Norm;
    let mv = |c: f64| CausalMultiVector::new(vec![c; 4], Metric::Euclidean(2)).unwrap();
    let big = mv(f64::MAX);
    assert!(big.norm_l2().is_infinite());
    for unit in [big.normalize(), big.normalize_l2()] {
        for c in unit.data() {
            assert!((c - 0.5).abs() < 1e-15, "{c}");
        }
    }
    // An infinite coefficient has no direction to keep.
    let infinite = mv(f64::INFINITY).normalize_l2();
    assert!(infinite.data().iter().all(|c| !c.is_normal()));
}

#[test]
fn test_constructors_refuse_an_algebra_beyond_the_pointer_width() {
    for dim in [usize::BITS as usize, usize::BITS as usize + 1] {
        let metric = Metric::Euclidean(dim);
        type Make = fn(Metric) -> CausalMultiVector<f64>;
        let constructors: [Make; 3] = [
            CausalMultiVector::zero,
            CausalMultiVector::pseudoscalar,
            |metric| CausalMultiVector::scalar(1.0, metric),
        ];
        for make in constructors {
            let panic = std::panic::catch_unwind(|| make(metric)).unwrap_err();
            let message = panic.downcast_ref::<String>().cloned();
            let message = message.or(panic.downcast_ref::<&str>().map(|s| s.to_string()));
            assert_eq!(
                message.as_deref(),
                Some("the number of basis blades exceeds the range of usize")
            );
        }
    }
}
