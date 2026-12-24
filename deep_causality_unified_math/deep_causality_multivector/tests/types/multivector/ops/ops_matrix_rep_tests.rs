/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_tensor::Tensor;

#[test]
fn test_to_matrix_identity() {
    // Create a scalar multivector (1 + 0*e1 + 0*e2 + 0*e12)
    let metric = Metric::from_signature(2, 0, 0);
    let mv = CausalMultiVector::<f64>::scalar(1.0, metric);

    let matrix = mv.to_matrix();
    let data = matrix.to_vec();

    // Should be 2x2 identity matrix: [[1, 0], [0, 1]]
    assert!((data[0] - 1.0).abs() < 1e-10); // (0,0)
    assert!(data[1].abs() < 1e-10); // (0,1)
    assert!(data[2].abs() < 1e-10); // (1,0)
    assert!((data[3] - 1.0).abs() < 1e-10); // (1,1)
}

#[test]
fn test_from_matrix_identity() {
    let metric = Metric::from_signature(2, 0, 0);

    // Create identity matrix
    let matrix = deep_causality_tensor::CausalTensor::<f64>::from_shape_fn(&[2, 2], |idx| {
        if idx[0] == idx[1] { 1.0 } else { 0.0 }
    });

    let mv = CausalMultiVector::<f64>::from_matrix(matrix, metric);

    // Should be scalar 1
    assert!(
        (mv.data()[0] - 1.0).abs() < 1e-6,
        "Scalar should be 1.0, got {}",
        mv.data()[0]
    );

    // Other components should be small
    for i in 1..4 {
        assert!(
            mv.data()[i].abs() < 1e-6,
            "Component {} should be 0, got {}",
            i,
            mv.data()[i]
        );
    }
}

#[test]
fn test_get_gamma_matrix_identity() {
    let metric = Metric::from_signature(2, 0, 0);
    let mv = CausalMultiVector::<f64>::scalar(1.0, metric);

    // Gamma_0 for blade 0 should be identity
    let gamma = mv.get_gamma_matrix(0);
    let data = gamma.to_vec();

    assert!((data[0] - 1.0).abs() < 1e-10);
    assert!(data[1].abs() < 1e-10);
    assert!(data[2].abs() < 1e-10);
    assert!((data[3] - 1.0).abs() < 1e-10);
}

fn ramp(metric: Metric, first: f64, step: f64) -> CausalMultiVector<f64> {
    let data = (0..1_u32 << metric.dimension())
        .map(|i| first + step * f64::from(i))
        .collect();
    CausalMultiVector::new(data, metric).unwrap()
}

/// In a Euclidean algebra of dimension at most 3 the representation is an algebra homomorphism:
/// it maps the geometric product to the matrix product.
#[test]
fn test_to_matrix_is_a_homomorphism_up_to_three_euclidean_dimensions() {
    for n in 0..=3 {
        let metric = Metric::Euclidean(n);
        let a = ramp(metric, -2.0, 1.0);
        let b = ramp(metric, 5.0, -3.0);
        let of_product = a.geometric_product(&b).to_matrix();
        let product_of = a.to_matrix().matmul(&b.to_matrix()).unwrap();
        // Integer entries: the comparison is exact.
        assert_eq!(of_product, product_of, "Cl({n})");
        assert_eq!(of_product.shape(), &[1 << n.div_ceil(2); 2]);
    }
}

/// The trace projection recovers every coefficient, for odd dimensions (where the matrices span
/// more than the algebra) and for negative signatures as well.
#[test]
fn test_from_matrix_inverts_to_matrix() {
    for metric in [
        Metric::Euclidean(0),
        Metric::Euclidean(1),
        Metric::NonEuclidean(2),
        Metric::Euclidean(3),
        Metric::Minkowski(4),
        Metric::Euclidean(5),
    ] {
        let a = ramp(metric, -2.0, 1.0);
        let back = CausalMultiVector::from_matrix(a.to_matrix(), metric);
        // Powers of two divide small integers exactly.
        assert_eq!(back, a, "{metric:?}");
    }
}

/// The gamma matrix of a blade is the image of that blade, and `to_matrix` is linear in them.
#[test]
fn test_get_gamma_matrix_is_the_image_of_the_blade() {
    let metric = Metric::Euclidean(3);
    let a = ramp(metric, -2.0, 1.0);
    let mut sum = vec![0.0; 16];
    for (blade, coefficient) in a.data().iter().enumerate() {
        let mut data = vec![0.0; 8];
        data[blade] = 1.0;
        let image = CausalMultiVector::new(data, metric).unwrap().to_matrix();
        let gamma = a.get_gamma_matrix(blade);
        assert_eq!(gamma, image, "blade {blade}");
        for (total, entry) in sum.iter_mut().zip(gamma.as_slice()) {
            *total += coefficient * entry;
        }
    }
    assert_eq!(a.to_matrix().as_slice(), sum);
}
