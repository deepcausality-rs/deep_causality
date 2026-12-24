/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `Default` for `CsrMatrix`, ported from `deep_causality_sparse`.
//!
//! The claim under test is that `default()` and `new()` build the same empty matrix, and that the
//! empty matrix they build satisfies the CSR invariants.

use deep_causality_linear::CsrMatrix;

#[test]
fn test_default_agrees_with_new_on_every_field() {
    let default_matrix: CsrMatrix<f64> = CsrMatrix::default();
    let new_matrix: CsrMatrix<f64> = CsrMatrix::new();
    assert_eq!(default_matrix, new_matrix);
}

#[test]
fn test_default_is_the_empty_shape() {
    let m: CsrMatrix<f64> = CsrMatrix::default();
    assert_eq!(m.shape(), (0, 0));
    assert!(m.values().is_empty());
    assert!(m.col_indices().is_empty());
}

#[test]
fn test_default_carries_no_row_pointers() {
    // The `rows + 1` invariant governs a matrix with rows. The default has none, so its pointer
    // array is empty.
    let m: CsrMatrix<f64> = CsrMatrix::default();
    assert!(m.row_indices().is_empty());
    assert!(m.col_indices().is_empty());
    assert!(m.values().is_empty());
}

#[test]
fn test_default_and_with_capacity_disagree_on_the_empty_row_pointer() {
    // `new()` and `default()` leave the row-pointer array empty; `with_capacity(0, 0, 0)` builds
    // `rows + 1` pointers, which is `[0]`. `PartialEq` compares the arrays, so the two zero-shaped
    // matrices are unequal.
    let default_made: CsrMatrix<f64> = CsrMatrix::default();
    let capacity_made: CsrMatrix<f64> = CsrMatrix::with_capacity(0, 0, 0);

    assert!(default_made.row_indices().is_empty());
    assert_eq!(capacity_made.row_indices(), &vec![0]);
    assert_ne!(default_made, capacity_made, "the row pointers differ");

    // What they do agree on, which is everything a caller can actually use.
    assert_eq!(default_made.shape(), capacity_made.shape());
    assert!(default_made.values().is_empty() && capacity_made.values().is_empty());
    assert!(default_made.col_indices().is_empty() && capacity_made.col_indices().is_empty());
}
