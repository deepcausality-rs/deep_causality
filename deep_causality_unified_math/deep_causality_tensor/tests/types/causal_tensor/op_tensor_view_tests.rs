/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_slice_operations() {
    // 1. Setup a 3D tensor with predictable data
    let data: Vec<i32> = (0..24).collect();
    let tensor = CausalTensor::new(data, vec![2, 3, 4]).unwrap();
    // Tensor shape: [2, 3, 4]
    // Data layout:
    // Plane 0 (index 0 on axis 0):
    // [[ 0,  1,  2,  3],
    //  [ 4,  5,  6,  7],
    //  [ 8,  9, 10, 11]]
    // Plane 1 (index 1 on axis 0):
    // [[12, 13, 14, 15],
    //  [16, 17, 18, 19],
    //  [20, 21, 22, 23]]

    // 2. Test valid slicing

    // Slice along axis 0, getting the second plane (index 1)
    let slice_axis0 = tensor.slice(0, 1).unwrap();
    assert_eq!(slice_axis0.shape(), &[3, 4]);
    let expected_data_axis0: Vec<i32> = (12..24).collect();
    assert_eq!(slice_axis0.as_slice(), &expected_data_axis0);

    // Slice along axis 1, getting the third row (index 2) from each plane
    let slice_axis1 = tensor.slice(1, 2).unwrap();
    assert_eq!(slice_axis1.shape(), &[2, 4]);
    let expected_data_axis1: Vec<i32> = vec![8, 9, 10, 11, 20, 21, 22, 23];
    assert_eq!(slice_axis1.as_slice(), &expected_data_axis1);

    // Slice along axis 2, getting the fourth column (index 3) from each plane
    let slice_axis2 = tensor.slice(2, 3).unwrap();
    assert_eq!(slice_axis2.shape(), &[2, 3]);
    let expected_data_axis2: Vec<i32> = vec![3, 7, 11, 15, 19, 23];
    assert_eq!(slice_axis2.as_slice(), &expected_data_axis2);

    // 3. Test error cases

    // Test invalid axis (axis >= num_dim)
    let invalid_axis_result = tensor.slice(3, 0);
    assert!(matches!(
        invalid_axis_result,
        Err(CausalTensorError::AxisOutOfBounds)
    ));

    // Test invalid index (index >= shape[axis])
    let index_out_of_bounds_result = tensor.slice(0, 2); // Axis 0 has size 2, so index 2 is invalid
    assert!(matches!(
        index_out_of_bounds_result,
        Err(CausalTensorError::AxisOutOfBounds)
    ));
}

/// A slice fixes one index of the tensor it is taken from, whether the tensor is contiguous or a
/// strided view.
#[test]
fn test_slice_fixes_one_index() {
    let t = CausalTensor::from_shape_fn(&[2, 3, 4], |x| 100 * x[0] + 10 * x[1] + x[2]);
    let views = [
        t.clone(),
        t.permute_axes(&[2, 0, 1]).unwrap(),
        t.permute_axes(&[1, 0, 2]).unwrap(),
        t.permute_axes(&[2, 1, 0]).unwrap(),
    ];
    for v in &views {
        for axis in 0..3 {
            for index in 0..v.shape()[axis] {
                let slice = v.slice(axis, index).unwrap();
                let mut shape = v.shape().to_vec();
                shape.remove(axis);
                let expected = CausalTensor::from_shape_fn(&shape, |x| {
                    let mut full = x.to_vec();
                    full.insert(axis, index);
                    *v.get(&full).expect("index inside the shape")
                });
                assert_eq!(slice, expected, "axis {axis}, index {index}");
            }
        }
    }
}

#[test]
fn test_slice_of_low_rank_and_zero_size_tensors() {
    let v = CausalTensor::new(vec![5, 6, 7], vec![3]).unwrap();
    assert_eq!(
        v.slice(0, 2).unwrap(),
        CausalTensor::new(vec![7], vec![]).unwrap()
    );

    let scalar = CausalTensor::new(vec![5], vec![]).unwrap();
    assert_eq!(scalar.slice(0, 0), Err(CausalTensorError::AxisOutOfBounds));

    let empty: CausalTensor<i32> = CausalTensor::new(vec![], vec![0, 3]).unwrap();
    assert_eq!(
        empty.slice(1, 2).unwrap(),
        CausalTensor::new(vec![], vec![0]).unwrap()
    );
    assert_eq!(empty.slice(0, 0), Err(CausalTensorError::AxisOutOfBounds));
}

/// Shifts form the cyclic group of the element count: the shift by `k` brings element `k` to the
/// origin, shifts add, and the shift by the element count is the identity.
#[test]
fn test_shifted_view_is_a_cyclic_action() {
    let t = CausalTensor::new((0..6).collect::<Vec<i32>>(), vec![2, 3]).unwrap();
    assert_eq!(t.shifted_view(4).as_slice(), &[4, 5, 0, 1, 2, 3]);
    for a in 0..6 {
        let shifted = t.shifted_view(a);
        assert_eq!(shifted.shape(), &[2, 3]);
        assert_eq!(shifted.get(&[0, 0]), Some(&(a as i32)));
        for b in 0..6 {
            assert_eq!(shifted.shifted_view(b), t.shifted_view(a + b));
        }
    }
    assert_eq!(t.shifted_view(6), t);
}

#[test]
fn test_shifted_view_of_an_empty_tensor_is_itself() {
    let empty: CausalTensor<i32> = CausalTensor::new(vec![], vec![0, 3]).unwrap();
    assert_eq!(empty.shifted_view(0), empty);
    assert_eq!(empty.shifted_view(5), empty);
}

#[test]
fn test_shifted_view_of_a_permuted_tensor_starts_at_the_row_major_position() {
    let t = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let view = t.permute_axes(&[1, 0]).unwrap().shifted_view(1);
    let want = CausalTensor::new(vec![4, 2, 5, 3, 6, 1], vec![3, 2]).unwrap();
    assert_eq!(view, want);
}
