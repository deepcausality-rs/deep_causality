/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_quantize_then_merge_roundtrip() {
    // A [8, 3] tensor: quantize axis 0 (8 = 2^3) into three binary axes, then merge back.
    let data: Vec<f64> = (0..24).map(|i| i as f64).collect();
    let t = CausalTensor::new(data.clone(), vec![8, 3]).unwrap();

    let q = t.quantize_axis(0, 3).unwrap();
    assert_eq!(q.shape(), &[2, 2, 2, 3]);
    // Reshape is metadata-only: data order is preserved.
    assert_eq!(q.as_slice(), data.as_slice());

    let back = q.merge_binary_axes(0, 3).unwrap();
    assert_eq!(back.shape(), &[8, 3]);
    assert_eq!(back.as_slice(), data.as_slice());
}

#[test]
fn test_quantize_interior_axis() {
    let data: Vec<f64> = (0..12).map(|i| i as f64).collect();
    let t = CausalTensor::new(data, vec![3, 4]).unwrap();
    let q = t.quantize_axis(1, 2).unwrap(); // 4 = 2^2
    assert_eq!(q.shape(), &[3, 2, 2]);
    let back = q.merge_binary_axes(1, 2).unwrap();
    assert_eq!(back, t);
}

#[test]
fn test_quantize_errors() {
    let t = CausalTensor::new(vec![0.0; 6], vec![6]).unwrap();
    // 6 is not a power of two.
    assert!(matches!(
        t.quantize_axis(0, 3),
        Err(CausalTensorError::InvalidParameter(_))
    ));
    // axis out of bounds.
    assert!(matches!(
        t.quantize_axis(2, 1),
        Err(CausalTensorError::AxisOutOfBounds)
    ));
    // levels == 0.
    assert!(matches!(
        t.quantize_axis(0, 0),
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

#[test]
fn test_merge_errors() {
    let t = CausalTensor::new(vec![0.0; 12], vec![2, 2, 3]).unwrap();
    // Third axis is not length 2.
    assert!(matches!(
        t.merge_binary_axes(1, 2),
        Err(CausalTensorError::InvalidParameter(_))
    ));
    // Block runs off the end.
    assert!(matches!(
        t.merge_binary_axes(2, 2),
        Err(CausalTensorError::AxisOutOfBounds)
    ));
}

/// The binary axes are the digits of the original index, most significant first:
/// `q[a, b₂, b₁, b₀, c] = t[a, 4 b₂ + 2 b₁ + b₀, c]`. Holds for a strided operand too.
#[test]
fn test_quantize_is_big_endian() {
    let t = CausalTensor::from_shape_fn(&[3, 8, 5], |x| 100 * x[0] + 10 * x[1] + x[2]);
    let view = CausalTensor::from_shape_fn(&[8, 5, 3], |x| 100 * x[2] + 10 * x[0] + x[1])
        .permute_axes(&[2, 0, 1])
        .unwrap();
    let expected = CausalTensor::from_shape_fn(&[3, 2, 2, 2, 5], |x| {
        100 * x[0] + 10 * (4 * x[1] + 2 * x[2] + x[3]) + x[4]
    });
    for operand in [&t, &view] {
        let q = operand.quantize_axis(1, 3).unwrap();
        assert_eq!(q, expected);
        assert_eq!(q.merge_binary_axes(1, 3).unwrap(), t);
    }
}

/// Merging a sub-block leaves the neighbouring binary axes alone.
#[test]
fn test_merge_a_block_between_other_axes() {
    let t = CausalTensor::new((0..80).collect::<Vec<i32>>(), vec![2, 2, 2, 2, 5]).unwrap();
    for (axis, levels, shape) in [
        (0, 1, vec![2, 2, 2, 2, 5]),
        (0, 4, vec![16, 5]),
        (1, 2, vec![2, 4, 2, 5]),
        (2, 2, vec![2, 2, 4, 5]),
    ] {
        let merged = t.merge_binary_axes(axis, levels).unwrap();
        assert_eq!(merged.shape(), shape.as_slice());
        assert_eq!(merged.as_slice(), t.as_slice());
    }
}

/// A block may cover every axis of the tensor.
#[test]
fn test_merge_every_axis() {
    let t = CausalTensor::new((0..8).collect::<Vec<i32>>(), vec![2, 2, 2]).unwrap();
    let merged = t.merge_binary_axes(0, 3).unwrap();
    assert_eq!(
        merged,
        CausalTensor::new((0..8).collect(), vec![8]).unwrap()
    );
}

/// Level counts and axis blocks at and past the ends of `usize` are errors, not overflows.
#[test]
fn test_level_and_axis_bounds() {
    let bits = usize::BITS as usize;
    let t = CausalTensor::new(vec![0.0; 4], vec![2, 2]).unwrap();

    for levels in [2, bits - 1, bits, usize::MAX] {
        assert_eq!(
            t.quantize_axis(0, levels),
            Err(CausalTensorError::InvalidParameter(format!(
                "axis 0 has length 2, which is not 2^{levels}"
            )))
        );
    }
    for levels in [0, bits, usize::MAX] {
        assert_eq!(
            t.merge_binary_axes(0, levels),
            Err(CausalTensorError::InvalidParameter(
                "levels must be in 1..usize::BITS".to_string()
            ))
        );
    }
    for (axis, levels) in [(0, 3), (0, bits - 1), (1, 2), (2, 1), (usize::MAX, 1)] {
        assert_eq!(
            t.merge_binary_axes(axis, levels),
            Err(CausalTensorError::AxisOutOfBounds),
            "axis {axis}, levels {levels}"
        );
    }
    // The first axis past the end.
    assert_eq!(
        t.quantize_axis(2, 1),
        Err(CausalTensorError::AxisOutOfBounds)
    );
}
