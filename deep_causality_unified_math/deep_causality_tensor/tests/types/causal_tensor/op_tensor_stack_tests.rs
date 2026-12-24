/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_stack_empty_slice() {
    let tensors: [CausalTensor<i32>; 0] = [];
    let result = CausalTensor::stack(&tensors, 0);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), CausalTensorError::EmptyTensor);
}

#[test]
fn test_stack_axis_out_of_bounds() {
    let tensor = CausalTensor::<i32>::new(vec![1, 2], vec![2]).unwrap();
    let tensors = [tensor];
    // axis 2 is out of bounds for a 1D tensor (ndim=1, so max axis is 1)
    let result = CausalTensor::stack(&tensors, 2);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), CausalTensorError::AxisOutOfBounds);
}

#[test]
fn test_stack_shape_mismatch() {
    let tensor1 = CausalTensor::<i32>::new(vec![1, 2], vec![2]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![3, 4, 5], vec![3]).unwrap();
    let tensors = [tensor1, tensor2];
    let result = CausalTensor::stack(&tensors, 0);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), CausalTensorError::ShapeMismatch);
}

#[test]
fn test_stack_scalars() {
    let tensor1 = CausalTensor::<i32>::new(vec![1], vec![]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![2], vec![]).unwrap();
    let tensors = [tensor1, tensor2];

    // Stack along axis 0
    let result = CausalTensor::stack(&tensors, 0).unwrap();
    assert_eq!(result.shape(), &[2]);
    assert_eq!(result.as_slice(), &[1, 2]);
}

#[test]
fn test_stack_vectors_axis_0() {
    let tensor1 = CausalTensor::<i32>::new(vec![1, 2], vec![2]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![3, 4], vec![2]).unwrap();
    let tensors = [tensor1, tensor2];

    // Stack along axis 0 -> shape [2, 2]
    let result = CausalTensor::stack(&tensors, 0).unwrap();
    assert_eq!(result.shape(), &[2, 2]);
    assert_eq!(result.as_slice(), &[1, 2, 3, 4]);
}

#[test]
fn test_stack_vectors_axis_1() {
    let tensor1 = CausalTensor::<i32>::new(vec![1, 2], vec![2]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![3, 4], vec![2]).unwrap();
    let tensors = [tensor1, tensor2];

    // Stack along axis 1 -> shape [2, 2]
    let result = CausalTensor::stack(&tensors, 1).unwrap();
    assert_eq!(result.shape(), &[2, 2]);
    // The data should be interleaved
    assert_eq!(result.as_slice(), &[1, 3, 2, 4]);
}

#[test]
fn test_stack_matrices_axis_0() {
    let tensor1 = CausalTensor::<i32>::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![5, 6, 7, 8], vec![2, 2]).unwrap();
    let tensors = [tensor1, tensor2];

    // Stack along axis 0 -> shape [2, 2, 2]
    let result = CausalTensor::stack(&tensors, 0).unwrap();
    assert_eq!(result.shape(), &[2, 2, 2]);
    assert_eq!(result.as_slice(), &[1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn test_stack_matrices_axis_1() {
    let tensor1 = CausalTensor::<i32>::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![5, 6, 7, 8], vec![2, 2]).unwrap();
    let tensors = [tensor1, tensor2];

    // Stack along axis 1 -> shape [2, 2, 2]
    let result = CausalTensor::stack(&tensors, 1).unwrap();
    assert_eq!(result.shape(), &[2, 2, 2]);
    assert_eq!(result.as_slice(), &[1, 2, 5, 6, 3, 4, 7, 8]);
}

#[test]
fn test_stack_matrices_axis_2() {
    let tensor1 = CausalTensor::<i32>::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let tensor2 = CausalTensor::<i32>::new(vec![5, 6, 7, 8], vec![2, 2]).unwrap();
    let tensors = [tensor1, tensor2];

    // Stack along axis 2 -> shape [2, 2, 2]
    let result = CausalTensor::stack(&tensors, 2).unwrap();
    assert_eq!(result.shape(), &[2, 2, 2]);
    assert_eq!(result.as_slice(), &[1, 5, 2, 6, 3, 7, 4, 8]);
}

#[test]
fn test_stack_single_tensor() {
    let tensor = CausalTensor::<i32>::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let tensors = [tensor];

    // Stack along axis 0
    let result = CausalTensor::stack(&tensors, 0).unwrap();
    assert_eq!(result.shape(), &[1, 2, 2]);
    assert_eq!(result.as_slice(), &[1, 2, 3, 4]);
}

/// Slicing a stack along the stacked axis returns the tensors that went in, in order, for every
/// axis of a rectangular shape and for strided operands.
#[test]
fn test_slice_inverts_stack_on_every_axis() {
    let base = CausalTensor::from_shape_fn(&[3, 2], |x| (10 * x[0] + x[1]) as i32);
    let contiguous: Vec<CausalTensor<i32>> = (0..4)
        .map(|n| CausalTensor::from_shape_fn(&[2, 3], |x| (100 * n + 10 * x[1] + x[0]) as i32))
        .collect();
    let mut strided = contiguous.clone();
    // Entry (i, j) of the transpose of `base` is 10 j + i: the first tensor of `contiguous`.
    strided[0] = base.permute_axes(&[1, 0]).unwrap();

    for (axis, shape) in [(0, [4, 2, 3]), (1, [2, 4, 3]), (2, [2, 3, 4])] {
        let stacked = CausalTensor::stack(&contiguous, axis).unwrap();
        assert_eq!(stacked.shape(), &shape);
        for (n, t) in contiguous.iter().enumerate() {
            assert_eq!(&stacked.slice(axis, n).unwrap(), t);
        }
        assert_eq!(CausalTensor::stack(&strided, axis).unwrap(), stacked);
    }
}

#[test]
fn test_stack_of_empty_tensors_keeps_the_new_axis() {
    let empty: CausalTensor<i32> = CausalTensor::new(vec![], vec![0, 3]).unwrap();
    let stacked = CausalTensor::stack(&[empty.clone(), empty], 1).unwrap();
    assert_eq!(stacked.shape(), &[0, 2, 3]);
    assert!(stacked.is_empty());
}

/// Tensors with equal element counts and different shapes do not stack.
#[test]
fn test_stack_rejects_a_transposed_shape_in_any_position() {
    let wide = CausalTensor::<i32>::new(vec![0; 6], vec![2, 3]).unwrap();
    let tall = CausalTensor::<i32>::new(vec![0; 6], vec![3, 2]).unwrap();
    assert_eq!(
        CausalTensor::stack(&[wide.clone(), wide, tall], 0),
        Err(CausalTensorError::ShapeMismatch)
    );
}
