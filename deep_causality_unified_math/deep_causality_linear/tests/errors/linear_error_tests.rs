/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_linear::{DenseMatrix, LinearError, LinearErrorEnum, MatrixBuild, MatrixView};

/// One value of every variant with its rendered text. Payload numbers are pairwise different within
/// a variant, so two that are exchanged in the message, or in a constructor, change the text.
fn every_variant() -> Vec<(LinearError, LinearErrorEnum, &'static str)> {
    vec![
        (
            LinearError::IndexOutOfBounds((3, 1), (2, 5)),
            LinearErrorEnum::IndexOutOfBounds {
                index: (3, 1),
                shape: (2, 5),
            },
            "Index out of bounds: (3, 1) is outside a 2x5 matrix.",
        ),
        (
            LinearError::ShapeMismatch((2, 3), (4, 5)),
            LinearErrorEnum::ShapeMismatch {
                left: (2, 3),
                right: (4, 5),
            },
            "Shape mismatch: left is 2x3, right is 4x5.",
        ),
        (
            LinearError::InnerDimensionMismatch(3, 7),
            LinearErrorEnum::InnerDimensionMismatch {
                left_cols: 3,
                right_rows: 7,
            },
            "Inner dimension mismatch: left has 3 columns, right has 7 rows.",
        ),
        (
            LinearError::LengthMismatch(4, 9),
            LinearErrorEnum::LengthMismatch {
                expected: 4,
                found: 9,
            },
            "Length mismatch: expected 4, found 9.",
        ),
        (
            LinearError::NotSquare((2, 5)),
            LinearErrorEnum::NotSquare { shape: (2, 5) },
            "Not square: this operation needs a square matrix, got 2x5.",
        ),
        (
            LinearError::Singular(6),
            LinearErrorEnum::Singular { at_column: 6 },
            "Singular: no pivot available in column 6.",
        ),
        (
            LinearError::ZeroDiagonal(6),
            LinearErrorEnum::ZeroDiagonal { at_index: 6 },
            "Zero diagonal: entry 6 on the diagonal is zero, so the substitution cannot divide by it.",
        ),
        (
            LinearError::WrongTriangle((0, 2)),
            LinearErrorEnum::WrongTriangle { at: (0, 2) },
            "Wrong triangle: a non-zero entry at (0, 2) is outside the expected triangle.",
        ),
        (
            LinearError::NotBinary((0, 2)),
            LinearErrorEnum::NotBinary { at: (0, 2) },
            "Not binary: the entry at (0, 2) is outside {0, 1} and cannot be packed into GF(2).",
        ),
        (
            LinearError::Overflow("fraction-free determinant"),
            LinearErrorEnum::Overflow {
                operation: "fraction-free determinant",
            },
            "Overflow: fraction-free determinant produced a value the scalar type cannot hold. The exact result exists in the unbounded structure; it does not fit this representation.",
        ),
        (
            LinearError::NotPositiveDefinite(6),
            LinearErrorEnum::NotPositiveDefinite { at_index: 6 },
            "Not positive definite: the Cholesky radicand at diagonal entry 6 is not positive, so the matrix has no Cholesky factor. It may still be invertible.",
        ),
        (
            LinearError::EmptyMatrix(),
            LinearErrorEnum::EmptyMatrix,
            "Empty matrix: the operation has no meaning on an empty matrix.",
        ),
    ]
}

#[test]
fn test_every_variant_renders_its_text_through_both_types() {
    for (error, variant, text) in every_variant() {
        assert_eq!(error.to_string(), text);
        assert_eq!(variant.to_string(), text);
    }
}

#[test]
fn test_every_named_constructor_builds_its_own_variant() {
    for (error, variant, _) in every_variant() {
        assert_eq!(error.kind(), &variant);
        assert_eq!(LinearError::new(variant), error);
    }
}

#[test]
fn test_the_variants_are_pairwise_distinct_at_equal_payloads() {
    // `Singular`, `ZeroDiagonal` and `NotPositiveDefinite` all carry 6 here, and `WrongTriangle`
    // and `NotBinary` both carry (0, 2), so only the variant separates them.
    let all = every_variant();
    for (i, (a, _, _)) in all.iter().enumerate() {
        for (j, (b, _, _)) in all.iter().enumerate() {
            assert_eq!(a == b, i == j, "{a:?} against {b:?}");
        }
    }
}

#[test]
fn test_no_variant_reports_an_underlying_source() {
    use core::error::Error;
    for (error, variant, _) in every_variant() {
        assert!(error.source().is_none(), "{error:?}");
        assert!(variant.source().is_none(), "{variant:?}");
    }
}

#[test]
fn test_errors_compare_and_clone() {
    let a = LinearError::Singular(1);
    assert_eq!(a.clone(), a);
    assert_ne!(a, LinearError::Singular(2));
    assert_ne!(a, LinearError::EmptyMatrix());
}

#[test]
fn test_errors_are_debug() {
    let s = format!("{:?}", LinearError::NotSquare((1, 2)));
    assert!(s.contains("NotSquare"), "{s}");
}

#[test]
fn test_kind_reports_the_classification_of_an_error_an_operation_produced() {
    // The accessor exists so a caller can match without naming the tuple field. Driven through a
    // real failure rather than a hand-built value, since that is how a caller meets it.
    let m: DenseMatrix<f64> = MatrixBuild::identity(2);
    let e = m.get(0, 7).unwrap_err();
    assert!(
        matches!(
            e.kind(),
            LinearErrorEnum::IndexOutOfBounds {
                index: (0, 7),
                shape: (2, 2)
            }
        ),
        "got {:?}",
        e.kind()
    );
}
