/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every operation on the bit-packed matrix, at the widths either side of a word boundary, against
//! a model that stores one `bool` per entry and knows nothing about words.
//!
//! After each operation the whole packed matrix is compared with the model, and so are the padding
//! bits: the ones counted over a row's words must be the ones in the model's row. A stray bit past
//! the last column is invisible to `get` and breaks `==`, `is_zero` and every whole-word operation.

use deep_causality_linear::{
    CsrMatrix, LinearError, LinearErrorEnum, MatrixBuild, MatrixView, PackedGf2, RowOps,
    csr_to_packed_gf2_mod2, dense_gf2_to_packed, dense_to_csr, packed_to_dense_gf2,
};
use deep_causality_num::{Gf2, NaturalNumber, One, Zero};
use std::fmt::Debug;

const WIDTHS: [usize; 11] = [1, 7, 8, 9, 17, 63, 64, 65, 127, 128, 129];

/// The oracle: a row-major `Vec<bool>` with its shape.
#[derive(Clone)]
struct Model {
    bits: Vec<bool>,
    rows: usize,
    cols: usize,
}

impl Model {
    /// Pseudo-random bits from SplitMix64, so that no two rows or columns are alike.
    fn random(seed: u64, rows: usize, cols: usize) -> Self {
        let mut state = seed;
        let mut next = || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) & 1 == 1
        };
        let bits = (0..rows * cols).map(|_| next()).collect();
        Self { bits, rows, cols }
    }

    fn at(&self, i: usize, j: usize) -> bool {
        self.bits[i * self.cols + j]
    }

    fn put(&mut self, i: usize, j: usize, v: bool) {
        self.bits[i * self.cols + j] = v;
    }

    fn pack<W: NaturalNumber + Debug>(&self) -> PackedGf2<W> {
        let cells: Vec<Gf2> = self.bits.iter().map(|&b| Gf2::new(b)).collect();
        PackedGf2::from_slice(&cells, self.rows, self.cols).expect("the model carries its shape")
    }

    /// Shape, every entry, and zero padding.
    fn check<W: NaturalNumber + Debug>(&self, m: &PackedGf2<W>, what: &str) {
        assert_eq!(m.shape(), (self.rows, self.cols), "{what}: shape");
        let wpr = m.words_per_row();
        assert_eq!(
            m.as_words().len(),
            self.rows * wpr,
            "{what}: words allocated"
        );
        for i in 0..self.rows {
            for j in 0..self.cols {
                assert_eq!(
                    m.get(i, j).expect("inside the shape").bit(),
                    self.at(i, j),
                    "{what}: {}x{} at ({i}, {j})",
                    self.rows,
                    self.cols
                );
            }
            let stored: usize = m.as_words()[i * wpr..(i + 1) * wpr]
                .iter()
                .map(|w| w.count_ones() as usize)
                .sum();
            let expected = (0..self.cols).filter(|&j| self.at(i, j)).count();
            assert_eq!(stored, expected, "{what}: row {i} has padding bits set");
        }
    }
}

fn at_each_width(f: impl Fn(usize)) {
    WIDTHS.iter().for_each(|&w| f(w));
}

// ---- construction and entry access --------------------------------------------------------------

fn check_construction<W: NaturalNumber + Debug>(cols: usize) {
    let model = Model::random(cols as u64, 3, cols);
    let packed = model.pack::<W>();
    model.check(&packed, "from_slice");
    assert_eq!(
        packed.words_per_row(),
        cols.div_ceil(PackedGf2::<W>::bits_per_word())
    );

    // Odd integers of either sign are the one, even integers of either sign are the zero.
    let integers: Vec<i64> = model
        .bits
        .iter()
        .enumerate()
        .map(|(k, &b)| match (b, k % 3) {
            (true, 0) => 1,
            (true, 1) => -1,
            (true, _) => i64::MAX,
            (false, 0) => 0,
            (false, 1) => -2,
            (false, _) => i64::MIN,
        })
        .collect();
    let reduced =
        PackedGf2::<W>::from_i64_mod2(&integers, 3, cols).expect("the shape fits the buffer");
    assert_eq!(reduced, packed, "from_i64_mod2");

    // Written entry by entry over a matrix of ones, so that `set` has to clear as well as set.
    let mut written =
        PackedGf2::<W>::from_slice(&vec![Gf2::ONE; 3 * cols], 3, cols).expect("the shape fits");
    for i in 0..3 {
        for j in 0..cols {
            written
                .set(i, j, Gf2::new(model.at(i, j)))
                .expect("inside the shape");
        }
    }
    assert_eq!(written, packed, "set");
}

#[test]
fn test_the_three_ways_in_agree_at_every_width() {
    at_each_width(check_construction::<u8>);
    at_each_width(check_construction::<u64>);
    at_each_width(check_construction::<u128>);
}

#[test]
fn test_a_single_set_bit_lands_on_its_own_entry() {
    at_each_width(|cols| {
        for j in 0..cols {
            let mut m: PackedGf2<u64> = PackedGf2::zeros(2, cols);
            m.set(1, j, Gf2::ONE).expect("inside the shape");
            let mut model = Model {
                bits: vec![false; 2 * cols],
                rows: 2,
                cols,
            };
            model.put(1, j, true);
            model.check(&m, "one bit");
            m.set(1, j, Gf2::ZERO).expect("inside the shape");
            assert!(m.is_zero(), "clearing ({cols}, {j}) restores zero");
        }
    });
}

#[test]
fn test_packing_round_trips_through_dense_and_csr() {
    at_each_width(|cols| {
        let model = Model::random(100 + cols as u64, 4, cols);
        let packed = model.pack::<u64>();

        let dense = packed_to_dense_gf2(&packed);
        let from_dense: Vec<bool> = dense.as_slice().iter().map(|g| g.bit()).collect();
        assert_eq!(from_dense, model.bits, "row-major order at width {cols}");
        let back: PackedGf2<u64> = dense_gf2_to_packed(&dense).expect("the shape is carried");
        assert_eq!(back, packed);

        let csr = dense_to_csr(&dense);
        assert_eq!(
            csr.values().len(),
            model.bits.iter().filter(|&&b| b).count()
        );

        // Through the boundary-operator alphabet, with the sign alternating by column.
        let triplets: Vec<(usize, usize, i8)> = (0..4)
            .flat_map(|i| (0..cols).map(move |j| (i, j)))
            .filter(|&(i, j)| model.at(i, j))
            .map(|(i, j)| (i, j, if j % 2 == 0 { 1 } else { -1 }))
            .collect();
        let signed = CsrMatrix::from_triplets(4, cols, &triplets).expect("inside the shape");
        assert_eq!(csr_to_packed_gf2_mod2::<u64>(&signed), packed);
    });
}

// ---- the operators ------------------------------------------------------------------------------

fn check_addition<W: NaturalNumber + Debug>(cols: usize) {
    let a = Model::random(1, 3, cols);
    let b = Model::random(2, 3, cols);
    let mut sum = a.clone();
    for (s, &r) in sum.bits.iter_mut().zip(&b.bits) {
        *s = *s != r;
    }
    sum.check(&(a.pack::<W>() + b.pack::<W>()), "add");
    sum.check(&(a.pack::<W>() - b.pack::<W>()), "sub");
    a.check(&(-a.pack::<W>()), "neg");
}

#[test]
fn test_addition_and_subtraction_are_the_entrywise_exclusive_or() {
    at_each_width(check_addition::<u8>);
    at_each_width(check_addition::<u64>);
}

/// `A · B` on an `m x k` and a `k x n` matrix with `m`, `k` and `n` all different.
fn check_product<W: NaturalNumber + Debug>(k: usize) {
    let (m, n) = (3, 10);
    let a = Model::random(3, m, k);
    let b = Model::random(4, k, n);
    let mut expected = Model {
        bits: vec![false; m * n],
        rows: m,
        cols: n,
    };
    for i in 0..m {
        for j in 0..n {
            let shared = (0..k).filter(|&t| a.at(i, t) && b.at(t, j)).count();
            expected.put(i, j, shared % 2 == 1);
        }
    }
    expected.check(&(a.pack::<W>() * b.pack::<W>()), "mul");
}

#[test]
fn test_the_product_of_rectangular_matrices_is_the_parity_of_the_shared_ones() {
    at_each_width(check_product::<u8>);
    at_each_width(check_product::<u64>);
}

#[test]
fn test_the_identity_is_a_two_sided_unit_and_nothing_near_it_is() {
    at_each_width(|n| {
        let i: PackedGf2<u64> = PackedGf2::identity(n);
        assert!(i.is_one(), "order {n}");
        let a = Model::random(5, n, n).pack::<u64>();
        assert_eq!(a.clone() * i.clone(), a);
        assert_eq!(i.clone() * a.clone(), a);

        // One wrong entry, on the diagonal and at the far off-diagonal corners.
        for (r, c) in [(n - 1, n - 1), (0, n - 1), (n - 1, 0)] {
            let mut near = i.clone();
            let flipped = !near.get(r, c).expect("inside the shape").bit();
            near.set(r, c, Gf2::new(flipped)).expect("inside the shape");
            assert!(!near.is_one(), "order {n} with ({r}, {c}) flipped");
        }
    });
}

#[test]
fn test_ones_down_the_diagonal_of_a_rectangle_are_not_the_identity() {
    for (r, c) in [(2, 3), (3, 2)] {
        let mut m: PackedGf2<u8> = PackedGf2::zeros(r, c);
        for i in 0..2 {
            m.set(i, i, Gf2::ONE).expect("inside the shape");
        }
        assert!(!m.is_one(), "{r}x{c}");
    }
}

#[test]
fn test_scaling_keeps_the_shape_and_every_bit() {
    at_each_width(|cols| {
        let a = Model::random(6, 3, cols);
        let zero = Model {
            bits: vec![false; 3 * cols],
            rows: 3,
            cols,
        };
        a.check(&(a.pack::<u64>() * Gf2::ONE), "times one");
        zero.check(&(a.pack::<u64>() * Gf2::ZERO), "times zero");
        let mut m = a.pack::<u64>();
        m *= Gf2::ONE;
        a.check(&m, "assign one");
        m *= Gf2::ZERO;
        zero.check(&m, "assign zero");
    });
}

#[test]
fn test_shapes_that_hold_nothing() {
    for (r, c) in [(0, 0), (0, 5), (5, 0)] {
        let m: PackedGf2<u8> = PackedGf2::zeros(r, c);
        assert_eq!(m.shape(), (r, c));
        assert!(m.is_empty() && m.is_zero());
        assert_eq!(m.as_words().len(), 0);
        assert_eq!((m.clone() + m.clone()).shape(), (r, c));
    }
    // An empty inner dimension leaves an empty sum in every entry, which is zero.
    let p = PackedGf2::<u8>::zeros(2, 0) * PackedGf2::<u8>::zeros(0, 3);
    assert_eq!(p, PackedGf2::zeros(2, 3));
    assert!(PackedGf2::<u8>::zeros(0, 0).is_one(), "the empty identity");
    assert!(!PackedGf2::<u8>::zeros(0, 5).is_one());
    assert_eq!(PackedGf2::<u8>::one(), PackedGf2::identity(1));
}

// ---- the row operations -------------------------------------------------------------------------

#[test]
fn test_swapping_exchanges_whole_rows_and_no_others() {
    at_each_width(|cols| {
        let model = Model::random(7, 4, cols);
        for (a, b) in [(0, 3), (3, 1), (2, 2)] {
            let mut m = model.pack::<u8>();
            m.swap_rows(a, b).expect("inside the shape");
            let mut expected = model.clone();
            for j in 0..cols {
                expected.put(a, j, model.at(b, j));
                expected.put(b, j, model.at(a, j));
            }
            expected.check(&m, "swap_rows");
        }
    });
}

#[test]
fn test_scaling_a_row_by_zero_clears_it_from_the_given_column() {
    at_each_width(|cols| {
        let model = Model::random(8, 3, cols);
        for from in [0, 1, cols / 2, cols - 1, cols] {
            let mut m = model.pack::<u8>();
            m.scale_row(1, &Gf2::ONE, from).expect("inside the shape");
            model.check(&m, "scale by one");
            m.scale_row(1, &Gf2::ZERO, from).expect("inside the shape");
            let mut expected = model.clone();
            (from..cols).for_each(|j| expected.put(1, j, false));
            expected.check(&m, "scale by zero");
        }
    });
}

/// The elimination's use of the operation: the source row is zero to the left of `from_col`, so
/// the update is exact at every starting column, inside a word as well as at its edge.
#[test]
fn test_the_row_update_from_every_starting_column() {
    at_each_width(|cols| {
        for from in 0..=cols {
            let mut model = Model::random(9, 3, cols);
            (0..from).for_each(|j| model.put(2, j, false));

            let mut m = model.pack::<u8>();
            m.axpy_rows(0, 2, &Gf2::ZERO, from)
                .expect("inside the shape");
            model.check(&m, "axpy with a zero factor");

            m.axpy_rows(0, 2, &Gf2::ONE, from)
                .expect("inside the shape");
            let mut expected = model.clone();
            for j in 0..cols {
                expected.put(0, j, model.at(0, j) != model.at(2, j));
            }
            expected.check(&m, "axpy with a unit factor");
        }
    });
}

#[test]
fn test_the_row_update_leaves_the_words_before_the_starting_column() {
    // Both rows are all ones, so every word the update touches becomes zero.
    let ones = vec![Gf2::ONE; 2 * 24];
    for from in 0..24 {
        let mut m: PackedGf2<u8> = PackedGf2::from_slice(&ones, 2, 24).expect("the shape fits");
        m.axpy_rows(1, 0, &Gf2::ONE, from)
            .expect("inside the shape");
        let expected: Vec<u8> = (0..3)
            .map(|k| if k < from / 8 { 0xFF } else { 0 })
            .collect();
        assert_eq!(&m.as_words()[3..], &expected[..], "from column {from}");
        assert_eq!(
            &m.as_words()[..3],
            &[0xFF; 3],
            "the source row is read only"
        );
    }
}

#[test]
fn test_the_pivot_search_finds_the_first_one_at_or_below_the_row() {
    at_each_width(|cols| {
        let model = Model::random(10, 6, cols);
        let m = model.pack::<u8>();
        for j in 0..cols {
            for from in 0..=6 {
                let expected = (from..6).find(|&i| model.at(i, j));
                assert_eq!(
                    m.pivot_in_column(j, from),
                    expected,
                    "column {j} from {from}"
                );
            }
        }
    });
}

#[test]
fn test_a_column_outside_the_shape_has_no_pivot() {
    // Column 8 of an 8-column byte matrix is bit 0 of the next row's word. The dense matrix, which
    // takes the search from the trait's default, answers the same question.
    let m: PackedGf2<u8> = PackedGf2::from_slice(&[Gf2::ONE; 16], 2, 8).expect("the shape fits");
    let dense = packed_to_dense_gf2(&m);
    for col in [8, 9, 64] {
        for from in 0..=2 {
            assert_eq!(dense.pivot_in_column(col, from), None);
            assert_eq!(
                m.pivot_in_column(col, from),
                None,
                "column {col} from {from}"
            );
        }
    }
}

// ---- refusals -----------------------------------------------------------------------------------

#[test]
fn test_the_first_index_past_either_edge_is_refused() {
    let model = Model::random(11, 2, 9);
    let mut m = model.pack::<u8>();
    let shape = (2, 9);
    for index in [(2, 0), (0, 9), (2, 9)] {
        let e = LinearError(LinearErrorEnum::IndexOutOfBounds { index, shape });
        assert_eq!(m.get(index.0, index.1), Err(e.clone()));
        assert_eq!(m.set(index.0, index.1, Gf2::ONE), Err(e));
    }
    let row_two = Err(LinearError(LinearErrorEnum::IndexOutOfBounds {
        index: (2, 0),
        shape,
    }));
    assert_eq!(m.swap_rows(2, 0), row_two);
    assert_eq!(m.swap_rows(0, 2), row_two);
    assert_eq!(m.swap_rows(2, 2), row_two);
    assert_eq!(m.scale_row(2, &Gf2::ZERO, 0), row_two);
    assert_eq!(m.axpy_rows(2, 0, &Gf2::ONE, 0), row_two);
    assert_eq!(m.axpy_rows(0, 2, &Gf2::ONE, 0), row_two);
    model.check(&m, "after refusals");
}

#[test]
fn test_a_shape_whose_entry_count_does_not_fit_a_usize_is_refused() {
    // The product wraps to zero, which is the length of the buffer offered.
    let (rows, cols) = (1usize << (usize::BITS - 1), 2);
    let expected = LinearError(LinearErrorEnum::ShapeMismatch {
        left: (rows, cols),
        right: (0, 1),
    });
    assert_eq!(
        PackedGf2::<u64>::from_slice(&[], rows, cols),
        Err(expected.clone())
    );
    assert_eq!(
        PackedGf2::<u64>::from_i64_mod2(&[], rows, cols),
        Err(expected)
    );
}

#[test]
#[should_panic(expected = "the word count of the shape must fit a usize")]
fn test_zeros_refuses_a_word_count_that_does_not_fit_a_usize() {
    // Four words per row, so the count wraps to zero: a shape with no storage behind it.
    let _: PackedGf2<u64> = PackedGf2::zeros(1 << (usize::BITS - 2), 256);
}

#[test]
fn test_a_buffer_of_the_wrong_length_is_refused_by_both_constructors() {
    for len in [5usize, 7] {
        let expected = LinearError(LinearErrorEnum::ShapeMismatch {
            left: (2, 3),
            right: (len, 1),
        });
        assert_eq!(
            PackedGf2::<u8>::from_slice(&vec![Gf2::ONE; len], 2, 3),
            Err(expected.clone())
        );
        assert_eq!(
            PackedGf2::<u8>::from_i64_mod2(&vec![1; len], 2, 3),
            Err(expected)
        );
    }
}

#[test]
#[should_panic(expected = "shape mismatch in add")]
fn test_addition_refuses_two_shapes_with_the_same_word_count() {
    let _ = PackedGf2::<u8>::zeros(2, 3) + PackedGf2::<u8>::zeros(2, 4);
}

#[test]
#[should_panic(expected = "shape mismatch in sub")]
fn test_subtraction_refuses_two_shapes_with_the_same_word_count() {
    let _ = PackedGf2::<u8>::zeros(2, 3) - PackedGf2::<u8>::zeros(2, 4);
}

#[test]
#[should_panic(expected = "inner dimension mismatch in mul")]
fn test_multiplication_refuses_inner_dimensions_that_do_not_meet() {
    let _ = PackedGf2::<u8>::zeros(2, 3) * PackedGf2::<u8>::zeros(4, 2);
}
