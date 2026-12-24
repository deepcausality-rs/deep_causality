/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, CausalMultiVectorError, Metric, MultiVector};

/// Every trait method on `A = 1 + 2 e1 + 3 e2 + 4 e12` in Cl(2), against values worked out by hand
/// from `e1² = e2² = 1` and `e1 e2 = -e2 e1`.
#[test]
fn test_trait_methods_on_a_full_multivector() {
    type Mv = CausalMultiVector<f64>;
    let metric = Metric::Euclidean(2);
    let mv = |data: [f64; 4]| Mv::new(data.to_vec(), metric).unwrap();
    let a = mv([1.0, 2.0, 3.0, 4.0]);
    let e1 = mv([0.0, 1.0, 0.0, 0.0]);

    assert_eq!(a.grade_projection(0), mv([1.0, 0.0, 0.0, 0.0]));
    assert_eq!(a.grade_projection(1), mv([0.0, 2.0, 3.0, 0.0]));
    assert_eq!(a.reversion(), mv([1.0, 2.0, 3.0, -4.0]));
    assert_eq!(a.squared_magnitude(), 30.0);
    // A I^-1 with I^-1 = -e12
    assert_eq!(a.dual().unwrap(), mv([4.0, 3.0, -2.0, -1.0]));
    assert_eq!(
        MultiVector::geometric_product(&a, &a),
        mv([-2.0, 4.0, 6.0, 8.0])
    );
    assert_eq!(a.outer_product(&a), mv([1.0, 4.0, 6.0, 8.0]));
    assert_eq!(a.inner_product(&a), mv([-2.0, -10.0, 11.0, 4.0]));
    assert_eq!(a.commutator_lie(&e1), mv([0.0, 0.0, -8.0, -6.0]));
    assert_eq!(a.commutator_geometric(&e1), mv([0.0, 0.0, -4.0, -3.0]));
    assert_eq!(a.basis_shift(1), mv([2.0, 3.0, 4.0, 1.0]));
}

#[test]
fn test_inverse() {
    let metric = Metric::Euclidean(2);

    // 1. Scalar inversion
    // 2.0 -> 0.5
    let data_scalar = vec![2.0, 0.0, 0.0, 0.0];
    let mv_scalar = CausalMultiVector::new(data_scalar, metric).unwrap();
    let inv_scalar = mv_scalar.inverse().expect("Scalar should be invertible");
    assert_eq!(inv_scalar.data()[0], 0.5);

    // 2. Vector inversion
    // For Euclidean vector v, v^2 = |v|^2. v^{-1} = v / |v|^2.
    // Let v = e1. |v|^2 = 1. v^{-1} = e1 / 1 = e1.
    let data_vec = vec![0.0, 1.0, 0.0, 0.0]; // e1
    let mv_vec = CausalMultiVector::new(data_vec, metric).unwrap();
    let inv_vec = mv_vec.inverse().expect("Unit vector should be invertible");
    assert_eq!(inv_vec.data(), &[0.0, 1.0, 0.0, 0.0]);

    // 3. Zero vector (not invertible)
    let data_zero = vec![0.0; 4];
    let mv_zero = CausalMultiVector::new(data_zero, metric).unwrap();
    assert_eq!(
        mv_zero.inverse().unwrap_err(),
        CausalMultiVectorError::zero_magnitude()
    );
}

// ============================================================================
// MultiVector trait methods reached through UFCS.
//
// `CausalMultiVector` carries an inherent `inverse` as well, and an inherent method wins
// method resolution. `<CausalMultiVector<f64> as MultiVector<f64>>::inverse` is therefore
// the only way to call the trait impl.
// ============================================================================

/// The trait `inverse` returns the algebraic inverse: A * A^-1 = 1.
#[test]
fn test_trait_inverse_scalar_and_bivector() {
    let metric = Metric::Euclidean(2);

    // The scalar 2 inverts to 1/2.
    let two = CausalMultiVector::new(vec![2.0, 0.0, 0.0, 0.0], metric).unwrap();
    let inv_two = <CausalMultiVector<f64> as MultiVector<f64>>::inverse(&two).unwrap();
    assert_eq!(inv_two.data(), &[0.5, 0.0, 0.0, 0.0]);

    // e12 squares to -1 in the Euclidean plane, so e12^-1 = -e12.
    let e12 = CausalMultiVector::new(vec![0.0, 0.0, 0.0, 1.0], metric).unwrap();
    let inv_e12 = <CausalMultiVector<f64> as MultiVector<f64>>::inverse(&e12).unwrap();
    assert_eq!(inv_e12.data(), &[0.0, 0.0, 0.0, -1.0]);

    let round_trip = e12.geometric_product(&inv_e12);
    assert_eq!(round_trip.data(), &[1.0, 0.0, 0.0, 0.0]);
}

/// The zero multivector has no inverse, and the trait reports it as a zero-magnitude error.
#[test]
fn test_trait_inverse_zero_multivector_is_an_error() {
    let metric = Metric::Euclidean(2);
    let zero = CausalMultiVector::new(vec![0.0; 4], metric).unwrap();

    let err = <CausalMultiVector<f64> as MultiVector<f64>>::inverse(&zero).unwrap_err();

    assert_eq!(err, CausalMultiVectorError::zero_magnitude());
    assert!(
        err.to_string().contains("non-zero magnitude"),
        "unexpected message: {}",
        err
    );
}

/// The scalar 1e-9 has a squared magnitude of 1e-18, below `f64::EPSILON`, and is invertible. The
/// trait method and the inherent method return the same inverse for it.
#[test]
fn test_inverse_accepts_a_squared_magnitude_below_epsilon() {
    let metric = Metric::Euclidean(2);
    let tiny = CausalMultiVector::new(vec![1e-9, 0.0, 0.0, 0.0], metric).unwrap();

    let via_trait = <CausalMultiVector<f64> as MultiVector<f64>>::inverse(&tiny).unwrap();
    let via_inherent = tiny.inverse().unwrap();

    for (label, inv) in [("trait", &via_trait), ("inherent", &via_inherent)] {
        assert!(
            (inv.data()[0] * 1e-9 - 1.0).abs() < 1e-15,
            "{label}: expected 1e9, got {}",
            inv.data()[0]
        );
    }
    assert_eq!(
        via_trait.data(),
        via_inherent.data(),
        "the two entry points must return the same multivector"
    );
}

#[test]
fn test_inverse_is_a_two_sided_inverse_across_metrics() {
    // `A * A^-1 = A^-1 * A = 1`. The versor formula `~A / <A ~A>_0` fails this for general
    // multivectors: for `1 + 2e₁` in Cl(2) it gives `A/5`, whose product with `A` is `1 + 0.8e₁`.
    let cases: Vec<(&str, Metric, Vec<f64>)> = vec![
        (
            "Cl(2) versor",
            Metric::Euclidean(2),
            vec![1.0, 2.0, 0.0, 0.0],
        ),
        (
            "Cl(2) general",
            Metric::Euclidean(2),
            vec![1.0, 2.0, 3.0, 4.0],
        ),
        (
            "Cl(3) general",
            Metric::Euclidean(3),
            (1..=8).map(|i| i as f64).collect(),
        ),
        (
            "Cl(4) general",
            Metric::Euclidean(4),
            (1..=16).map(|i| i as f64).collect(),
        ),
        (
            "Minkowski general",
            Metric::Minkowski(4),
            (1..=16).map(|i| i as f64 * 0.5).collect(),
        ),
        (
            "Cl(5) general",
            Metric::Euclidean(5),
            (1..=32).map(|i| f64::from(i * i % 13) - 5.0).collect(),
        ),
        (
            "mixed signature with a null direction",
            Metric::Generic { p: 1, q: 1, r: 1 },
            vec![5.0, 1.0, -2.0, 3.0, 4.0, -1.0, 2.0, 7.0],
        ),
        (
            "small leading coefficient",
            Metric::Euclidean(4),
            (0..16)
                .map(|i| {
                    if i == 0 {
                        1e-13
                    } else {
                        f64::from(i * i % 7) - 2.0
                    }
                })
                .collect(),
        ),
    ];

    for (label, metric, data) in cases {
        let a = CausalMultiVector::new(data, metric).unwrap();
        let inv = a.inverse().unwrap_or_else(|e| panic!("{label}: {e}"));
        for product in [a.geometric_product(&inv), inv.geometric_product(&a)] {
            for (k, coeff) in product.data().iter().enumerate() {
                let expected = if k == 0 { 1.0 } else { 0.0 };
                assert!(
                    (coeff - expected).abs() < 1e-12,
                    "{label}: blade {k} of the product was {coeff}, must be {expected}"
                );
            }
        }
    }
}

/// `(1 + 2 e1)(-1 + 2 e1) = 4 - 1 = 3`, and scaling the input scales the inverse by the
/// reciprocal, also where the squared magnitude leaves the f64 range.
#[test]
fn test_inverse_of_a_non_versor_at_extreme_scales() {
    let metric = Metric::Euclidean(2);
    for scale in [1e-300_f64, 1e-160, 1.0, 1e160, 1e300] {
        let a = CausalMultiVector::new(vec![scale, 2.0 * scale, 0.0, 0.0], metric).unwrap();
        let inv = a.inverse().unwrap_or_else(|e| panic!("{scale:e}: {e}"));
        for (got, expected) in inv.data().iter().zip([-1.0 / 3.0, 2.0 / 3.0, 0.0, 0.0]) {
            assert!(
                (got * scale - expected).abs() < 1e-15,
                "scale {scale:e}: {got}"
            );
        }
    }
}

#[test]
fn test_a_null_multivector_has_no_inverse() {
    // `1 + e₁` squares to `2(1 + e₁)`; it spans a null direction and the left-multiplication map
    // is singular. So are a light-like vector and the null generator of a projective algebra.
    for (metric, data) in [
        (Metric::Euclidean(2), vec![1.0, 1.0, 0.0, 0.0]),
        (Metric::Minkowski(2), vec![0.0, 1.0, 1.0, 0.0]),
        (Metric::PGA(2), vec![0.0, 1.0, 0.0, 0.0]),
    ] {
        let null = CausalMultiVector::new(data, metric).unwrap();
        let expected = CausalMultiVectorError::zero_magnitude();
        assert_eq!(null.inverse().unwrap_err(), expected, "{metric:?}");
        assert_eq!(
            <CausalMultiVector<f64> as MultiVector<f64>>::inverse(&null).unwrap_err(),
            expected,
            "{metric:?}"
        );
    }
}
