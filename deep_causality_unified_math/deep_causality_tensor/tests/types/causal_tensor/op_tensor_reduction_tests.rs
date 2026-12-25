/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

// --- sum_axes tests ---

#[test]
fn test_sum_axes_2d() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();

    // Sum along axis 0 (columns)
    let sum0 = tensor.sum_axes(&[0]).unwrap();
    assert_eq!(sum0.shape(), &[3]);
    assert_eq!(sum0.as_slice(), &[5, 7, 9]);

    // Sum along axis 1 (rows)
    let sum1 = tensor.sum_axes(&[1]).unwrap();
    assert_eq!(sum1.shape(), &[2]);
    assert_eq!(sum1.as_slice(), &[6, 15]);
}

#[test]
fn test_sum_axes_full_reduction() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let sum_all = tensor.sum_axes(&[]).unwrap();
    assert_eq!(sum_all.shape(), &[] as &[usize]);
    assert_eq!(sum_all.as_slice(), &[21]);
}

#[test]
fn test_sum_axes_3d() {
    let data = (1..=8).collect();
    let tensor = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    // Tensor:
    // [[[1, 2], [3, 4]],
    //  [[5, 6], [7, 8]]]

    // Sum along axis 0
    let sum0 = tensor.sum_axes(&[0]).unwrap();
    assert_eq!(sum0.shape(), &[2, 2]);
    assert_eq!(sum0.as_slice(), &[6, 8, 10, 12]);

    // Sum along axes 0 and 2
    let sum02 = tensor.sum_axes(&[0, 2]).unwrap();
    assert_eq!(sum02.shape(), &[2]);
    assert_eq!(sum02.as_slice(), &[14, 22]);
}

#[test]
fn test_sum_axes_empty_tensor() {
    let tensor: CausalTensor<i32> = CausalTensor::new(vec![], vec![2, 0]).unwrap();

    // Sum along an axis of a tensor with a zero-sized dimension
    let sum = tensor.sum_axes(&[0]).unwrap();
    assert_eq!(sum.shape(), &[0]);
    assert!(sum.is_empty());

    // Full reduction of an empty tensor should result in a scalar 0
    let sum_all = tensor.sum_axes(&[]).unwrap();
    assert_eq!(sum_all.shape(), &[] as &[usize]);
    assert_eq!(sum_all.as_slice(), &[0]);
}

#[test]
fn test_sum_axes_out_of_bounds() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let result = tensor.sum_axes(&[2]);
    assert_eq!(result, Err(CausalTensorError::AxisOutOfBounds));
}

// --- mean_axes tests ---

#[test]
fn test_mean_axes_2d() {
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();

    // Mean along axis 0
    let mean0 = tensor.mean_axes(&[0]).unwrap();
    assert_eq!(mean0.shape(), &[3]);
    assert_eq!(mean0.as_slice(), &[2.5, 3.5, 4.5]);

    // Mean along axis 1
    let mean1 = tensor.mean_axes(&[1]).unwrap();
    assert_eq!(mean1.shape(), &[2]);
    assert_eq!(mean1.as_slice(), &[2.0, 5.0]);
}

#[test]
fn test_mean_axes_full_reduction() {
    let tensor = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();
    let mean_all = tensor.mean_axes(&[]).unwrap();
    assert_eq!(mean_all.shape(), &[] as &[usize]);
    assert_eq!(mean_all.as_slice(), &[3.5]);
}

#[test]
fn test_mean_axes_out_of_bounds() {
    let tensor = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let result = tensor.mean_axes(&[1]);
    assert_eq!(result, Err(CausalTensorError::AxisOutOfBounds));

    let result_sum = tensor.sum_axes(&[1]);
    assert_eq!(result_sum, Err(CausalTensorError::AxisOutOfBounds));
}

#[test]
fn test_mean_axes_div_by_zero() {
    let tensor: CausalTensor<f64> = CausalTensor::new(vec![], vec![2, 0]).unwrap();
    let result = tensor.mean_axes(&[1]); // reduce over the 0-sized dimension
    assert_eq!(result, Err(CausalTensorError::InvalidOperation));
}

// --- arg_sort tests ---

#[test]
fn test_arg_sort_success() {
    let tensor = CausalTensor::new(vec![3, 1, 4, 1, 5, 9, 2, 6], vec![8]).unwrap();
    let indices = tensor.arg_sort().unwrap();
    assert_eq!(indices, vec![1, 3, 6, 0, 2, 4, 7, 5]);
}

#[test]
fn test_arg_sort_empty() {
    let tensor: CausalTensor<i32> = CausalTensor::new(vec![], vec![0]).unwrap();
    let indices = tensor.arg_sort().unwrap();
    assert!(indices.is_empty());
}

#[test]
fn test_arg_sort_dimension_mismatch() {
    let tensor = CausalTensor::new(vec![1, 2, 3, 4], vec![2, 2]).unwrap();
    let result = tensor.arg_sort();
    assert_eq!(result, Err(CausalTensorError::DimensionMismatch));
}

#[test]
fn test_arg_sort_unorderable_values() {
    let data = vec![1.0, f64::NAN, 2.0];
    let tensor = CausalTensor::new(data, vec![3]).unwrap();
    let result = tensor.arg_sort();
    assert_eq!(result, Err(CausalTensorError::UnorderableValue));
}

/// Ties keep their input order, signed zeros tie, and infinities take the ends.
#[test]
fn test_arg_sort_ties_signed_zeros_and_infinities() {
    let data = vec![0.0, f64::INFINITY, -0.0, -1.0, 0.0, f64::NEG_INFINITY];
    let tensor = CausalTensor::new(data, vec![6]).unwrap();
    assert_eq!(tensor.arg_sort().unwrap(), vec![5, 3, 0, 2, 4, 1]);
}

// --- reductions over distinct extents, and over strided views ---

/// Shape `[2, 3, 4]`, entry `100 i + 10 j + k`: contiguous, and as a permuted view.
fn digits() -> [CausalTensor<i64>; 2] {
    let entry = |i: usize, j: usize, k: usize| (100 * i + 10 * j + k) as i64;
    [
        CausalTensor::from_shape_fn(&[2, 3, 4], |x| entry(x[0], x[1], x[2])),
        CausalTensor::from_shape_fn(&[4, 2, 3], |x| entry(x[1], x[2], x[0]))
            .permute_axes(&[1, 2, 0])
            .unwrap(),
    ]
}

/// With entry `100 i + 10 j + k` a sum over an axis replaces the digit by its total
/// (`Σi = 1`, `Σj = 3`, `Σk = 6`) and multiplies the others by the extent summed.
#[test]
fn test_sum_axes_every_axis_set_of_distinct_extents() {
    for t in digits() {
        assert_eq!(
            t.sum_axes(&[0]).unwrap(),
            CausalTensor::from_shape_fn(&[3, 4], |x| (100 + 20 * x[0] + 2 * x[1]) as i64)
        );
        assert_eq!(
            t.sum_axes(&[1]).unwrap(),
            CausalTensor::from_shape_fn(&[2, 4], |x| (300 * x[0] + 30 + 3 * x[1]) as i64)
        );
        assert_eq!(
            t.sum_axes(&[2]).unwrap(),
            CausalTensor::from_shape_fn(&[2, 3], |x| (400 * x[0] + 40 * x[1] + 6) as i64)
        );
        for axes in [[0, 2], [2, 0]] {
            assert_eq!(
                t.sum_axes(&axes).unwrap(),
                CausalTensor::from_shape_fn(&[3], |x| (400 + 80 * x[0] + 12) as i64)
            );
        }
        let total = CausalTensor::new(vec![1200 + 240 + 36], vec![]).unwrap();
        assert_eq!(t.sum_axes(&[]).unwrap(), total);
        assert_eq!(t.sum_axes(&[0, 1, 2]).unwrap(), total);
    }
}

/// The mean over a view equals the mean over the same tensor stored contiguously.
#[test]
fn test_mean_axes_on_a_strided_view() {
    // [[1, 2, 3], [4, 5, 6]] read as its transpose [[1, 4], [2, 5], [3, 6]].
    let t = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    assert_eq!(
        t.mean_axes(&[0]).unwrap(),
        CausalTensor::new(vec![2.0, 5.0], vec![2]).unwrap()
    );
    assert_eq!(
        t.mean_axes(&[1]).unwrap(),
        CausalTensor::new(vec![2.5, 3.5, 4.5], vec![3]).unwrap()
    );
}

/// The mean of a constant is that constant over any list of axes, including one naming an axis
/// twice.
#[test]
fn test_mean_axes_of_a_constant_is_the_constant() {
    let t = CausalTensor::new(vec![7.0; 24], vec![2, 3, 4]).unwrap();
    let cases: [(&[usize], &[usize]); 6] = [
        (&[], &[]),
        (&[1], &[2, 4]),
        (&[2, 0], &[3]),
        (&[0, 1, 2], &[]),
        (&[1, 1], &[2, 4]),
        (&[2, 0, 2], &[3]),
    ];
    for (axes, shape) in cases {
        let expected = CausalTensor::new(vec![7.0; shape.iter().product()], shape.to_vec());
        assert_eq!(t.mean_axes(axes), expected, "axes {axes:?}");
    }
}

/// An empty sum is zero for each surviving index.
#[test]
fn test_sum_axes_over_a_zero_extent_is_zero() {
    let t: CausalTensor<i32> = CausalTensor::new(vec![], vec![2, 0, 3]).unwrap();
    assert_eq!(
        t.sum_axes(&[1]).unwrap(),
        CausalTensor::new(vec![0; 6], vec![2, 3]).unwrap()
    );
    let empty: CausalTensor<f64> = CausalTensor::new(vec![], vec![0]).unwrap();
    assert_eq!(
        empty.mean_axes(&[]),
        Err(CausalTensorError::InvalidOperation)
    );
}

// --- norm tests ---

/// The Euclidean norm is homogeneous: `‖c·(2, 3, 6)‖ = 7c`, including where `c²` leaves the
/// exponent range of the scalar.
#[test]
fn test_norm_l2_is_homogeneous_across_the_exponent_range() {
    for c in [1e-300_f64, 1e-170, 1e-150, 1.0, 1e150, 1e200, 1e300] {
        let t = CausalTensor::new(vec![2.0 * c, -3.0 * c, 6.0 * c, 0.0], vec![2, 2]).unwrap();
        let norm: f64 = t.norm_l2();
        assert!((norm / c - 7.0).abs() < 1e-14, "c = {c:e}: {norm:e}");
    }
    for c in [1e-30_f32, 1.0, 1e30] {
        let t = CausalTensor::new(vec![2.0 * c, -3.0 * c, 6.0 * c], vec![3]).unwrap();
        let norm: f32 = t.norm_l2();
        assert!((norm / c - 7.0).abs() < 4e-6, "c = {c:e}: {norm:e}");
    }
}

/// `‖x‖² = 4 + 9 + 36 = 49`: the square, not the norm, and independent of the signs.
#[test]
fn test_norm_sq_of_a_pythagorean_quadruple() {
    let t = CausalTensor::new(vec![2.0_f64, -3.0, 6.0], vec![3]).unwrap();
    let sq: f64 = t.norm_sq();
    assert_eq!(sq, 49.0);
    let empty: CausalTensor<f64> = CausalTensor::new(vec![], vec![0]).unwrap();
    assert_eq!((empty.norm_l2(), empty.norm_sq()), (0.0, 0.0));
}

/// `(1 + 2 + ... + 6) / 6 = 7/2` in every shipped real scalar.
#[test]
fn test_mean_axes_at_every_precision() {
    fn mean<T: deep_causality_algebra::RealField + FromPrimitive + Default>() -> T {
        let data = (1..=6).map(|i| T::from_i32(i).unwrap()).collect();
        let t = CausalTensor::new(data, vec![2, 3]).unwrap();
        t.mean_axes(&[]).unwrap().as_slice()[0]
    }
    assert_eq!(mean::<f32>(), 3.5);
    assert_eq!(mean::<f64>(), 3.5);
    assert_eq!(mean::<BFloat16>(), BFloat16::from(3.5_f32));
    assert_eq!(mean::<Float106>(), Float106::from(3.5));
}

/// An element type that cannot hold the element count has no mean to return.
#[test]
fn test_mean_axes_rejects_a_count_beyond_the_element_type() {
    let ones = |n: usize| CausalTensor::new(vec![0_u8; n], vec![n]).unwrap();
    assert_eq!(ones(255).mean_axes(&[]).unwrap().as_slice(), &[0]);
    assert_eq!(
        ones(256).mean_axes(&[]),
        Err(CausalTensorError::InvalidOperation)
    );
}
