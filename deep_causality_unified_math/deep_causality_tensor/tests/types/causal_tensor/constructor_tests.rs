/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_new_tensor_success() {
    let data = vec![1, 2, 3, 4, 5, 6];
    let shape = vec![2, 3];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();

    assert_eq!(tensor.as_slice(), &data);
    assert_eq!(tensor.shape(), &shape);
    // Indirectly test strides via get method
    assert_eq!(tensor.get(&[0, 0]), Some(&1));
    assert_eq!(tensor.get(&[1, 2]), Some(&6));
}

#[test]
fn test_new_tensor_shape_mismatch() {
    let data = vec![1, 2, 3, 4, 5]; // 5 elements
    let shape = vec![2, 3]; // requires 6 elements
    let result = CausalTensor::new(data, shape);
    assert_eq!(result, Err(CausalTensorError::ShapeMismatch));
}

#[test]
fn test_new_scalar() {
    let data = vec![42];
    let shape = vec![];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();
    assert_eq!(tensor.as_slice(), &data);
    assert_eq!(tensor.shape(), &shape);
    assert_eq!(tensor.get(&[]), Some(&42));
}

#[test]
fn test_new_vector() {
    let data = vec![1, 2, 3];
    let shape = vec![3];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();
    assert_eq!(tensor.as_slice(), &data);
    assert_eq!(tensor.shape(), &shape);
    assert_eq!(tensor.get(&[0]), Some(&1));
    assert_eq!(tensor.get(&[1]), Some(&2));
    assert_eq!(tensor.get(&[2]), Some(&3));
}

#[test]
fn test_new_empty_tensor_with_zero_dim() {
    let data: Vec<i32> = vec![];
    let shape = vec![0];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();
    assert!(tensor.is_empty());
    assert_eq!(tensor.shape(), &shape);
}

#[test]
fn test_new_empty_tensor_with_non_zero_dim() {
    let data: Vec<i32> = vec![];
    let shape = vec![5, 0, 2];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();
    assert!(tensor.is_empty());
    assert_eq!(tensor.shape(), &shape);
}

#[test]
fn test_new_3d_tensor() {
    let data = (0..24).collect::<Vec<_>>();
    let shape = vec![2, 3, 4];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();
    assert_eq!(tensor.as_slice(), &data);
    assert_eq!(tensor.shape(), &shape);
    // Test strides via get
    assert_eq!(tensor.get(&[0, 0, 0]), Some(&0));
    assert_eq!(tensor.get(&[1, 1, 1]), Some(&17));
    assert_eq!(tensor.get(&[1, 2, 3]), Some(&23));
}

// --- Element counts that do not fit in usize ---

#[test]
fn test_new_refuses_a_shape_whose_element_count_overflows() {
    // Each product is 0 modulo 2^64, the length of the empty buffer.
    let half = 1_usize << (usize::BITS / 2);
    for shape in [vec![half, half], vec![1 << (usize::BITS - 1), 2]] {
        assert_eq!(
            CausalTensor::<i32>::new(vec![], shape.clone()),
            Err(CausalTensorError::ShapeMismatch),
            "shape {shape:?}"
        );
    }
}

#[test]
fn test_new_refuses_overflowing_extents_wherever_a_zero_extent_stands() {
    for shape in [
        vec![0, usize::MAX, 2],
        vec![usize::MAX, 0, 2],
        vec![usize::MAX, 2, 0],
    ] {
        assert_eq!(
            CausalTensor::<i32>::new(vec![], shape.clone()),
            Err(CausalTensorError::ShapeMismatch),
            "shape {shape:?}"
        );
    }
    let largest = CausalTensor::<i32>::new(vec![], vec![usize::MAX, 0]).unwrap();
    assert_eq!(largest.shape(), &[usize::MAX, 0]);
}

#[test]
#[should_panic(expected = "the element count of the shape overflows usize")]
fn test_zeros_panics_when_the_element_count_overflows() {
    let _ = CausalTensor::<f64>::zeros(&[usize::MAX, 2]);
}

#[test]
#[should_panic(expected = "the element count of the shape overflows usize")]
fn test_from_shape_fn_panics_when_the_element_count_overflows() {
    let _ = CausalTensor::from_shape_fn(&[usize::MAX, 2], |_| 0_u8);
}

#[test]
#[should_panic(expected = "ShapeMismatch")]
fn test_from_slice_panics_on_a_length_mismatch() {
    let _ = CausalTensor::from_slice(&[1, 2, 3], &[2, 2]);
}

#[test]
#[should_panic(expected = "ShapeMismatch")]
fn test_from_vec_panics_on_a_length_mismatch() {
    let _ = CausalTensor::from_vec(vec![1, 2, 3], &[2, 2]);
}

#[test]
fn test_from_shape_fn_hands_every_index_to_get() {
    let t = CausalTensor::from_shape_fn(&[2, 3, 4], |i| i.to_vec());
    for i in 0..2 {
        for j in 0..3 {
            for k in 0..4 {
                assert_eq!(t.get(&[i, j, k]), Some(&vec![i, j, k]));
            }
        }
    }
}

// --- Equality ---

#[test]
fn test_a_permuted_tensor_equals_the_same_tensor_built_directly() {
    let source = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let permuted = source.permute_axes(&[1, 0]).unwrap();
    let direct = CausalTensor::new(vec![1, 4, 2, 5, 3, 6], vec![3, 2]).unwrap();
    assert_eq!(permuted, direct);
    assert_eq!(direct, permuted);

    let same_buffer = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![3, 2]).unwrap();
    assert_ne!(permuted, same_buffer);
    assert_ne!(same_buffer, permuted);
}

#[test]
fn test_equality_needs_equal_shapes_and_equal_elements() {
    let t = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    assert_ne!(
        t,
        CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![3, 2]).unwrap()
    );
    assert_ne!(
        t,
        CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![6]).unwrap()
    );
    assert_ne!(
        t,
        CausalTensor::new(vec![1, 2, 3, 4, 5, 7], vec![2, 3]).unwrap()
    );

    // Shapes [1, 2] and [2] hold the same buffer, and so do two empty shapes.
    let row = CausalTensor::new(vec![1, 2], vec![1, 2]).unwrap();
    assert_ne!(row, CausalTensor::new(vec![1, 2], vec![2]).unwrap());
    let empty = CausalTensor::<i32>::new(vec![], vec![0, 3]).unwrap();
    assert_ne!(empty, CausalTensor::<i32>::new(vec![], vec![3, 0]).unwrap());

    let nan = CausalTensor::new(vec![f64::NAN], vec![1]).unwrap();
    assert_ne!(nan, nan.clone(), "NaN is not equal to itself");
}

/// An empty tensor has no element to visit, whatever its other extents are.
#[test]
fn test_a_permuted_empty_tensor_with_a_large_extent_is_compared_and_read() {
    let source = CausalTensor::<f64>::new(vec![], vec![0, usize::MAX]).unwrap();
    let permuted = source.permute_axes(&[1, 0]).unwrap();
    let direct = CausalTensor::<f64>::new(vec![], vec![usize::MAX, 0]).unwrap();
    assert_eq!(permuted, direct);
    assert_eq!(direct, permuted);
    assert_ne!(permuted, source);
    assert_eq!(permuted.ravel().shape(), &[0]);
}
