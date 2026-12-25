/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `BatchedMatMul` on `CausalTensor`.

use deep_causality_multivector::BatchedMatMul;
use deep_causality_tensor::{CausalTensor, Tensor};

/// Distinct integers without symmetry between rows and columns, so every product is exact.
fn fixture(shape: &[usize], seed: usize) -> CausalTensor<f64> {
    let mut n = 0;
    CausalTensor::from_shape_fn(shape, |_| {
        n += 1;
        ((n * n * 7 + n * seed) % 23) as f64 - 11.0
    })
}

/// Row-by-column products of the trailing `d x d` blocks.
fn blockwise(a: &[f64], b: &[f64], d: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(a.len());
    for (a, b) in a.chunks(d * d).zip(b.chunks(d * d)) {
        for r in 0..d {
            for c in 0..d {
                out.push((0..d).map(|k| a[r * d + k] * b[k * d + c]).sum());
            }
        }
    }
    out
}

#[test]
fn test_batched_matmul_rank_2() {
    // [[1, 2], [3, 4]] * [[5, 6], [7, 8]] = [[19, 22], [43, 50]]
    let a = CausalTensor::<f32>::from_slice(&[1.0, 2.0, 3.0, 4.0], &[2, 2]);
    let b = CausalTensor::<f32>::from_slice(&[5.0, 6.0, 7.0, 8.0], &[2, 2]);

    let result = a.batched_matmul(&b);

    assert_eq!(result.shape(), &[2, 2]);
    assert_eq!(result.as_slice(), &[19.0, 22.0, 43.0, 50.0]);
}

#[test]
fn test_batched_matmul_rank_3() {
    let a = CausalTensor::<f32>::from_slice(&[1.0, 2.0, 3.0, 4.0, 0.0, 1.0, -1.0, 2.0], &[2, 2, 2]);
    let b = CausalTensor::<f32>::from_slice(&[5.0, 6.0, 7.0, 8.0, 3.0, 0.0, 1.0, 4.0], &[2, 2, 2]);

    let result = a.batched_matmul(&b);

    assert_eq!(result.shape(), &[2, 2, 2]);
    assert_eq!(
        result.as_slice(),
        &[19.0, 22.0, 43.0, 50.0, 1.0, 4.0, -1.0, 8.0]
    );
}

#[test]
fn test_batched_matmul_multiplies_block_by_block_at_every_rank() {
    for shape in [&[1, 3, 3][..], &[5, 2, 2], &[2, 3, 3, 3], &[2, 1, 3, 4, 4]] {
        let d = shape[shape.len() - 1];
        let (a, b) = (fixture(shape, 3), fixture(shape, 5));

        let ab = a.batched_matmul(&b);
        let ba = b.batched_matmul(&a);

        assert_eq!(ab.shape(), shape);
        assert_eq!(ab.as_slice(), blockwise(a.as_slice(), b.as_slice(), d));
        assert_ne!(ab, ba, "the operands do not commute");
    }
}

#[test]
fn test_batched_matmul_reads_permuted_operands_in_shape_order() {
    // (A B)^T = B^T A^T, with the transposes taken by `permute_axes`.
    let (a, b) = (fixture(&[3, 2, 2], 3), fixture(&[3, 2, 2], 5));
    let transpose = |t: &CausalTensor<f64>| t.permute_axes(&[0, 2, 1]).expect("rank 3");

    let lhs = transpose(&a.batched_matmul(&b));
    let rhs = transpose(&b).batched_matmul(&transpose(&a));

    assert_eq!(lhs, rhs);
}

#[test]
#[should_panic(expected = "equally many square matrices")]
fn test_batched_matmul_rejects_different_batch_sizes() {
    fixture(&[3, 2, 2], 3).batched_matmul(&fixture(&[2, 2, 2], 5));
}

#[test]
fn test_batched_matmul_of_an_empty_batch_is_empty() {
    let empty = CausalTensor::<f64>::zeros(&[0, 2, 2]);
    assert_eq!(empty.batched_matmul(&empty), empty);
}

/// An empty batch does not hide operands that have no product.
#[test]
#[should_panic(expected = "equally many square matrices")]
fn test_batched_matmul_rejects_an_empty_batch_of_another_block_size() {
    CausalTensor::<f64>::zeros(&[0, 2, 2]).batched_matmul(&CausalTensor::zeros(&[0, 3, 3]));
}

#[test]
#[should_panic(expected = "equally many square matrices")]
fn test_batched_matmul_rejects_an_empty_batch_against_a_filled_one() {
    CausalTensor::<f64>::zeros(&[0, 2, 2]).batched_matmul(&fixture(&[3, 2, 2], 5));
}

/// Two blocks of 2x2 and one of 2x4 hold equally many entries.
#[test]
#[should_panic(expected = "equally many square matrices")]
fn test_batched_matmul_rejects_blocks_of_another_shape_with_as_many_entries() {
    fixture(&[2, 2, 2], 3).batched_matmul(&fixture(&[1, 2, 4], 5));
}
