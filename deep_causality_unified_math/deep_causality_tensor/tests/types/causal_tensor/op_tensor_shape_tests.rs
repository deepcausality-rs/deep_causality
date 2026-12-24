/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_reshape_success() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let reshaped = tensor.reshape(&[3, 2]).unwrap();

    assert_eq!(reshaped.shape(), &[3, 2]);
    assert_eq!(reshaped.as_slice(), &[1, 2, 3, 4, 5, 6]);
    // Indirectly test strides by checking element access
    assert_eq!(reshaped.get(&[0, 0]), Some(&1));
    assert_eq!(reshaped.get(&[0, 1]), Some(&2));
    assert_eq!(reshaped.get(&[1, 0]), Some(&3));
    assert_eq!(reshaped.get(&[2, 1]), Some(&6));
}

#[test]
fn test_reshape_to_vector() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let reshaped = tensor.reshape(&[6]).unwrap();
    assert_eq!(reshaped.shape(), &[6]);
    assert_eq!(reshaped.as_slice(), &[1, 2, 3, 4, 5, 6]);
}

#[test]
fn test_reshape_scalar_to_vector() {
    // A scalar has an empty shape; `is_contiguous` must take its empty-shape
    // branch (skipping the stride loop) and report the scalar as contiguous.
    let scalar = CausalTensor::new(vec![42], vec![]).unwrap();
    let reshaped = scalar.reshape(&[1]).unwrap();
    assert_eq!(reshaped.shape(), &[1]);
    assert_eq!(reshaped.as_slice(), &[42]);
}

#[test]
fn test_reshape_non_contiguous_materializes() {
    // Transpose produces a strided (non-contiguous) view; reshaping it must
    // materialize the data in logical row-major order before reinterpreting.
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let transposed = tensor.permute_axes(&[1, 0]).unwrap(); // shape [3, 2], strided
    let reshaped = transposed.reshape(&[6]).unwrap();
    assert_eq!(reshaped.shape(), &[6]);
    // Logical order of the transpose is [1, 4, 2, 5, 3, 6].
    assert_eq!(reshaped.as_slice(), &[1, 4, 2, 5, 3, 6]);
}

#[test]
fn test_reshape_shape_mismatch() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let result = tensor.reshape(&[2, 2]);
    assert_eq!(result, Err(CausalTensorError::ShapeMismatch));
}

#[test]
fn test_ravel() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let original_data = tensor.as_slice().to_vec();
    let raveled = tensor.ravel();

    assert_eq!(raveled.shape(), &[6]);
    assert_eq!(raveled.as_slice(), original_data.as_slice());
}

#[test]
fn test_ravel_on_vector() {
    let tensor = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let raveled = tensor.clone().ravel();
    assert_eq!(raveled, tensor);
}

#[test]
fn test_ravel_on_scalar() {
    let tensor = CausalTensor::new(vec![42], vec![]).unwrap();
    let raveled = tensor.ravel();
    // A scalar has len 1, so ravel should produce a vector of len 1.
    assert_eq!(raveled.shape(), &[1]);
    assert_eq!(raveled.as_slice(), &[42]);
}
#[test]
fn test_permute_axes_2d_transpose() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    // Original tensor:
    // [[1, 2, 3],
    //  [4, 5, 6]]

    let permuted = tensor.permute_axes(&[1, 0]).unwrap();
    // Expected permuted tensor (transpose):
    // [[1, 4],
    //  [2, 5],
    //  [3, 6]]

    assert_eq!(permuted.shape(), &[3, 2]);

    // NOTE: The underlying data slice remains [1, 2, 3, 4, 5, 6] because it's a strided view.
    assert_eq!(permuted.as_slice(), &[1, 2, 3, 4, 5, 6]);

    // We expect values consistent with a Matrix Transpose.
    assert_eq!(permuted.get(&[0, 0]), Some(&1)); // Row 0, Col 0 -> 1
    assert_eq!(permuted.get(&[0, 1]), Some(&4)); // Row 0, Col 1 -> 4

    assert_eq!(permuted.get(&[1, 0]), Some(&2)); // Row 1, Col 0 -> 2
    assert_eq!(permuted.get(&[1, 1]), Some(&5)); // Row 1, Col 1 -> 5

    assert_eq!(permuted.get(&[2, 0]), Some(&3)); // Row 2, Col 0 -> 3
    assert_eq!(permuted.get(&[2, 1]), Some(&6)); // Row 2, Col 1 -> 6
}

#[test]
fn test_permute_axes_3d() {
    let data: Vec<i32> = (0..24).collect();
    let tensor = CausalTensor::new(data, vec![2, 3, 4]).unwrap();
    // Original tensor shape: (2, 3, 4) -> (i, j, k)
    // Value at (i, j, k) is i*12 + j*4 + k

    // Axes: 0, 1, 2

    // Permute to (3, 4, 2) using axes [1, 2, 0]
    // New dimensions correspond to original axes j, k, i.
    let permuted = tensor.permute_axes(&[1, 2, 0]).unwrap();
    assert_eq!(permuted.shape(), &[3, 4, 2]);

    // Check 1: Origin is always 0
    assert_eq!(tensor.get(&[0, 0, 0]), Some(&0));
    assert_eq!(permuted.get(&[0, 0, 0]), Some(&0));

    // Check 2: Arbitrary point
    // Original (1, 2, 3) -> Value 23
    // Permutation [1, 2, 0] maps indices (i, j, k) to (j, k, i)
    // So logical index (2, 3, 1) in permuted tensor corresponds to (1, 2, 3) in original.
    assert_eq!(tensor.get(&[1, 2, 3]), Some(&23));
    assert_eq!(permuted.get(&[2, 3, 1]), Some(&23));

    // Check 3: The failing case
    // Original (0, 1, 2) -> Value 6
    // Permutation maps (0, 1, 2) -> (1, 2, 0)
    // So logical index (1, 2, 0) in permuted tensor MUST return 6.
    assert_eq!(tensor.get(&[0, 1, 2]), Some(&6));

    // Correct expectation is 6.
    assert_eq!(permuted.get(&[1, 2, 0]), Some(&6));
}

#[test]
fn test_permute_axes_identity() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let permuted = tensor.permute_axes(&[0, 1]).unwrap();

    assert_eq!(permuted.shape(), &[2, 3]);
    assert_eq!(permuted.as_slice(), tensor.as_slice());
    assert_eq!(permuted, tensor); // Should be identical
}

#[test]
fn test_permute_axes_invalid_len() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let result = tensor.permute_axes(&[0]);
    assert_eq!(result, Err(CausalTensorError::DimensionMismatch));

    let result_long = tensor.permute_axes(&[0, 1, 2]);
    assert_eq!(result_long, Err(CausalTensorError::DimensionMismatch));
}

#[test]
fn test_permute_axes_duplicate_axis() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let result = tensor.permute_axes(&[0, 0]);
    assert_eq!(
        result,
        Err(CausalTensorError::InvalidParameter(
            "Invalid axes permutation".to_string()
        ))
    );
}

#[test]
fn test_permute_axes_out_of_bounds_axis() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let result = tensor.permute_axes(&[0, 2]);
    assert_eq!(
        result,
        Err(CausalTensorError::InvalidParameter(
            "Invalid axes permutation".to_string()
        ))
    );
}

#[test]
fn test_permute_axes_1d() {
    let tensor = CausalTensor::new(vec![1, 2, 3], vec![3]).unwrap();
    let permuted = tensor.permute_axes(&[0]).unwrap();
    assert_eq!(permuted.shape(), &[3]);
    assert_eq!(permuted, tensor);
}

#[test]
fn test_permute_axes_scalar() {
    let tensor = CausalTensor::new(vec![42], vec![]).unwrap();
    // Permuting a 0-dim tensor
    let permuted = tensor.permute_axes(&[]).unwrap();
    assert_eq!(permuted.shape(), &[] as &[usize]);
    assert_eq!(permuted, tensor);
}

/// Entry `100 i + 10 j + k` over shape `[2, 3, 4]`.
fn digits() -> CausalTensor<usize> {
    CausalTensor::from_shape_fn(&[2, 3, 4], |x| 100 * x[0] + 10 * x[1] + x[2])
}

const PERMUTATIONS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// Axis `n` of the result is axis `p[n]` of the operand, so entry `x` of the result reads the digit
/// of place `p[n]` from `x[n]`. Reshaping the view lays the same entries out in row-major order.
#[test]
fn test_permute_axes_every_permutation_and_its_reshape() {
    let t = digits();
    let place = [100, 10, 1];
    for p in PERMUTATIONS {
        let view = t.permute_axes(&p).unwrap();
        let shape = p.map(|axis| t.shape()[axis]);
        let expected = CausalTensor::from_shape_fn(&shape, |x| {
            (0..3).map(|n| place[p[n]] * x[n]).sum::<usize>()
        });
        assert_eq!(view.shape(), &shape);
        assert_eq!(view.reshape(&shape).unwrap(), expected, "permutation {p:?}");
        assert_eq!(
            view.reshape(&[24]).unwrap().as_slice(),
            expected.as_slice(),
            "permutation {p:?}"
        );
    }
}

/// `permute(q) ∘ permute(p) = permute(p ∘ q)`, with `(p ∘ q)[n] = p[q[n]]`. The inverse permutation
/// restores the tensor.
#[test]
fn test_permute_axes_composes() {
    let t = digits();
    for p in PERMUTATIONS {
        for q in PERMUTATIONS {
            let twice = t.permute_axes(&p).unwrap().permute_axes(&q).unwrap();
            assert_eq!(twice, t.permute_axes(&q.map(|n| p[n])).unwrap());
        }
        let mut inverse = [0; 3];
        for (n, &axis) in p.iter().enumerate() {
            inverse[axis] = n;
        }
        assert_eq!(
            t.permute_axes(&p).unwrap().permute_axes(&inverse),
            Ok(t.clone())
        );
    }
}

/// An extent product that leaves `usize` never matches an element count, whichever value it wraps
/// to: on a 64-bit target `2³² · 2³²` wraps to 0 and `(2⁶³ + 1) · 2` to 2.
#[test]
fn test_reshape_refuses_an_unrepresentable_element_count() {
    let half = 1usize << (usize::BITS / 2);
    let empty: CausalTensor<i32> = CausalTensor::new(vec![], vec![0]).unwrap();
    assert_eq!(
        empty.reshape(&[half, half]),
        Err(CausalTensorError::ShapeMismatch)
    );

    let pair = CausalTensor::new(vec![1, 2], vec![2]).unwrap();
    let above_half = (1usize << (usize::BITS - 1)) + 1;
    assert_eq!(
        pair.reshape(&[above_half, 2]),
        Err(CausalTensorError::ShapeMismatch)
    );
}

#[test]
fn test_reshape_between_zero_size_shapes() {
    let empty: CausalTensor<i32> = CausalTensor::new(vec![], vec![0, 3]).unwrap();
    let reshaped = empty.reshape(&[5, 0, 2]).unwrap();
    assert_eq!(reshaped.shape(), &[5, 0, 2]);
    assert!(reshaped.is_empty());
    assert_eq!(empty.reshape(&[]), Err(CausalTensorError::ShapeMismatch));

    let view = empty.permute_axes(&[1, 0]).unwrap();
    assert_eq!(view.reshape(&[0]).unwrap(), empty.reshape(&[0]).unwrap());
}

#[test]
fn test_ravel_of_a_permuted_tensor_follows_its_shape() {
    let t = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let raveled = t.permute_axes(&[1, 0]).unwrap().ravel();
    assert_eq!(raveled.as_slice(), &[1, 4, 2, 5, 3, 6]);
    assert_eq!(raveled.shape(), &[6]);
}
