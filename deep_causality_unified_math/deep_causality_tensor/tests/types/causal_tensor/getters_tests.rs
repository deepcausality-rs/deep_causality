/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensor, Tensor};

#[test]
fn test_get_from_2d() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    assert_eq!(tensor.get(&[0, 0]), Some(&1));
    assert_eq!(tensor.get(&[0, 1]), Some(&2));
    assert_eq!(tensor.get(&[0, 2]), Some(&3));
    assert_eq!(tensor.get(&[1, 0]), Some(&4));
    assert_eq!(tensor.get(&[1, 1]), Some(&5));
    assert_eq!(tensor.get(&[1, 2]), Some(&6));
}

#[test]
fn test_get_from_scalar() {
    let tensor = CausalTensor::new(vec![42], vec![]).unwrap();
    assert_eq!(tensor.get(&[]), Some(&42));
}

#[test]
fn test_get_out_of_bounds() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    // Dimension index out of bounds
    assert_eq!(tensor.get(&[2, 0]), None);
    assert_eq!(tensor.get(&[0, 2]), None);
}

#[test]
fn test_get_dimension_mismatch() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    // Wrong number of dimensions in index
    assert_eq!(tensor.get(&[0]), None);
    assert_eq!(tensor.get(&[0, 0, 0]), None);
}

#[test]
fn test_get_mut() {
    let mut tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();

    // Get and modify
    let val = tensor.get_mut(&[0, 1]).unwrap();
    *val = 20;
    assert_eq!(tensor.get(&[0, 1]), Some(&20));

    // Verify underlying data
    assert_eq!(tensor.as_slice(), &[1, 20, 3, 4]);
}

#[test]
fn test_get_mut_out_of_bounds() {
    let mut tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    assert_eq!(tensor.get_mut(&[2, 0]), None);
}

#[test]
fn test_get_mut_dimension_mismatch() {
    let mut tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    assert_eq!(tensor.get_mut(&[0]), None);
}

#[test]
fn test_get_from_3d() {
    let data = (0..24).collect::<Vec<_>>();
    let tensor = CausalTensor::new(data, vec![2, 3, 4]).unwrap();
    assert_eq!(tensor.get(&[1, 1, 1]), Some(&17));
}

#[test]
fn test_get_mut_from_3d() {
    let data = (0..24).collect::<Vec<_>>();
    let mut tensor = CausalTensor::new(data, vec![2, 3, 4]).unwrap();
    *tensor.get_mut(&[1, 1, 1]).unwrap() = 100;
    assert_eq!(tensor.get(&[1, 1, 1]), Some(&100));
}

#[test]
fn test_inspectors_on_standard_tensor() {
    let data = vec![1, 2, 3, 4, 5, 6];
    let shape = vec![2, 3];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();

    assert!(!tensor.is_empty());
    assert_eq!(tensor.shape(), shape.as_slice());
    assert_eq!(tensor.num_dim(), 2);
    assert_eq!(tensor.len(), 6);
    assert_eq!(tensor.as_slice(), data.as_slice());
}

#[test]
fn test_inspectors_on_scalar_tensor() {
    let data = vec![42];
    let shape = vec![];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();

    assert!(!tensor.is_empty());
    assert_eq!(tensor.shape(), shape.as_slice());
    assert_eq!(tensor.num_dim(), 0);
    assert_eq!(tensor.len(), 1);
    assert_eq!(tensor.as_slice(), data.as_slice());
}

#[test]
fn test_inspectors_on_empty_tensor() {
    let data: Vec<i32> = vec![];
    let shape = vec![0];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();

    assert!(tensor.is_empty());
    assert_eq!(tensor.shape(), shape.as_slice());
    assert_eq!(tensor.num_dim(), 1);
    assert_eq!(tensor.len(), 0);
    assert_eq!(tensor.as_slice(), data.as_slice());
}

#[test]
fn test_inspectors_on_empty_tensor_multi_dim() {
    let data: Vec<i32> = vec![];
    let shape = vec![2, 0, 3];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();

    assert!(tensor.is_empty());
    assert_eq!(tensor.shape(), shape.as_slice());
    assert_eq!(tensor.num_dim(), 3);
    assert_eq!(tensor.len(), 0);
    assert_eq!(tensor.as_slice(), data.as_slice());
}

#[test]
fn test_inspectors_on_vector() {
    let data = vec![10, 20, 30];
    let shape = vec![3];
    let tensor = CausalTensor::new(data.clone(), shape.clone()).unwrap();

    assert!(!tensor.is_empty());
    assert_eq!(tensor.shape(), shape.as_slice());
    assert_eq!(tensor.num_dim(), 1);
    assert_eq!(tensor.len(), 3);
    assert_eq!(tensor.as_slice(), data.as_slice());
}

#[test]
fn test_get_visits_a_rank_three_tensor_in_row_major_order() {
    let tensor = CausalTensor::new((0..24).collect::<Vec<i32>>(), vec![2, 3, 4]).unwrap();
    let mut next = 0;
    for i in 0..2 {
        for j in 0..3 {
            for k in 0..4 {
                assert_eq!(tensor.get(&[i, j, k]), Some(&next), "at [{i}, {j}, {k}]");
                next += 1;
            }
        }
    }
}

#[test]
fn test_each_axis_is_bounded_by_its_own_extent() {
    // The flat index of each of these lies inside the buffer, or overflows when it is computed.
    let tensor = CausalTensor::new((0..24).collect::<Vec<i32>>(), vec![2, 3, 4]).unwrap();
    assert_eq!(tensor.get(&[0, 0, 4]), None);
    assert_eq!(tensor.get(&[0, 3, 0]), None);
    assert_eq!(tensor.get(&[2, 0, 0]), None);
    assert_eq!(tensor.get(&[usize::MAX, 0, 0]), None);
}

#[test]
fn test_a_zero_extent_tensor_has_no_index() {
    let tensor: CausalTensor<i32> = CausalTensor::new(vec![], vec![2, 0, 3]).unwrap();
    assert_eq!(tensor.get(&[0, 0, 0]), None);
    assert_eq!(tensor.get(&[]), None);
}

#[test]
fn test_a_permuted_tensor_is_read_and_written_through_its_strides() {
    let source = CausalTensor::new((0..24).collect::<Vec<i32>>(), vec![2, 3, 4]).unwrap();
    // Axis 0 of the view is axis 2 of the source, axis 1 is axis 0, axis 2 is axis 1.
    let mut view = source.permute_axes(&[2, 0, 1]).unwrap();
    assert_eq!(view.shape(), &[4, 2, 3]);
    for i in 0..2 {
        for j in 0..3 {
            for k in 0..4 {
                assert_eq!(view.get(&[k, i, j]), source.get(&[i, j, k]));
            }
        }
    }
    assert_eq!(view.data(), source.data(), "the buffer is unchanged");
    assert_eq!(
        view.as_slice(),
        source.as_slice(),
        "the buffer is unchanged"
    );

    *view.get_mut(&[3, 0, 2]).expect("inside the shape") = 100;
    assert_eq!(view.get(&[3, 0, 2]), Some(&100));
    assert_eq!(view.as_slice()[11], 100, "source index [0, 2, 3]");
}
