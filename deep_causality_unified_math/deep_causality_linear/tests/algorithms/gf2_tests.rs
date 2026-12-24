/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Exact mod-2 elimination: the closure condition for qcl-gaps.md G-01.

use deep_causality_linear::utils_tests::fixtures_matrix::*;
use deep_causality_linear::{
    MatrixBuild, MatrixView, PackedGf2, image_basis_gf2, kernel_basis_gf2, rank_gf2,
};
use deep_causality_num::Gf2;

#[test]
fn test_rank_of_a_known_matrix_over_gf2() {
    let (d, r, c) = ranks_disagree_3x3();
    let m: PackedGf2<u64> = PackedGf2::from_i64_mod2(&d, r, c).unwrap();
    let over_f2 = rank_gf2(&m).unwrap();
    assert_eq!(over_f2, RANKS_DISAGREE_GF2_RANK);
    assert!(
        over_f2 < RANKS_DISAGREE_RATIONAL_RANK,
        "the F2 rank must be the smaller one"
    );
}

#[test]
fn test_rank_of_the_zero_matrix_is_zero() {
    let m: PackedGf2<u64> = PackedGf2::zeros(3, 3);
    assert_eq!(rank_gf2(&m).unwrap(), 0);
}

#[test]
fn test_rank_of_the_identity_is_its_order() {
    let m: PackedGf2<u8> = PackedGf2::identity(5);
    assert_eq!(rank_gf2(&m).unwrap(), 5);
}

#[test]
fn test_kernel_vectors_are_annihilated() {
    let (d, r, c) = ranks_disagree_3x3();
    let m: PackedGf2<u64> = PackedGf2::from_i64_mod2(&d, r, c).unwrap();
    let kernel = kernel_basis_gf2(&m).unwrap();
    // M * v = 0 over F2 for every column v of the kernel basis.
    for k in 0..kernel.cols() {
        for i in 0..m.rows() {
            let mut acc = Gf2::ZERO;
            for j in 0..m.cols() {
                acc += m.get(i, j).unwrap() * kernel.get(j, k).unwrap();
            }
            assert_eq!(
                acc,
                Gf2::ZERO,
                "kernel vector {k} not annihilated at row {i}"
            );
        }
    }
}

#[test]
fn test_the_kernel_basis_has_cols_minus_rank_elements() {
    let (d, r, c) = ranks_disagree_3x3();
    let m: PackedGf2<u64> = PackedGf2::from_i64_mod2(&d, r, c).unwrap();
    let rank = rank_gf2(&m).unwrap();
    let kernel = kernel_basis_gf2(&m).unwrap();
    assert_eq!(kernel.cols(), m.cols() - rank);
}

#[test]
fn test_the_image_basis_has_rank_elements() {
    let (d, r, c) = ranks_disagree_3x3();
    let m: PackedGf2<u64> = PackedGf2::from_i64_mod2(&d, r, c).unwrap();
    let rank = rank_gf2(&m).unwrap();
    assert_eq!(image_basis_gf2(&m).unwrap().cols(), rank);
}

#[test]
fn test_the_zero_matrix_has_a_full_kernel_and_an_empty_image() {
    let m: PackedGf2<u64> = PackedGf2::zeros(3, 4);
    assert_eq!(rank_gf2(&m).unwrap(), 0);
    assert_eq!(kernel_basis_gf2(&m).unwrap().cols(), 4);
    assert_eq!(image_basis_gf2(&m).unwrap().cols(), 0);
}

#[test]
fn test_two_word_widths_agree_on_rank() {
    let (d, r, c) = ranks_disagree_3x3();
    let narrow: PackedGf2<u8> = PackedGf2::from_i64_mod2(&d, r, c).unwrap();
    let wide: PackedGf2<u64> = PackedGf2::from_i64_mod2(&d, r, c).unwrap();
    assert_eq!(rank_gf2(&narrow).unwrap(), rank_gf2(&wide).unwrap());
}

#[test]
fn test_a_column_count_past_a_word_boundary_does_not_change_the_rank() {
    // At u8 the boundary is column 8, so a 10-column matrix crosses it inside one row.
    let mut narrow: PackedGf2<u8> = PackedGf2::zeros(2, 10);
    let mut wide: PackedGf2<u64> = PackedGf2::zeros(2, 10);
    for (i, j) in [(0usize, 0usize), (0, 9), (1, 5)] {
        narrow.set(i, j, Gf2::ONE).unwrap();
        wide.set(i, j, Gf2::ONE).unwrap();
    }
    assert_eq!(rank_gf2(&narrow).unwrap(), 2);
    assert_eq!(rank_gf2(&narrow).unwrap(), rank_gf2(&wide).unwrap());
}

// ---- against enumeration, and across the word boundary -------------------------------------------

/// Every `x` with `M x = 0`, by trying all `2^cols` vectors. Rows and vectors are bit masks.
fn kernel_by_enumeration(rows: &[u32], cols: usize) -> Vec<u32> {
    (0..1u32 << cols)
        .filter(|x| rows.iter().all(|r| (r & x).count_ones() % 2 == 0))
        .collect()
}

fn from_masks(rows: &[u32], cols: usize) -> PackedGf2<u8> {
    let mut m = PackedGf2::zeros(rows.len(), cols);
    for (i, r) in rows.iter().enumerate() {
        for j in 0..cols {
            m.set(i, j, Gf2::new(r >> j & 1 == 1)).unwrap();
        }
    }
    m
}

/// The masks of the columns of a basis matrix.
fn column_masks(m: &PackedGf2<u8>) -> Vec<u32> {
    (0..m.cols())
        .map(|k| (0..m.rows()).fold(0, |acc, i| acc | u32::from(m.get(i, k).unwrap().bit()) << i))
        .collect()
}

/// All 𝔽₂ sums of a set of vectors, sorted, repeats kept: a dependent set repeats itself.
fn span(vectors: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = (0..1u32 << vectors.len())
        .map(|pick| {
            vectors
                .iter()
                .enumerate()
                .filter(|(k, _)| pick >> k & 1 == 1)
                .fold(0, |acc, (_, v)| acc ^ v)
        })
        .collect();
    out.sort_unstable();
    out
}

/// Every 3x3 matrix over 𝔽₂, and every 2x4 and 4x2.
#[test]
fn test_rank_kernel_and_image_match_enumeration_for_every_small_matrix() {
    for (r, c) in [(3usize, 3usize), (2, 4), (4, 2)] {
        for code in 0..1u32 << (r * c) {
            let rows: Vec<u32> = (0..r).map(|i| code >> (i * c) & ((1 << c) - 1)).collect();
            let m = from_masks(&rows, c);
            let kernel = kernel_by_enumeration(&rows, c);

            // Rank–nullity: the kernel has `2^(cols − rank)` elements.
            let rank = rank_gf2(&m).unwrap();
            assert_eq!(kernel.len(), 1 << (c - rank), "{rows:?}");
            // The basis spans the kernel, each element once.
            assert_eq!(span(&column_masks(&kernel_basis_gf2(&m).unwrap())), kernel);

            let mut image = span(&column_masks(&m));
            image.dedup();
            assert_eq!(span(&column_masks(&image_basis_gf2(&m).unwrap())), image);
        }
    }
}

/// Fills an `r × c` matrix of rank `rank` whose pivots straddle the 64-bit boundary.
///
/// The first `rank` rows are an echelon form with leading ones in the last `rank` columns, and the
/// remaining rows are sums of consecutive pairs of those.
fn straddling(r: usize, c: usize, rank: usize) -> Vec<Vec<bool>> {
    let mut rows: Vec<Vec<bool>> = (0..rank)
        .map(|i| {
            let lead = c - rank + i;
            (0..c)
                .map(|j| j == lead || (j > lead && (i * 5 + j * 3) % 4 == 1))
                .collect()
        })
        .collect();
    for i in rank..r {
        let (a, b) = (rows[i % rank].clone(), rows[(i + 1) % rank].clone());
        rows.push(a.iter().zip(&b).map(|(x, y)| x ^ y).collect());
    }
    // Reversed, so the pivot search has to look past rows whose leading one is further right.
    rows.reverse();
    rows
}

fn check_across_words<W: deep_causality_num::NaturalNumber>() {
    for c in [63usize, 64, 65, 129] {
        let (r, rank) = (9usize, 6usize);
        let rows = straddling(r, c, rank);
        let mut m: PackedGf2<W> = PackedGf2::zeros(r, c);
        for (i, row) in rows.iter().enumerate() {
            for (j, &bit) in row.iter().enumerate() {
                m.set(i, j, Gf2::new(bit)).unwrap();
            }
        }
        assert_eq!(rank_gf2(&m).unwrap(), rank, "{c} columns");

        let kernel = kernel_basis_gf2(&m).unwrap();
        assert_eq!((kernel.rows(), kernel.cols()), (c, c - rank));
        assert_eq!(rank_gf2(&kernel).unwrap(), c - rank, "independent");
        for k in 0..kernel.cols() {
            for row in &rows {
                let odd = (0..c)
                    .filter(|&j| row[j] && kernel.get(j, k).unwrap().bit())
                    .count()
                    % 2;
                assert_eq!(odd, 0, "{c} columns: kernel vector {k}");
            }
        }

        // The image basis is `rank` independent columns of `m`.
        let image = image_basis_gf2(&m).unwrap();
        assert_eq!((image.rows(), image.cols()), (r, rank));
        assert_eq!(rank_gf2(&image).unwrap(), rank);
        for k in 0..rank {
            assert!(
                (0..c).any(|j| (0..r).all(|i| image.get(i, k).unwrap().bit() == rows[i][j])),
                "{c} columns: image vector {k} is not a column of the matrix"
            );
        }
    }
}

#[test]
fn test_elimination_across_the_word_boundary() {
    check_across_words::<u64>();
    check_across_words::<u8>();
}
