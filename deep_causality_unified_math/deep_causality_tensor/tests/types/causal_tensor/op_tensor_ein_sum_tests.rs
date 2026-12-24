/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{
    CausalTensor, CausalTensorError, EinSumAST, EinSumOp, EinSumValidationError, Tensor,
    utils_tests,
};

#[test]
fn test_ein_sum_tensor_source() {
    let tensor = utils_tests::scalar_tensor(42.0);
    let ast = EinSumOp::tensor_source(tensor.clone());
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, tensor);
}

#[test]
fn test_ein_sum_mat_mul() {
    let lhs = utils_tests::matrix_tensor(vec![1.0, 2.0, 3.0, 4.0], 2, 2);
    let rhs = utils_tests::matrix_tensor(vec![5.0, 6.0, 7.0, 8.0], 2, 2);
    let expected = utils_tests::matrix_tensor(vec![19.0, 22.0, 43.0, 50.0], 2, 2);

    let ast = EinSumOp::<f64>::mat_mul(lhs, rhs);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_mat_mul_with_references() {
    let lhs_owned = utils_tests::matrix_tensor(vec![1.0, 2.0, 3.0, 4.0], 2, 2);
    let rhs_owned = utils_tests::matrix_tensor(vec![5.0, 6.0, 7.0, 8.0], 2, 2);
    let expected = utils_tests::matrix_tensor(vec![19.0, 22.0, 43.0, 50.0], 2, 2);

    // Pass references to the EinSumOp::mat_mul method
    let ast = EinSumOp::<f64>::mat_mul(&lhs_owned, &rhs_owned);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_contraction() {
    let lhs = utils_tests::matrix_tensor(vec![1.0, 2.0, 3.0, 4.0], 2, 2);
    let rhs = utils_tests::matrix_tensor(vec![5.0, 6.0, 7.0, 8.0], 2, 2);
    let expected = utils_tests::matrix_tensor(vec![19.0, 22.0, 43.0, 50.0], 2, 2);

    let ast = EinSumAST::with_children(
        EinSumOp::Contraction {
            lhs_axes: vec![1],
            rhs_axes: vec![0],
        },
        vec![EinSumOp::tensor_source(lhs), EinSumOp::tensor_source(rhs)],
    );
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_dot_prod() {
    let lhs = utils_tests::vector_tensor(vec![1.0, 2.0, 3.0]);
    let rhs = utils_tests::vector_tensor(vec![4.0, 5.0, 6.0]);
    let expected = utils_tests::scalar_tensor(32.0);

    let ast = EinSumOp::dot_prod(lhs, rhs);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_trace() {
    let operand = utils_tests::matrix_tensor(vec![1.0, 2.0, 3.0, 4.0], 2, 2);
    let expected = utils_tests::scalar_tensor(5.0);

    let ast = EinSumOp::<f64>::trace(operand, 0, 1);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_trace_3d_batched() {
    // Tracing a 3D tensor over its last two axes yields a 1D result, exercising
    // the batched diagonal-sum path (one trace per batch element).
    // Shape [2, 2, 2]: batch axis 0, trace over axes (1, 2).
    // batch 0: [[1,2],[3,4]] -> trace 1 + 4 = 5
    // batch 1: [[5,6],[7,8]] -> trace 5 + 8 = 13
    let operand =
        CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], vec![2, 2, 2]).unwrap();
    let expected = CausalTensor::new(vec![5.0, 13.0], vec![2]).unwrap();

    let ast = EinSumOp::<f64>::trace(operand, 1, 2);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_tensor_product() {
    let lhs = utils_tests::vector_tensor(vec![1.0, 2.0]);
    let rhs = utils_tests::vector_tensor(vec![3.0, 4.0]);
    let expected = utils_tests::matrix_tensor(vec![3.0, 4.0, 6.0, 8.0], 2, 2);

    let ast = EinSumOp::tensor_product(lhs, rhs);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_element_wise_product() {
    let lhs = utils_tests::vector_tensor(vec![1.0, 2.0, 3.0]);
    let rhs = utils_tests::vector_tensor(vec![4.0, 5.0, 6.0]);
    let expected = utils_tests::vector_tensor(vec![4.0, 10.0, 18.0]);

    let ast = EinSumOp::element_wise_product(lhs, rhs);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_transpose() {
    let operand = utils_tests::matrix_tensor(vec![1.0, 2.0, 3.0, 4.0], 2, 2);

    // Correct expectation: The Transpose of [[1, 2], [3, 4]] is [[1, 3], [2, 4]]
    let expected_data = vec![1.0, 3.0, 2.0, 4.0];
    let expected = CausalTensor::new(expected_data, vec![2, 2]).unwrap();

    let ast = EinSumOp::<f64>::transpose(operand, vec![1, 0]);
    let result = CausalTensor::ein_sum(&ast).unwrap();

    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_diagonal_extraction() {
    let operand = utils_tests::matrix_tensor(vec![1.0, 2.0, 3.0, 4.0], 2, 2);
    let expected = CausalTensor::new(vec![1.0, 4.0], vec![2]).unwrap();

    let ast = EinSumOp::diagonal_extraction(operand, 0, 1);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_batch_mat_mul() {
    let lhs =
        CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], vec![2, 2, 2]).unwrap();
    let rhs =
        CausalTensor::new(vec![8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0], vec![2, 2, 2]).unwrap();

    // Expected result for batch 0: [[1,2],[3,4]] * [[8,7],[6,5]] = [[20,17],[48,41]]
    // Expected result for batch 1: [[5,6],[7,8]] * [[4,3],[2,1]] = [[32,21],[44,29]]
    let expected = CausalTensor::new(
        vec![20.0, 17.0, 48.0, 41.0, 32.0, 21.0, 44.0, 29.0],
        vec![2, 2, 2],
    )
    .unwrap();

    let ast = EinSumOp::batch_mat_mul(lhs, rhs);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_reduction() {
    let operand = utils_tests::vector_tensor(vec![1.0, 2.0, 3.0]);
    let expected = utils_tests::scalar_tensor(6.0);

    let ast = EinSumOp::reduction(operand, vec![0]);
    let result = CausalTensor::ein_sum(&ast).unwrap();
    assert_eq!(result, expected);
}

#[test]
fn test_ein_sum_error_propagation() {
    // Test MatMul with rank mismatch, expecting error from mat_mul_2d
    let lhs = utils_tests::vector_tensor(vec![1.0, 2.0]);
    let rhs = utils_tests::matrix_tensor(vec![5.0, 6.0, 7.0, 8.0], 2, 2);

    let ast = EinSumOp::<f64>::mat_mul(lhs, rhs);
    let err = CausalTensor::ein_sum(&ast).unwrap_err();
    assert!(matches!(
        err,
        CausalTensorError::EinSumError(EinSumValidationError::RankMismatch {
            expected: 2,
            found: 1
        })
    ));

    // Test Trace with invalid axes, expecting error from trace
    let operand = utils_tests::matrix_tensor(vec![1.0; 4], 2, 2);
    let ast = EinSumOp::<f64>::trace(operand, 0, 0);
    let err = CausalTensor::ein_sum(&ast).unwrap_err();
    assert_eq!(
        err,
        CausalTensorError::EinSumError(EinSumValidationError::InvalidAxesSpecification {
            message: "Invalid trace axes: 0, 0".to_string()
        })
    );

    // Test Contraction with invalid children count
    let lhs_tensor = utils_tests::scalar_tensor(1.0);
    let lhs_ast = EinSumOp::tensor_source(lhs_tensor.clone());
    let children = vec![lhs_ast];
    let ast = EinSumAST::with_children(
        EinSumOp::Contraction {
            lhs_axes: vec![0],
            rhs_axes: vec![0],
        },
        children,
    );
    let err = CausalTensor::ein_sum(&ast).unwrap_err();
    assert!(matches!(
        err,
        CausalTensorError::EinSumError(EinSumValidationError::InvalidNumberOfChildren {
            expected: 2,
            found: 1
        })
    ));
}

// ============================================================================
// Every operation against a direct index loop
// ============================================================================

/// A tensor of the given shape whose entries follow no symmetry of the index.
fn fixture(shape: &[usize], seed: i64) -> CausalTensor<i64> {
    let mut k = seed;
    CausalTensor::from_shape_fn(shape, |_| {
        k += 1;
        (k * k * 7 + 3 * k) % 101 - 50
    })
}

/// The tensor with the given shape as a strided view: the same construction, reached by permuting
/// the axes of a buffer laid out in reversed axis order.
fn strided_fixture(shape: &[usize], seed: i64) -> CausalTensor<i64> {
    let reversed: Vec<usize> = shape.iter().rev().copied().collect();
    let axes: Vec<usize> = (0..shape.len()).rev().collect();
    fixture(&reversed, seed).permute_axes(&axes).unwrap()
}

/// Asserts that `result` is the Einstein sum named by the index letters.
///
/// The expected value is the defining sum: for each assignment of the output letters, the product
/// of the operands' entries is summed over every assignment of the remaining letters.
fn assert_index_sum(
    result: &CausalTensor<i64>,
    operands: &[(&CausalTensor<i64>, &str)],
    out: &str,
) {
    let mut letters: Vec<char> = out.chars().collect();
    let free = letters.len();
    let mut extents = vec![0usize; free];
    for (tensor, labels) in operands {
        assert_eq!(tensor.num_dim(), labels.len());
        for (letter, &extent) in labels.chars().zip(tensor.shape()) {
            match letters.iter().position(|&l| l == letter) {
                Some(at) => {
                    assert!(extents[at] == 0 || extents[at] == extent);
                    extents[at] = extent;
                }
                None => {
                    letters.push(letter);
                    extents.push(extent);
                }
            }
        }
    }
    assert_eq!(result.shape(), &extents[..free], "shape for '{out}'");

    let at = |labels: &str, value: &[usize]| -> Vec<usize> {
        labels
            .chars()
            .map(|c| value[letters.iter().position(|&l| l == c).unwrap()])
            .collect()
    };
    let cells: usize = extents[..free].iter().product();
    let inner: usize = extents[free..].iter().product();
    for cell in 0..cells {
        let mut value = vec![0usize; letters.len()];
        let mut rest = cell;
        for i in (0..free).rev() {
            value[i] = rest % extents[i];
            rest /= extents[i];
        }
        let mut expected = 0i64;
        for summand in 0..inner {
            let mut rest = summand;
            for i in (free..letters.len()).rev() {
                value[i] = rest % extents[i];
                rest /= extents[i];
            }
            expected += operands
                .iter()
                .map(|(t, labels)| *t.get(&at(labels, &value)).unwrap())
                .product::<i64>();
        }
        let index = &value[..free];
        assert_eq!(result.get(index), Some(&expected), "'{out}' at {index:?}");
    }
}

/// Runs a binary operation over contiguous and strided operands and checks each against the sum.
fn check_binary(
    build: impl Fn(&CausalTensor<i64>, &CausalTensor<i64>) -> EinSumAST<i64>,
    lhs: (&[usize], &str),
    rhs: (&[usize], &str),
    out: &str,
) {
    for a in [fixture(lhs.0, 1), strided_fixture(lhs.0, 1)] {
        for b in [fixture(rhs.0, 9), strided_fixture(rhs.0, 9)] {
            let result = CausalTensor::ein_sum(&build(&a, &b)).unwrap();
            assert_index_sum(&result, &[(&a, lhs.1), (&b, rhs.1)], out);
        }
    }
}

/// Runs a unary operation over a contiguous and a strided operand and checks each against the sum.
fn check_unary(
    build: impl Fn(&CausalTensor<i64>) -> EinSumAST<i64>,
    operand: (&[usize], &str),
    out: &str,
) {
    for a in [fixture(operand.0, 1), strided_fixture(operand.0, 1)] {
        let result = CausalTensor::ein_sum(&build(&a)).unwrap();
        assert_index_sum(&result, &[(&a, operand.1)], out);
    }
}

#[test]
fn test_mat_mul_matches_the_index_sum() {
    check_binary(
        |a, b| EinSumOp::mat_mul(a, b),
        (&[2, 3], "ab"),
        (&[3, 5], "bc"),
        "ac",
    );
    check_binary(
        |a, b| EinSumOp::mat_mul(a, b),
        (&[4, 1], "ab"),
        (&[1, 3], "bc"),
        "ac",
    );
}

#[test]
fn test_contraction_matches_the_index_sum() {
    type Case<'a> = (
        &'a [usize],
        &'a str,
        &'a [usize],
        &'a str,
        &'a [usize],
        &'a [usize],
        &'a str,
    );
    let cases: [Case; 7] = [
        // One shared axis, in the interior of both operands.
        (&[2, 3, 4], "abc", &[5, 3, 2], "dbe", &[1], &[1], "acde"),
        // Two shared axes, named out of order and at different positions in the operands.
        (
            &[2, 3, 4, 5],
            "abcd",
            &[5, 2, 3],
            "deb",
            &[3, 1],
            &[0, 2],
            "ace",
        ),
        (
            &[2, 3, 4, 5],
            "abcd",
            &[3, 5, 4],
            "bdf",
            &[1, 3],
            &[0, 1],
            "acf",
        ),
        // Every axis of the smaller operand.
        (&[2, 3, 4], "abc", &[4, 2], "ca", &[0, 2], &[1, 0], "b"),
        // Every axis of both: a full contraction to rank 0.
        (
            &[2, 3, 4],
            "abc",
            &[4, 2, 3],
            "cab",
            &[0, 1, 2],
            &[1, 2, 0],
            "",
        ),
        // No axis: the outer product.
        (&[2, 3], "ab", &[4], "c", &[], &[], "abc"),
        // Rank 0 on one side.
        (&[], "", &[3, 2], "ab", &[], &[], "ab"),
    ];
    for (ls, ll, rs, rl, la, ra, out) in cases {
        check_binary(
            |a, b| EinSumOp::contraction(a, b, la.to_vec(), ra.to_vec()),
            (ls, ll),
            (rs, rl),
            out,
        );
    }
}

#[test]
fn test_dot_product_matches_the_index_sum() {
    for n in [1, 2, 5] {
        check_binary(
            |a, b| EinSumOp::dot_prod(a, b),
            (&[n], "a"),
            (&[n], "a"),
            "",
        );
    }
}

#[test]
fn test_tensor_product_matches_the_index_sum() {
    check_binary(
        |a, b| EinSumOp::tensor_product(a, b),
        (&[2, 3, 4], "abc"),
        (&[5, 2], "de"),
        "abcde",
    );
}

#[test]
fn test_element_wise_product_matches_the_index_sum() {
    check_binary(
        |a, b| EinSumOp::element_wise_product(a, b),
        (&[2, 3, 4], "abc"),
        (&[2, 3, 4], "abc"),
        "abc",
    );
    // Broadcasting aligns trailing axes.
    check_binary(
        |a, b| EinSumOp::element_wise_product(a, b),
        (&[2, 3, 4], "abc"),
        (&[3, 4], "bc"),
        "abc",
    );
    check_binary(
        |a, b| EinSumOp::element_wise_product(a, b),
        (&[4], "c"),
        (&[2, 3, 4], "abc"),
        "abc",
    );
}

#[test]
fn test_batch_mat_mul_matches_the_index_sum() {
    for batch in [1, 5] {
        check_binary(
            |a, b| EinSumOp::batch_mat_mul(a, b),
            (&[batch, 2, 3], "zab"),
            (&[batch, 3, 4], "zbc"),
            "zac",
        );
    }
}

#[test]
fn test_trace_matches_the_index_sum() {
    let cases: [(&[usize], &str, usize, usize, &str); 6] = [
        (&[3, 3], "aa", 0, 1, ""),
        (&[3, 3, 4], "aab", 0, 1, "b"),
        (&[4, 3, 3], "baa", 1, 2, "b"),
        (&[3, 2, 3, 4], "abac", 0, 2, "bc"),
        (&[2, 5, 4, 5], "baca", 1, 3, "bc"),
        (&[5, 2, 3, 5], "abca", 0, 3, "bc"),
    ];
    for (shape, labels, x, y, out) in cases {
        check_unary(|a| EinSumOp::trace(a, x, y), (shape, labels), out);
        check_unary(|a| EinSumOp::trace(a, y, x), (shape, labels), out);
    }
}

#[test]
fn test_diagonal_matches_the_index_sum() {
    let cases: [(&[usize], &str, usize, usize, &str); 5] = [
        (&[3, 3], "aa", 0, 1, "a"),
        (&[3, 3, 4], "aab", 0, 1, "ba"),
        (&[4, 3, 3], "baa", 1, 2, "ba"),
        (&[3, 2, 3, 4], "abac", 0, 2, "bca"),
        (&[5, 2, 3, 5], "abca", 0, 3, "bca"),
    ];
    for (shape, labels, x, y, out) in cases {
        check_unary(
            |a| EinSumOp::diagonal_extraction(a, x, y),
            (shape, labels),
            out,
        );
        check_unary(
            |a| EinSumOp::diagonal_extraction(a, y, x),
            (shape, labels),
            out,
        );
    }
}

#[test]
fn test_transpose_matches_the_index_sum() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let out: String = order.iter().map(|&i| ['a', 'b', 'c'][i]).collect();
        check_unary(
            |a| EinSumOp::transpose(a, order.to_vec()),
            (&[2, 3, 4], "abc"),
            &out,
        );
    }
}

#[test]
fn test_reduction_matches_the_index_sum() {
    let cases: [(&[usize], &str); 6] = [
        (&[0], "bcd"),
        (&[1], "acd"),
        (&[3], "abc"),
        (&[2, 0], "bd"),
        (&[3, 1, 0], "c"),
        (&[], ""),
    ];
    for (axes, out) in cases {
        check_unary(
            |a| EinSumOp::reduction(a, axes.to_vec()),
            (&[2, 3, 4, 5], "abcd"),
            out,
        );
    }
}

/// `tr(AB) = tr(BA)` over nested trees, with the operands neither square nor equal.
#[test]
fn test_nested_trace_of_a_product_is_cyclic() {
    let a = fixture(&[2, 5], 3);
    let b = fixture(&[5, 2], 11);
    let trace_of = |x: &CausalTensor<i64>, y: &CausalTensor<i64>| {
        let ast = EinSumAST::with_children(
            EinSumOp::Trace { axes1: 0, axes2: 1 },
            vec![EinSumOp::mat_mul(x, y)],
        );
        CausalTensor::ein_sum(&ast).unwrap()
    };
    assert_index_sum(&trace_of(&a, &b), &[(&a, "ij"), (&b, "ji")], "");
    assert_eq!(trace_of(&a, &b), trace_of(&b, &a));
}

/// A sum over an empty index set is zero, and an empty free index gives an empty result of the
/// matching shape.
#[test]
fn test_zero_extents() {
    let empty = |shape: &[usize]| CausalTensor::<i64>::new(vec![], shape.to_vec()).unwrap();

    let summed_away =
        CausalTensor::ein_sum(&EinSumOp::mat_mul(empty(&[2, 0]), empty(&[0, 3]))).unwrap();
    assert_eq!(
        summed_away,
        CausalTensor::new(vec![0; 6], vec![2, 3]).unwrap()
    );

    let no_rows =
        CausalTensor::ein_sum(&EinSumOp::mat_mul(empty(&[0, 3]), fixture(&[3, 4], 1))).unwrap();
    assert_eq!(no_rows, empty(&[0, 4]));

    let contracted = CausalTensor::ein_sum(&EinSumOp::contraction(
        empty(&[2, 0, 3]),
        empty(&[0, 4]),
        vec![1],
        vec![0],
    ))
    .unwrap();
    assert_eq!(
        contracted,
        CausalTensor::new(vec![0; 24], vec![2, 3, 4]).unwrap()
    );

    let trace = |t| CausalTensor::ein_sum(&EinSumOp::trace(t, 0, 1)).unwrap();
    assert_eq!(trace(empty(&[0, 0])), scalar_i64(0));
    assert_eq!(
        trace(empty(&[0, 0, 3])),
        CausalTensor::new(vec![0; 3], vec![3]).unwrap()
    );
    assert_eq!(trace(empty(&[2, 2, 0])), empty(&[0]));

    let diagonal = |t| CausalTensor::ein_sum(&EinSumOp::diagonal_extraction(t, 0, 1)).unwrap();
    assert_eq!(diagonal(empty(&[0, 0, 3])), empty(&[3, 0]));
    assert_eq!(diagonal(empty(&[2, 2, 0])), empty(&[0, 2]));
}

fn scalar_i64(value: i64) -> CausalTensor<i64> {
    CausalTensor::new(vec![value], vec![]).unwrap()
}
