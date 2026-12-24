/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The dense matrix on rectangular shapes with all entries distinct, where a row stride taken for a
//! column count, or `(i, j)` for `(j, i)`, reads a different number.

use deep_causality_linear::{
    DenseMatrix, DenseVector, LinearError, LinearErrorEnum, MatrixBuild, MatrixView, RowOps,
};
use deep_causality_num::{Gf2, One, Zero};

/// The entry at `(i, j)` is the number whose decimal digits are `i + 1` and `j + 1`.
fn digits(rows: usize, cols: usize) -> DenseMatrix<i64> {
    let data = (0..rows)
        .flat_map(|i| (0..cols).map(move |j| (10 * (i + 1) + j + 1) as i64))
        .collect();
    DenseMatrix::from_vec(data, rows, cols).expect("the buffer is built from the shape")
}

fn i64s(data: &[i64], rows: usize, cols: usize) -> DenseMatrix<i64> {
    DenseMatrix::from_vec(data.to_vec(), rows, cols).expect("the shape fits")
}

fn out_of_bounds<T>(index: (usize, usize), shape: (usize, usize)) -> Result<T, LinearError> {
    Err(LinearError(LinearErrorEnum::IndexOutOfBounds {
        index,
        shape,
    }))
}

#[test]
fn test_storage_is_row_major_in_both_orientations() {
    let wide = digits(2, 3);
    assert_eq!(wide.as_slice(), &[11, 12, 13, 21, 22, 23]);
    assert_eq!(wide.to_row_major(), Ok(vec![11, 12, 13, 21, 22, 23]));
    let tall = digits(3, 2);
    assert_eq!(tall.as_slice(), &[11, 12, 21, 22, 31, 32]);
    for (rows, cols) in [(2, 3), (3, 2), (1, 4), (4, 1)] {
        let m = digits(rows, cols);
        for i in 0..rows {
            let expected: Vec<i64> = (0..cols).map(|j| (10 * (i + 1) + j + 1) as i64).collect();
            assert_eq!(m.row(i), Ok(&expected[..]));
            for (j, &v) in expected.iter().enumerate() {
                assert_eq!(m.get(i, j), Ok(v), "{rows}x{cols} at ({i}, {j})");
            }
        }
    }
}

#[test]
fn test_writing_every_entry_builds_the_same_matrix_as_the_buffer() {
    for (rows, cols) in [(2, 3), (3, 2)] {
        let mut m: DenseMatrix<i64> = DenseMatrix::zeros(rows, cols);
        assert_eq!(m.as_slice(), &[0; 6]);
        for i in 0..rows {
            for j in 0..cols {
                m.set(i, j, (10 * (i + 1) + j + 1) as i64)
                    .expect("inside the shape");
            }
        }
        assert_eq!(m, digits(rows, cols));
    }
}

#[test]
fn test_the_first_index_past_either_edge_is_refused() {
    // Index (0, 3) of a 2x3 is element 3 of the buffer, so only the shape can refuse it.
    let mut m = digits(2, 3);
    for index in [(2, 0), (0, 3), (2, 3)] {
        assert_eq!(m.get(index.0, index.1), out_of_bounds(index, (2, 3)));
        assert_eq!(m.set(index.0, index.1, 7), out_of_bounds(index, (2, 3)));
    }
    assert_eq!(m.row(2), out_of_bounds((2, 0), (2, 3)));
    assert_eq!(m, digits(2, 3), "a refused write changes nothing");
}

#[test]
fn test_a_buffer_that_does_not_fill_the_shape_is_refused() {
    for len in [5usize, 7] {
        assert_eq!(
            DenseMatrix::from_vec(vec![0i64; len], 2, 3),
            Err(LinearError(LinearErrorEnum::ShapeMismatch {
                left: (2, 3),
                right: (len, 1)
            }))
        );
    }
    // The entry count wraps to zero, which is the length of the buffer offered.
    let rows = 1usize << (usize::BITS - 1);
    assert_eq!(
        DenseMatrix::<i64>::from_vec(vec![], rows, 2),
        Err(LinearError(LinearErrorEnum::ShapeMismatch {
            left: (rows, 2),
            right: (0, 1)
        }))
    );
}

// ---- products -----------------------------------------------------------------------------------

#[test]
fn test_a_rectangular_product_worked_by_hand() {
    // [1 2 3; 4 5 6] [7 8; 9 10; 11 12]: 7+18+33, 8+20+36; 28+45+66, 32+50+72.
    let a = i64s(&[1, 2, 3, 4, 5, 6], 2, 3);
    let b = i64s(&[7, 8, 9, 10, 11, 12], 3, 2);
    assert_eq!(a.clone() * b.clone(), i64s(&[58, 64, 139, 154], 2, 2));
    // The other order is 3x3: 7+32, 14+40, 21+48; 9+40, 18+50, 27+60; 11+48, 22+60, 33+72.
    assert_eq!(b * a, i64s(&[39, 54, 69, 49, 68, 87, 59, 82, 105], 3, 3));
}

/// `AB` is the sum over the inner index of (column of `A`) ⊗ (row of `B`).
#[test]
fn test_the_product_is_a_sum_of_outer_products() {
    for (m, k, n) in [(2, 3, 4), (4, 3, 2), (1, 5, 2), (3, 1, 2), (2, 4, 1)] {
        let (a, b) = (digits(m, k), digits(k, n) * -3i64);
        let mut expected: DenseMatrix<i64> = DenseMatrix::zeros(m, n);
        for t in 0..k {
            let column: Vec<i64> = (0..m).map(|i| a.get(i, t).expect("inside")).collect();
            let row = b.row(t).expect("inside").to_vec();
            expected = expected + DenseVector::from_vec(column).outer(&DenseVector::from_vec(row));
        }
        assert_eq!(a * b, expected, "{m}x{k} times {k}x{n}");
    }
}

#[test]
fn test_products_associate_and_distribute_on_rectangles() {
    let (a, b, c) = (digits(2, 3), digits(3, 4), digits(4, 2));
    assert_eq!(
        (a.clone() * b.clone()) * c.clone(),
        a.clone() * (b.clone() * c.clone())
    );
    let d = digits(3, 4) * 7i64;
    assert_eq!(
        a.clone() * (b.clone() + d.clone()),
        a.clone() * b.clone() + a.clone() * d.clone()
    );
    assert_eq!((b.clone() - d.clone()) * c.clone(), b * c.clone() - d * c);
}

#[test]
fn test_the_identities_on_either_side_of_a_rectangle_have_different_orders() {
    let a = digits(2, 3);
    assert_eq!(DenseMatrix::identity(2) * a.clone(), a);
    assert_eq!(a.clone() * DenseMatrix::identity(3), a);
}

#[test]
fn test_shapes_that_hold_nothing_go_through_the_operators() {
    // An empty inner dimension leaves an empty sum in every entry, which is zero.
    let zeros = DenseMatrix::<i64>::zeros;
    assert_eq!(zeros(2, 0) * zeros(0, 3), zeros(2, 3));
    assert_eq!(zeros(0, 2) * zeros(2, 3), zeros(0, 3));
    for (r, c) in [(0, 0), (0, 3), (3, 0)] {
        assert_eq!(zeros(r, c) + zeros(r, c), zeros(r, c));
        assert_eq!(-zeros(r, c), zeros(r, c));
        assert_eq!(zeros(r, c) * 5i64, zeros(r, c));
        assert!(zeros(r, c).is_zero());
    }
    assert!(zeros(0, 0).is_one(), "the empty identity");
    assert!(!zeros(0, 3).is_one());
    assert_eq!(zeros(3, 0).row(2), Ok(&[][..]));
    assert_eq!(zeros(3, 0).row(3), out_of_bounds((3, 0), (3, 0)));
}

#[test]
fn test_entrywise_operators_keep_a_rectangular_shape() {
    let a = digits(2, 3);
    let b = i64s(&[1, 0, -1, 2, -2, 5], 2, 3);
    assert_eq!(a.clone() + b.clone(), i64s(&[12, 12, 12, 23, 20, 28], 2, 3));
    assert_eq!(a.clone() - b.clone(), i64s(&[10, 12, 14, 19, 24, 18], 2, 3));
    assert_eq!(-b.clone(), i64s(&[-1, 0, 1, -2, 2, -5], 2, 3));
    assert_eq!(b.clone() * 3i64, i64s(&[3, 0, -3, 6, -6, 15], 2, 3));
    let mut c = b;
    c *= -2i64;
    assert_eq!(c, i64s(&[-2, 0, 2, -4, 4, -10], 2, 3));
}

#[test]
fn test_one_wrong_entry_is_enough_not_to_be_the_identity() {
    for i in 0..3 {
        for j in 0..3 {
            let mut m: DenseMatrix<i64> = DenseMatrix::identity(3);
            m.set(i, j, 2).expect("inside the shape");
            assert!(!m.is_one(), "2 at ({i}, {j})");
        }
    }
    // Ones down the diagonal of a rectangle, in both orientations.
    assert!(!i64s(&[1, 0, 0, 0, 1, 0], 2, 3).is_one());
    assert!(!i64s(&[1, 0, 0, 1, 0, 0], 3, 2).is_one());
}

// ---- the row operations -------------------------------------------------------------------------

fn f64s(data: &[f64], rows: usize, cols: usize) -> DenseMatrix<f64> {
    DenseMatrix::from_vec(data.to_vec(), rows, cols).expect("the shape fits")
}

const GRID: [f64; 12] = [
    11.0, 12.0, 13.0, 14.0, //
    21.0, 22.0, 23.0, 24.0, //
    31.0, 32.0, 33.0, 34.0,
];

#[test]
fn test_swapping_exchanges_whole_rows_of_a_rectangle() {
    let mut m = f64s(&GRID, 3, 4);
    m.swap_rows(0, 2).expect("inside the shape");
    assert_eq!(m.row(0), Ok(&GRID[8..12]));
    assert_eq!(m.row(1), Ok(&GRID[4..8]));
    assert_eq!(m.row(2), Ok(&GRID[0..4]));
    m.swap_rows(2, 0).expect("inside the shape");
    assert_eq!(m.as_slice(), &GRID, "a swap is its own inverse");
}

#[test]
fn test_scaling_a_row_starts_at_the_given_column() {
    let mut m = f64s(&GRID, 3, 4);
    m.scale_row(1, &2.0, 2).expect("inside the shape");
    assert_eq!(m.row(0), Ok(&GRID[0..4]));
    assert_eq!(m.row(1), Ok(&[21.0, 22.0, 46.0, 48.0][..]));
    assert_eq!(m.row(2), Ok(&GRID[8..12]));
}

#[test]
fn test_the_row_update_starts_at_the_given_column() {
    let mut m = f64s(&GRID, 3, 4);
    // Row 2 gains -2 times row 1 in columns 1, 2 and 3: 32-44, 33-46, 34-48.
    m.axpy_rows(2, 1, &-2.0, 1).expect("inside the shape");
    assert_eq!(m.row(0), Ok(&GRID[0..4]));
    assert_eq!(m.row(1), Ok(&GRID[4..8]), "the source row is read only");
    assert_eq!(m.row(2), Ok(&[31.0, -12.0, -13.0, -14.0][..]));
}

#[test]
fn test_a_starting_column_at_the_edge_changes_nothing() {
    let mut m = f64s(&GRID, 3, 4);
    m.scale_row(1, &2.0, 4).expect("inside the shape");
    m.axpy_rows(2, 1, &1.0, 4).expect("inside the shape");
    assert_eq!(m.as_slice(), &GRID);
}

#[test]
fn test_the_pivot_search_skips_zeros_and_rows_above() {
    let m = f64s(&[1.0, 0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 7.0], 4, 2);
    assert_eq!(m.pivot_in_column(0, 0), Some(0));
    assert_eq!(m.pivot_in_column(0, 1), Some(2));
    assert_eq!(m.pivot_in_column(0, 3), None);
    assert_eq!(m.pivot_in_column(1, 0), Some(3));
}

#[test]
fn test_the_row_operations_refuse_the_first_row_past_the_end_in_either_position() {
    let mut m = f64s(&GRID, 3, 4);
    let refused = out_of_bounds((3, 0), (3, 4));
    assert_eq!(m.swap_rows(3, 0), refused);
    assert_eq!(m.swap_rows(0, 3), refused);
    assert_eq!(m.swap_rows(3, 3), refused);
    assert_eq!(m.scale_row(3, &2.0, 0), refused);
    assert_eq!(m.axpy_rows(3, 0, &1.0, 0), refused);
    assert_eq!(m.axpy_rows(0, 3, &1.0, 0), refused);
    assert_eq!(m.as_slice(), &GRID);
}

#[test]
fn test_the_same_product_over_gf2_is_the_integer_product_reduced() {
    let (a, b) = (digits(3, 4), digits(4, 2));
    let reduce = |m: &DenseMatrix<i64>| {
        let bits = m
            .as_slice()
            .iter()
            .map(|&v| Gf2::from_i64_mod2(v))
            .collect();
        DenseMatrix::from_vec(bits, m.rows(), m.cols()).expect("the shape is kept")
    };
    assert_eq!(reduce(&a) * reduce(&b), reduce(&(a * b)));
}
