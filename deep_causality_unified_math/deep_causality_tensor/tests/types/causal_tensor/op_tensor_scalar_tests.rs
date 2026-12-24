/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_num_complex::Quaternion;
use deep_causality_tensor::{CausalTensor, Tensor};

#[test]
fn test_add_scalar() {
    // Test &Tensor + scalar
    let tensor1 = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let result1 = &tensor1 + 5;
    assert_eq!(result1.as_slice(), &[6, 7, 8]);
    // Ensure original tensor is unchanged
    assert_eq!(tensor1.as_slice(), &[1, 2, 3]);

    // Test Tensor + scalar (consuming)
    let tensor2 = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let result2 = tensor2 + 5;
    assert_eq!(result2.as_slice(), &[6, 7, 8]);

    // Test Tensor += scalar (in-place)
    let mut tensor3 = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    tensor3 += 5;
    assert_eq!(tensor3.as_slice(), &[6, 7, 8]);
}

#[test]
fn test_sub_scalar() {
    // Test &Tensor - scalar
    let tensor1 = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    let result1 = &tensor1 - 5;
    assert_eq!(result1.as_slice(), &[5, 15, 25]);
    // Ensure original tensor is unchanged
    assert_eq!(tensor1.as_slice(), &[10, 20, 30]);

    // Test Tensor - scalar (consuming)
    let tensor2 = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    let result2 = tensor2 - 5;
    assert_eq!(result2.as_slice(), &[5, 15, 25]);

    // Test Tensor -= scalar (in-place)
    let mut tensor3 = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    tensor3 -= 5;
    assert_eq!(tensor3.as_slice(), &[5, 15, 25]);
}

#[test]
fn test_mul_scalar() {
    // Test &Tensor * scalar
    let tensor1 = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let result1 = &tensor1 * 3;
    assert_eq!(result1.as_slice(), &[3, 6, 9]);
    // Ensure original tensor is unchanged
    assert_eq!(tensor1.as_slice(), &[1, 2, 3]);

    // Test Tensor * scalar (consuming)
    let tensor2 = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let result2 = tensor2 * 3;
    assert_eq!(result2.as_slice(), &[3, 6, 9]);

    // Test Tensor *= scalar (in-place)
    let mut tensor3 = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    tensor3 *= 3;
    assert_eq!(tensor3.as_slice(), &[3, 6, 9]);
}

#[test]
fn test_div_scalar() {
    // Test &Tensor / scalar
    let tensor1 = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    let result1 = &tensor1 / 2;
    assert_eq!(result1.as_slice(), &[5, 10, 15]);
    // Ensure original tensor is unchanged
    assert_eq!(tensor1.as_slice(), &[10, 20, 30]);

    // Test Tensor / scalar (consuming)
    let tensor2 = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    let result2 = tensor2 / 2;
    assert_eq!(result2.as_slice(), &[5, 10, 15]);

    // Test Tensor /= scalar (in-place)
    let mut tensor3 = CausalTensor::new(vec![10, 20, 30], vec![3]).unwrap();
    tensor3 /= 2;
    assert_eq!(tensor3.as_slice(), &[5, 10, 15]);
}

#[test]
fn test_the_scalar_is_the_right_operand() {
    // With i*j = k and j*i = -k, a tensor of i times j is a tensor of k.
    let i = Quaternion::new(0.0_f64, 1.0, 0.0, 0.0);
    let j = Quaternion::new(0.0_f64, 0.0, 1.0, 0.0);
    let k = Quaternion::new(0.0_f64, 0.0, 0.0, 1.0);
    let t = CausalTensor::new(vec![i, i], vec![2]).unwrap();
    assert_eq!((&t * j).as_slice(), &[k, k]);
    assert_eq!((t.clone() * j).as_slice(), &[k, k]);
    let mut assigned = t;
    assigned *= j;
    assert_eq!(assigned.as_slice(), &[k, k]);
}

#[test]
fn test_every_form_keeps_the_shape_and_layout_of_a_permuted_tensor() {
    // [[10, 20, 30], [40, 50, 60]] transposed is [[10, 40], [20, 50], [30, 60]].
    let t = CausalTensor::new(vec![10, 20, 30, 40, 50, 60], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    let direct = |data: Vec<i32>| CausalTensor::new(data, vec![3, 2]).unwrap();

    let sum = direct(vec![17, 47, 27, 57, 37, 67]);
    let difference = direct(vec![3, 33, 13, 43, 23, 53]);
    let product = direct(vec![70, 280, 140, 350, 210, 420]);
    let quotient = direct(vec![1, 5, 2, 7, 4, 8]);
    assert_eq!(&t + 7, sum);
    assert_eq!(&t - 7, difference);
    assert_eq!(&t * 7, product);
    assert_eq!(&t / 7, quotient);

    let mut assigned = t.clone();
    assigned += 7;
    assert_eq!(assigned, sum);
    let mut assigned = t.clone();
    assigned -= 7;
    assert_eq!(assigned, difference);
    let mut assigned = t.clone();
    assigned *= 7;
    assert_eq!(assigned, product);
    let mut assigned = t;
    assigned /= 7;
    assert_eq!(assigned, quotient);
}

#[test]
fn test_division_by_a_zero_scalar_follows_the_element_type() {
    let t = CausalTensor::new(vec![1.0_f64, -2.0, 0.0], vec![3]).unwrap();
    let q = &t / 0.0;
    assert_eq!(q.as_slice()[0], f64::INFINITY);
    assert_eq!(q.as_slice()[1], f64::NEG_INFINITY);
    assert!(q.as_slice()[2].is_nan());
}

#[test]
#[should_panic(expected = "divide by zero")]
fn test_integer_division_by_a_zero_scalar_panics() {
    let t = CausalTensor::new(vec![1, 2], vec![2]).unwrap();
    let _ = &t / 0;
}

#[test]
fn test_rank_zero_and_zero_extent_tensors_keep_their_shape() {
    let scalar = CausalTensor::new(vec![9], vec![]).unwrap();
    assert_eq!(&scalar - 2, CausalTensor::new(vec![7], vec![]).unwrap());
    let empty: CausalTensor<i32> = CausalTensor::new(vec![], vec![2, 0]).unwrap();
    assert_eq!((&empty - 2).shape(), &[2, 0]);
}
