/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_tensor::{CausalTensor, CausalTensorError, CausalTensorMathExt, Tensor};

const TOLERANCE: f64 = 1e-12;

#[test]
fn test_log_nat() {
    let data = vec![1.0f64, std::f64::consts::E, 10.0f64];
    let tensor = CausalTensor::new(data, vec![3]).unwrap();
    let log_tensor = tensor.log_nat().unwrap();

    let expected = [0.0f64, 1.0f64, std::f64::consts::LN_10];
    log_tensor
        .as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(&a, &b)| assert!((a - b).abs() < TOLERANCE));
}

#[test]
fn test_log_nat_special_values() {
    let data = vec![0.0f64, -1.0f64];
    let tensor = CausalTensor::new(data, vec![2]).unwrap();
    let log_tensor = tensor.log_nat().unwrap();
    let slice: &[f64] = log_tensor.as_slice();

    assert!(slice[0].is_infinite() && slice[0].is_sign_negative()); // log(0) = -inf
    assert!(slice[1].is_nan()); // log(-1) = NaN
}

#[test]
fn test_log_nat_empty() {
    let tensor: CausalTensor<f64> = CausalTensor::new(vec![], vec![2, 0]).unwrap();
    let result = tensor.log_nat().unwrap();
    assert_eq!(result.shape(), &[2, 0]);
}

#[test]
fn test_log2() {
    let data = vec![1.0f64, 2.0f64, 8.0f64, 16.0f64];
    let tensor = CausalTensor::new(data, vec![4]).unwrap();
    let log_tensor = tensor.log2().unwrap();

    let expected = [0.0f64, 1.0f64, 3.0f64, 4.0f64];
    log_tensor
        .as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(&a, &b)| assert!((a - b).abs() < TOLERANCE));
}

#[test]
fn test_log2_special_values() {
    let data = vec![0.0f64, -1.0f64];
    let tensor = CausalTensor::new(data, vec![2]).unwrap();
    let log_tensor = tensor.log2().unwrap();
    let slice: &[f64] = log_tensor.as_slice();

    assert!(slice[0].is_infinite() && slice[0].is_sign_negative()); // log2(0) = -inf
    assert!(slice[1].is_nan()); // log2(-1) = NaN
}

#[test]
fn test_log2_empty() {
    let tensor: CausalTensor<f64> = CausalTensor::new(vec![], vec![2, 0]).unwrap();
    let result = tensor.log2().unwrap();
    assert_eq!(result.shape(), &[2, 0]);
}

#[test]
fn test_log10() {
    let data = vec![1.0f64, 10.0f64, 100.0f64];
    let tensor = CausalTensor::new(data, vec![3]).unwrap();
    let log_tensor = tensor.log10().unwrap();

    let expected = [0.0f64, 1.0f64, 2.0f64];
    log_tensor
        .as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(&a, &b)| assert!((a - b).abs() < TOLERANCE));
}

#[test]
fn test_log10_special_values() {
    let data = vec![0.0f64, -1.0f64];
    let tensor = CausalTensor::new(data, vec![2]).unwrap();
    let log_tensor = tensor.log10().unwrap();
    let slice: &[f64] = log_tensor.as_slice();

    assert!(slice[0].is_infinite() && slice[0].is_sign_negative()); // log10(0) = -inf
    assert!(slice[1].is_nan()); // log10(-1) = NaN
}

#[test]
fn test_log10_empty() {
    let tensor: CausalTensor<f64> = CausalTensor::new(vec![], vec![2, 0]).unwrap();
    let result = tensor.log10().unwrap();
    assert_eq!(result.shape(), &[2, 0]);
}

#[test]
fn test_surd_log2() {
    let data = vec![1.0f64, 2.0f64, 0.0f64, 16.0f64];
    let tensor = CausalTensor::new(data, vec![4]).unwrap();
    let log_tensor = tensor.surd_log2().unwrap();

    let expected = [0.0f64, 1.0f64, 0.0f64, 4.0f64];
    log_tensor
        .as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(&a, &b)| assert!((a - b).abs() < TOLERANCE));
}

#[test]
fn test_surd_log2_special_values() {
    let data = vec![0.0f64, -1.0f64];
    let tensor = CausalTensor::new(data, vec![2]).unwrap();
    let log_tensor = tensor.surd_log2().unwrap();
    let slice: &[f64] = log_tensor.as_slice();

    assert_eq!(slice[0], 0.0f64); // surd_log2(0) = 0
    assert!(slice[1].is_nan()); // surd_log2(-1) = NaN
}

#[test]
fn test_surd_log2_empty() {
    let tensor: CausalTensor<f64> = CausalTensor::new(vec![], vec![2, 0]).unwrap();
    let result = tensor.surd_log2().unwrap();
    assert_eq!(result.shape(), &[2, 0]);
}

#[test]
fn test_safe_div_normal() {
    let a = CausalTensor::new(vec![4.0f64, 9.0f64, 0.0f64], vec![3]).unwrap();
    let b = CausalTensor::new(vec![2.0f64, 3.0f64, 0.0f64], vec![3]).unwrap();
    let result = a.safe_div(&b).unwrap();
    assert_eq!(result.as_slice(), &[2.0f64, 3.0f64, 0.0f64]);
}

#[test]
fn test_safe_div_broadcast() {
    let a = CausalTensor::new(vec![4.0f64, 8.0f64, 12.0f64], vec![3]).unwrap();
    let b_scalar = CausalTensor::new(vec![2.0f64], vec![1]).unwrap();
    let result = a.safe_div(&b_scalar).unwrap();
    assert_eq!(result.as_slice(), &[2.0f64, 4.0f64, 6.0f64]);
}

#[test]
fn test_safe_div_zero_by_zero() {
    let a = CausalTensor::new(vec![0.0f64], vec![1]).unwrap();
    let b = CausalTensor::new(vec![0.0f64], vec![1]).unwrap();
    let result = a.safe_div(&b).unwrap();
    assert_eq!(result.as_slice(), &[0.0f64]);
}

#[test]
fn test_safe_div_by_zero_error() {
    let a = CausalTensor::new(vec![1.0f64], vec![1]).unwrap();
    let b = CausalTensor::new(vec![0.0f64], vec![1]).unwrap();
    let result = a.safe_div(&b);
    assert!(matches!(result, Err(CausalTensorError::DivisionByZero)));
}

#[test]
fn test_the_logarithms_differ_by_their_base() {
    // log2(x) = ln(x) / ln(2) and log10(x) = ln(x) / ln(10), over the exponent range and on both
    // sides of one. The tolerance is relative: a few roundings of each logarithm.
    let data = vec![f64::MIN_POSITIVE, 1.0e-3, 0.7, 1.5, 3.0, 1.0e5, f64::MAX];
    let tensor = CausalTensor::new(data, vec![7]).unwrap();
    let ln = tensor.log_nat().unwrap();
    for (log, base) in [
        (tensor.log2().unwrap(), std::f64::consts::LN_2),
        (tensor.surd_log2().unwrap(), std::f64::consts::LN_2),
        (tensor.log10().unwrap(), std::f64::consts::LN_10),
    ] {
        for (&l, &n) in log.as_slice().iter().zip(ln.as_slice()) {
            assert!((l * base - n).abs() <= 8.0 * f64::EPSILON * n.abs());
        }
    }
}

#[test]
fn test_the_logarithms_read_a_permuted_tensor_by_index() {
    // [[1, 2, 4], [0, 16, 32]] transposed is [[1, 0], [2, 16], [4, 32]].
    let view = CausalTensor::new(vec![1.0f64, 2.0, 4.0, 0.0, 16.0, 32.0], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    let direct = CausalTensor::new(vec![1.0f64, 0.0, 2.0, 16.0, 4.0, 32.0], vec![3, 2]).unwrap();
    let logs = CausalTensor::new(vec![0.0f64, 0.0, 1.0, 4.0, 2.0, 5.0], vec![3, 2]).unwrap();

    assert_eq!(view.surd_log2().unwrap(), logs);
    assert_eq!(view.log_nat().unwrap(), direct.log_nat().unwrap());
    assert_eq!(view.log2().unwrap(), direct.log2().unwrap());
    assert_eq!(view.log10().unwrap(), direct.log10().unwrap());
}

#[test]
fn test_safe_div_keeps_the_operand_order_and_the_signs() {
    let a = CausalTensor::new(vec![6.0f64, -8.0], vec![2, 1]).unwrap();
    let b = CausalTensor::new(vec![2.0f64, -4.0, 0.5], vec![3]).unwrap();
    let quotient = a.safe_div(&b).unwrap();
    assert_eq!(quotient.shape(), &[2, 3]);
    assert_eq!(quotient.as_slice(), &[3.0, -1.5, 12.0, -4.0, 2.0, -16.0]);
}

#[test]
fn test_safe_div_divides_magnitudes_of_epsilon() {
    // Epsilon is the smallest magnitude that does not count as zero.
    let eps = CausalTensor::new(vec![f64::EPSILON, -f64::EPSILON], vec![2]).unwrap();
    assert_eq!(eps.safe_div(&eps).unwrap().as_slice(), &[1.0, 1.0]);

    let zero = CausalTensor::new(vec![0.0f64, 0.0], vec![2]).unwrap();
    assert_eq!(eps.safe_div(&zero), Err(CausalTensorError::DivisionByZero));
}

#[test]
fn test_safe_div_refuses_a_shape_mismatch() {
    let a = CausalTensor::new(vec![1.0f64, 2.0], vec![2]).unwrap();
    let b = CausalTensor::new(vec![1.0f64, 2.0, 3.0], vec![3]).unwrap();
    assert_eq!(a.safe_div(&b), Err(CausalTensorError::ShapeMismatch));
}
