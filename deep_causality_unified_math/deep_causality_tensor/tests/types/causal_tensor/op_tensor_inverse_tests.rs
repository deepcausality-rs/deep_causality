/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algebra::RealField;
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};
use std::fmt::Display;
use std::iter::Sum;

// Helper for comparing floats with a tolerance
fn assert_approx_eq<T>(a: T, b: T, epsilon: T)
where
    T: Display + RealField,
{
    let diff = if a > b { a - b } else { b - a };
    assert!(diff < epsilon, "{} is not approximately equal to {}", a, b);
}

#[test]
fn test_inverse_1x1_matrix() {
    let tensor = CausalTensor::new(vec![2.0f64], vec![1, 1]).unwrap();
    let inverse = tensor.inverse().unwrap();
    assert_eq!(inverse.shape(), &[1, 1]);
    assert_approx_eq(inverse.as_slice()[0], 0.5f64, 1e-9);

    let singular = CausalTensor::new(vec![0.0f64], vec![1, 1]).unwrap();
    let err = singular.inverse().unwrap_err();
    assert_eq!(err, CausalTensorError::SingularMatrix);
}

#[test]
fn test_inverse_2x2_matrix() {
    let tensor = CausalTensor::new(vec![4.0, 7.0, 2.0, 6.0], vec![2, 2]).unwrap();
    // Inverse of [[4, 7], [2, 6]] is (1/10) * [[6, -7], [-2, 4]] = [[0.6, -0.7], [-0.2, 0.4]]
    let expected_inverse = [0.6, -0.7, -0.2, 0.4];

    let inverse = tensor.inverse().unwrap();
    assert_eq!(inverse.shape(), &[2, 2]);
    for (i, expected_val) in expected_inverse.iter().enumerate() {
        assert_approx_eq(inverse.as_slice()[i], *expected_val, 1e-9);
    }

    // Singular 2x2 matrix
    let singular = CausalTensor::new(vec![1.0, 2.0, 2.0, 4.0], vec![2, 2]).unwrap(); // Det = 1*4 - 2*2 = 0
    let err = singular.inverse().unwrap_err();
    assert_eq!(err, CausalTensorError::SingularMatrix);
}

#[test]
fn test_inverse_3x3_matrix() {
    let tensor = CausalTensor::new(
        vec![
            1.0, 2.0, 3.0, //
            0.0, 1.0, 4.0, //
            5.0, 6.0, 0.0, //
        ],
        vec![3, 3],
    )
    .unwrap();
    // Known inverse from wolframalpha or other tools for this matrix
    // [ -24,  18,   5]
    // [  20, -15,  -4]
    // [  -5,   4,   1]
    let expected_inverse = vec![
        -24.0, 18.0, 5.0, //
        20.0, -15.0, -4.0, //
        -5.0, 4.0, 1.0, //
    ];

    let inverse = tensor.inverse().unwrap();
    assert_eq!(inverse.shape(), &[3, 3]);
    for (i, expected_val) in expected_inverse.iter().enumerate() {
        assert_approx_eq(inverse.as_slice()[i], *expected_val, 1e-9);
    }

    // Singular 3x3 matrix (row 2 is sum of row 0 and row 1)
    let singular = CausalTensor::new(
        vec![
            1.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, //
            1.0, 1.0, 0.0, //
        ],
        vec![3, 3],
    )
    .unwrap();
    let err = singular.inverse().unwrap_err();
    assert_eq!(err, CausalTensorError::SingularMatrix);
}

#[test]
fn test_inverse_non_square_matrix_error() {
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();
    let err = tensor.inverse().unwrap_err();
    assert_eq!(err, CausalTensorError::ShapeMismatch);
}

#[test]
fn test_inverse_non_2d_tensor_error() {
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![4]).unwrap(); // 1D tensor
    let err = tensor.inverse().unwrap_err();
    assert_eq!(err, CausalTensorError::DimensionMismatch);

    let tensor_3d = CausalTensor::new(vec![1.0; 8], vec![2, 2, 2]).unwrap(); // 3D tensor
    let err_3d = tensor_3d.inverse().unwrap_err();
    assert_eq!(err_3d, CausalTensorError::DimensionMismatch);
}

#[test]
fn test_inverse_of_the_empty_matrix_is_the_empty_matrix() {
    // The 0x0 matrix is the identity on the zero-dimensional space, so it is invertible and is its
    // own inverse. The shape is preserved, and nothing is delegated to the LU factorisation.
    let empty: CausalTensor<f64> = CausalTensor::new(vec![], vec![0, 0]).unwrap();
    let inv = empty.inverse().unwrap();
    assert_eq!(inv.shape(), &[0, 0]);
    assert!(inv.as_slice().is_empty());

    // Its own inverse: inverting twice returns the same matrix.
    let inv2 = inv.inverse().unwrap();
    assert_eq!(inv2.shape(), empty.shape());
    assert_eq!(inv2.as_slice(), empty.as_slice());
}

#[test]
fn test_inverse_of_a_zero_extent_non_square_shape_is_rejected() {
    // A zero extent does not excuse non-squareness: 0x3 has no inverse and is refused before the
    // empty case is reached.
    let t: CausalTensor<f64> = CausalTensor::new(vec![], vec![0, 3]).unwrap();
    assert_eq!(t.inverse().unwrap_err(), CausalTensorError::ShapeMismatch);
}

/// The largest entry of `|XY − I|`.
fn product_defect<T: RealField + Default>(x: &CausalTensor<T>, y: &CausalTensor<T>) -> T {
    let product = x.matmul(y).unwrap();
    let n = product.shape()[0];
    let mut worst = T::zero();
    for (k, &p) in product.as_slice().iter().enumerate() {
        let expected = if k / n == k % n { T::one() } else { T::zero() };
        if (p - expected).abs() > worst {
            worst = (p - expected).abs();
        }
    }
    worst
}

/// A diagonally dominant, unsymmetric `n × n` matrix times `scale`.
fn dominant<T: RealField + FromPrimitive>(n: usize, scale: f64) -> CausalTensor<T> {
    let scale = T::from_f64(scale).expect("scale is representable");
    CausalTensor::from_shape_fn(&[n, n], |x| {
        let k = (x[0] * n + x[1] + 1) as f64;
        let diagonal = if x[0] == x[1] { n as f64 } else { 0.0 };
        T::from_f64((k * k * 0.7).sin() + diagonal).expect("entry is representable") * scale
    })
}

/// The inverse is two-sided at every scale. The condition number is below 10, so the defect is a
/// small multiple of the precision.
#[test]
fn test_inverse_is_two_sided_over_sizes_scales_and_precisions() {
    fn check<T: RealField + FromPrimitive + Default + Sum>(n: usize, scale: f64) {
        let a = dominant::<T>(n, scale);
        let inv = a.inverse().unwrap();
        let bound = T::epsilon() * T::from_f64(64.0).expect("64 is representable");
        assert!(
            product_defect(&a, &inv) <= bound,
            "A·A⁻¹, n {n}, scale {scale:e}"
        );
        assert!(
            product_defect(&inv, &a) <= bound,
            "A⁻¹·A, n {n}, scale {scale:e}"
        );
    }
    for n in [1, 2, 3, 5, 8] {
        for scale in [1e-150, 1.0, 1e150] {
            check::<f64>(n, scale);
            check::<Float106>(n, scale);
        }
        for scale in [1e-30, 1.0, 1e30] {
            check::<f32>(n, scale);
        }
    }
}

/// A leading zero pivot needs a row exchange, which reappears in the inverse as a column exchange.
#[test]
fn test_inverse_of_a_cyclic_permutation_is_its_transpose() {
    let p = CausalTensor::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0],
        vec![3, 3],
    )
    .unwrap();
    assert_eq!(p.inverse().unwrap(), p.permute_axes(&[1, 0]).unwrap());
}

/// `(Aᵀ)⁻¹ = (A⁻¹)ᵀ` with the transpose taken as a strided view.
#[test]
fn test_inverse_of_a_strided_view() {
    let a = CausalTensor::new(vec![4.0, 7.0, 2.0, 6.0], vec![2, 2]).unwrap();
    let inverse = a.permute_axes(&[1, 0]).unwrap().inverse().unwrap();
    for (got, expected) in inverse.as_slice().iter().zip([0.6, -0.2, -0.7, 0.4]) {
        assert_approx_eq(*got, expected, 1e-15);
    }
}

/// The 4×4 Hilbert matrix has an integer inverse and condition number 1.6e4.
///
/// M.-D. Choi, "Tricks or treats with the Hilbert matrix", Amer. Math. Monthly 90(5), 301-312
/// (1983).
#[test]
fn test_inverse_of_the_hilbert_matrix() {
    let hilbert = CausalTensor::from_shape_fn(&[4, 4], |x| 1.0 / (x[0] + x[1] + 1) as f64);
    #[rustfmt::skip]
    let expected = [
          16.0,  -120.0,   240.0,  -140.0,
        -120.0,  1200.0, -2700.0,  1680.0,
         240.0, -2700.0,  6480.0, -4200.0,
        -140.0,  1680.0, -4200.0,  2800.0,
    ];
    let inverse = hilbert.inverse().unwrap();
    for (got, expected) in inverse.as_slice().iter().zip(expected) {
        // Condition number times precision, relative to the largest entry.
        assert_approx_eq(*got, expected, 1.6e4 * f64::EPSILON * 6480.0);
    }
}
