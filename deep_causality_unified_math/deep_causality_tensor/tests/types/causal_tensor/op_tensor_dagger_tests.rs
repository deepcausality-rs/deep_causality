/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Complex;
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_dagger_real_is_transpose() {
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();
    let d = a.dagger().unwrap();
    assert_eq!(d.shape(), &[3, 2]);
    assert_eq!(d.as_slice(), &[1.0, 4.0, 2.0, 5.0, 3.0, 6.0]);
}

#[test]
fn test_dagger_complex_conjugates() {
    let a = CausalTensor::new(
        vec![
            Complex::new(1.0, 2.0),
            Complex::new(3.0, -4.0),
            Complex::new(0.0, 1.0),
            Complex::new(5.0, 0.0),
        ],
        vec![2, 2],
    )
    .unwrap();
    let d = a.dagger().unwrap();
    assert_eq!(d.as_slice()[0], Complex::new(1.0, -2.0)); // conj(a00)
    assert_eq!(d.as_slice()[1], Complex::new(0.0, -1.0)); // conj(a10)
    assert_eq!(d.as_slice()[2], Complex::new(3.0, 4.0)); // conj(a01)
    assert_eq!(d.as_slice()[3], Complex::new(5.0, 0.0)); // conj(a11)
}

#[test]
fn test_dagger_involution() {
    let a = CausalTensor::new(
        vec![
            Complex::new(1.0, 2.0),
            Complex::new(3.0, -4.0),
            Complex::new(0.0, 1.0),
            Complex::new(5.0, -6.0),
            Complex::new(7.0, 8.0),
            Complex::new(-9.0, 0.5),
        ],
        vec![2, 3],
    )
    .unwrap();
    let dd = a.dagger().unwrap().dagger().unwrap();
    assert_eq!(dd.shape(), a.shape());
    assert_eq!(dd.as_slice(), a.as_slice());
}

#[test]
fn test_dagger_rejects_non_matrix() {
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    assert_eq!(
        a.dagger().unwrap_err(),
        CausalTensorError::DimensionMismatch
    );

    let b = CausalTensor::new(vec![1.0; 8], vec![2, 2, 2]).unwrap();
    assert_eq!(
        b.dagger().unwrap_err(),
        CausalTensorError::DimensionMismatch
    );
}

fn wide() -> CausalTensor<Complex<f64>> {
    CausalTensor::from_shape_fn(&[2, 3], |x| {
        Complex::new(
            (3 * x[0] + x[1]) as f64,
            (5 * x[1]) as f64 - x[0] as f64 - 2.0,
        )
    })
}

/// `(AB)ᴴ = Bᴴ Aᴴ` with rectangular complex factors. The entries are small integers, so both sides
/// are exact.
#[test]
fn test_dagger_reverses_products() {
    let a = wide();
    let b = CausalTensor::from_shape_fn(&[3, 4], |x| {
        Complex::new(x[0] as f64 - 2.0 * x[1] as f64, (7 * x[0] + x[1]) as f64)
    });
    assert_eq!(
        matmul(&a, &b).dagger().unwrap(),
        matmul(&b.dagger().unwrap(), &a.dagger().unwrap())
    );
}

fn matmul(
    a: &CausalTensor<Complex<f64>>,
    b: &CausalTensor<Complex<f64>>,
) -> CausalTensor<Complex<f64>> {
    CausalTensor::from_shape_fn(&[a.shape()[0], b.shape()[1]], |x| {
        (0..a.shape()[1]).fold(Complex::new(0.0, 0.0), |acc, k| {
            acc + a.as_slice()[x[0] * a.shape()[1] + k] * b.as_slice()[k * b.shape()[1] + x[1]]
        })
    })
}

/// The dagger of a transposed view is the entrywise conjugate in the original layout.
#[test]
fn test_dagger_of_a_strided_view() {
    let a = wide();
    let d = a.permute_axes(&[1, 0]).unwrap().dagger().unwrap();
    let conjugated = a.as_slice().iter().map(|z| Complex::new(z.re, -z.im));
    assert_eq!(
        d,
        CausalTensor::new(conjugated.collect(), vec![2, 3]).unwrap()
    );
}

#[test]
fn test_dagger_rejects_each_zero_extent() {
    for shape in [[0, 3], [3, 0], [0, 0]] {
        let empty = CausalTensor::<f64>::new(vec![], shape.to_vec()).unwrap();
        assert_eq!(empty.dagger(), Err(CausalTensorError::EmptyTensor));
    }
}
