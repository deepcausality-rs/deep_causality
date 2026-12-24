/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_multivector::MultiVectorL2Norm;
use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_num_complex::Complex;

#[test]
fn test_real_norm_l2() {
    let data = vec![0.0, 3.0, 4.0, 0.0];
    let mv = CausalMultiVector::new(data, Metric::Euclidean(2)).unwrap();
    let norm = mv.norm_l2();
    assert_eq!(norm, 5.0);
}

#[test]
fn test_real_normalize_l2() {
    let data = vec![0.0, 3.0, 4.0, 0.0];
    let mv = CausalMultiVector::new(data, Metric::Euclidean(2)).unwrap();
    let normalized_mv = mv.normalize_l2();

    let expected_data: Vec<f64> = vec![0.0, 0.6, 0.8, 0.0];

    // Compare elements with tolerance instead of strict equality
    let tolerance = 1e-9;
    for (val, expected) in normalized_mv.data().iter().zip(expected_data.iter()) {
        assert!(
            (val - expected).abs() < tolerance,
            "Mismatch: {} != {}",
            val,
            expected
        );
    }

    // The norm of the normalized vector should be 1.0
    let norm: f64 = normalized_mv.norm_l2();
    assert!((norm - 1.0f64).abs() < tolerance);
}

#[test]
fn test_real_normalize_l2_zero_vector() {
    let data = vec![0.0, 0.0, 0.0, 0.0];
    let mv = CausalMultiVector::new(data.clone(), Metric::Euclidean(2)).unwrap();
    let normalized_mv = mv.normalize_l2();
    assert_eq!(normalized_mv.data(), &data);
    assert_eq!(normalized_mv.norm_l2(), 0.0);
}

#[test]
fn test_complex_norm_l2() {
    let data = vec![
        Complex::new(3.0, 4.0), // |c|^2 = 25
        Complex::new(0.0, 0.0),
    ];
    let mv = CausalMultiVector::new(data, Metric::Euclidean(1)).unwrap();
    let norm = mv.norm_l2();
    assert_eq!(norm, 5.0);
}

#[test]
fn test_complex_normalize_l2() {
    let data = vec![
        Complex::new(3.0, 4.0), // norm is 5.0
        Complex::new(0.0, 0.0),
        Complex::new(0.0, -3.0), // norm is 3.0
        Complex::new(4.0, 0.0),  // norm is 4.0
    ];
    // Total norm_sq = 25 + 0 + 9 + 16 = 50. Norm = sqrt(50)
    let mv = CausalMultiVector::new(data, Metric::Euclidean(2)).unwrap();
    let normalized_mv = mv.normalize_l2();

    let norm: f32 = normalized_mv.norm_l2();
    assert!((norm - 1.0).abs() < 1e-9, "Norm is {}", norm);

    let norm_sqrt_50 = 50.0f32.sqrt();
    let expected_data = [
        Complex::new(3.0 / norm_sqrt_50, 4.0 / norm_sqrt_50),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, -3.0 / norm_sqrt_50),
        Complex::new(4.0 / norm_sqrt_50, 0.0),
    ];

    for (a, b) in normalized_mv.data().iter().zip(expected_data.iter()) {
        assert!((a.re - b.re).abs() < 1e-9);
        assert!((a.im - b.im).abs() < 1e-9);
    }
}

#[test]
fn test_complex_normalize_l2_zero_vector() {
    let data = vec![
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
    ];
    let mv = CausalMultiVector::new(data.clone(), Metric::Euclidean(2)).unwrap();
    let normalized_mv = mv.normalize_l2();
    assert_eq!(normalized_mv.data(), &data);
    assert_eq!(normalized_mv.norm_l2(), 0.0);
}

/// The norm reads the coefficients only: signature and grade play no part.
#[test]
fn test_norm_l2_does_not_depend_on_the_metric() {
    for metric in [
        Metric::Euclidean(2),
        Metric::NonEuclidean(2),
        Metric::Minkowski(2),
        Metric::PGA(2),
    ] {
        // 1 + 4 + 16 + 100 = 121
        let mv = CausalMultiVector::new(vec![1.0, -2.0, 4.0, 10.0], metric).unwrap();
        assert!((mv.norm_l2() - 11.0_f64).abs() < 1e-14, "{metric:?}");
    }
}

/// The normalized coefficients are those of the direction, from subnormal to nearly infinite
/// input. The reciprocal of the norm is not representable at the smallest scale.
#[test]
fn test_normalize_l2_across_the_exponent_range() {
    for scale in [1e-310_f64, 1e-300, 1.0, 1e300] {
        let real =
            CausalMultiVector::new(vec![0.0, 3.0 * scale, -4.0 * scale, 0.0], Metric::PGA(2))
                .unwrap()
                .normalize_l2();
        for (got, want) in real.data().iter().zip([0.0, 0.6, -0.8, 0.0]) {
            // A value near 1e-310 carries about 13 digits.
            assert!((got - want).abs() < 1e-12, "scale {scale:e}: {got} {want}");
        }

        let complex = CausalMultiVector::new(
            vec![
                Complex::new(2.0 * scale, -3.0 * scale),
                Complex::new(0.0, 6.0 * scale),
            ],
            Metric::Euclidean(1),
        )
        .unwrap()
        .normalize_l2();
        let want = [
            Complex::new(2.0 / 7.0, -3.0 / 7.0),
            Complex::new(0.0, 6.0 / 7.0),
        ];
        for (got, want) in complex.data().iter().zip(want) {
            assert!((got.re - want.re).abs() < 1e-12, "scale {scale:e}");
            assert!((got.im - want.im).abs() < 1e-12, "scale {scale:e}");
        }
    }
}
