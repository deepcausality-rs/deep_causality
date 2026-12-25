/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_linear::MatrixView;
use deep_causality_topology::{CellularComplex, ChainComplex, LatticeCell, LatticeComplex};
use std::borrow::Cow;

#[test]
fn test_lattice_construction() {
    let lattice = LatticeComplex::<2, f64>::new([10, 10], [true, true]); // Torus
    assert_eq!(lattice.shape(), &[10, 10]);
    assert_eq!(lattice.dim(), 2);
    assert!(lattice.periodic().iter().all(|&p| p));
}

#[test]
fn test_lattice_cell_counting() {
    // 3x3 square grid
    // Vertices: 3*3 = 9
    // Edges:
    //  Horizontal: 3 rows * 2 edges (open) or 3 edges (periodic)
    //  Vertical: same

    // Open
    let open = LatticeComplex::<2, f64>::new([3, 3], [false, false]);
    assert_eq!(open.num_cells(0), 9); // vertices
    // Edges: 3*(3-1) + 3*(3-1) = 6 + 6 = 12
    assert_eq!(open.num_cells(1), 12);
    // Faces: (3-1)*(3-1) = 4
    assert_eq!(open.num_cells(2), 4);

    // Periodic (Torus)
    let periodic = LatticeComplex::<2, f64>::new([3, 3], [true, true]);
    assert_eq!(periodic.num_cells(0), 9);
    // Edges: 3*3 + 3*3 = 18
    assert_eq!(periodic.num_cells(1), 18);
    // Faces: 3*3 = 9
    assert_eq!(periodic.num_cells(2), 9);
}

#[test]
fn test_lattice_iterators() {
    // 2x2 Open
    let lat = LatticeComplex::<2, f64>::new([2, 2], [false, false]);

    // Vertices: (0,0), (1,0), (0,1), (1,1) -> 4
    assert_eq!(lat.cells(0).count(), 4);

    // Edges: (0,0)-h, (0,1)-h, (0,0)-v, (1,0)-v -> 4
    // Vertices are 0..L-1.
    // Horizontal edges connect (i, j) to (i+1, j). Exist if i < L-1.
    // L=2. i=0 exists. i=1 No.
    // Rows j=0, 1. So (0,0) and (0,1) horizontal. (2 edges)
    // Vert same. Total 4.
    assert_eq!(lat.cells(1).count(), 4);

    // Faces: (0,0) -> 1
    assert_eq!(lat.cells(2).count(), 1);
}

// =============================================================================
// boundary() and wrap_cell() tests (Lines 64-95)
// =============================================================================

#[test]
fn test_boundary_periodic_wrapping() {
    // The x-edge at the far end of a 3x4 torus runs from (2, 1) back to (0, 1).
    let lattice = LatticeComplex::<2, f64>::torus([3, 4]);

    assert_eq!(
        lattice.boundary(&LatticeCell::edge([2, 1], 0)),
        [
            (LatticeCell::vertex([0, 1]), 1),
            (LatticeCell::vertex([2, 1]), -1),
        ]
    );
    // Each axis wraps at its own extent.
    assert_eq!(
        lattice.boundary(&LatticeCell::edge([2, 3], 1)),
        [
            (LatticeCell::vertex([2, 0]), 1),
            (LatticeCell::vertex([2, 3]), -1),
        ]
    );
}

#[test]
fn test_boundary_open_drops_out_of_bounds() {
    // An x-edge starting at the last column would end outside the open lattice; only its near
    // end is a cell of the lattice.
    let lattice = LatticeComplex::<2, f64>::open([3, 4]);

    assert_eq!(
        lattice.boundary(&LatticeCell::edge([2, 1], 0)),
        [(LatticeCell::vertex([2, 1]), -1)]
    );
    // One column earlier both ends exist.
    assert_eq!(
        lattice.boundary(&LatticeCell::edge([1, 1], 0)),
        [
            (LatticeCell::vertex([2, 1]), 1),
            (LatticeCell::vertex([1, 1]), -1),
        ]
    );
}

#[test]
fn test_wrap_cell_periodic_modulo() {
    // A position beyond the extent is reduced modulo the extent, not merely reset to zero.
    let lattice = LatticeComplex::<2, f64>::torus([5, 3]);

    assert_eq!(
        lattice.boundary(&LatticeCell::edge([7, 0], 0)),
        [
            (LatticeCell::vertex([3, 0]), 1),
            (LatticeCell::vertex([2, 0]), -1),
        ]
    );
}

#[test]
fn test_wrap_cell_mixed_boundaries() {
    // Periodic in dim 0, open in dim 1.
    let lattice = LatticeComplex::<2, f64>::new([3, 4], [true, false]);

    // The face at the last column wraps in x and keeps all four edges.
    assert_eq!(
        lattice.boundary(&LatticeCell::new([2, 1], 0b11)),
        [
            (LatticeCell::edge([0, 1], 1), 1),
            (LatticeCell::edge([2, 1], 1), -1),
            (LatticeCell::edge([2, 2], 0), -1),
            (LatticeCell::edge([2, 1], 0), 1),
        ]
    );
    // A y-edge starting at the last row loses its far end.
    assert_eq!(
        lattice.boundary(&LatticeCell::edge([0, 3], 1)),
        [(LatticeCell::vertex([0, 3]), -1)]
    );
}

// =============================================================================
// max_dim() tests (Lines 218-220)
// =============================================================================

#[test]
fn test_max_dim_2d() {
    let lattice = LatticeComplex::<2, f64>::new([4, 4], [false, false]);
    assert_eq!(lattice.max_dim(), 2, "2D lattice should have max_dim=2");
}

#[test]
fn test_max_dim_3d() {
    let lattice = LatticeComplex::<3, f64>::cubic_torus(3);
    assert_eq!(lattice.max_dim(), 3, "3D lattice should have max_dim=3");
}

#[test]
fn test_max_dim_4d() {
    let lattice = LatticeComplex::<4, f64>::hypercubic_torus(2);
    assert_eq!(lattice.max_dim(), 4, "4D lattice should have max_dim=4");
}

// =============================================================================
// boundary_matrix() tests (Lines 222-243)
// =============================================================================

#[test]
fn test_boundary_matrix_2d_open() {
    let lattice = LatticeComplex::<2, f64>::square_open(3);

    // Get boundary matrix ∂_1 (edges -> vertices)
    let bdry_1 = lattice.boundary_matrix(1);
    let (rows, cols) = bdry_1.shape();

    // rows = num_cells(0) = 9 vertices
    // cols = num_cells(1) = 12 edges
    assert_eq!(rows, 9, "Should have 9 vertices (rows)");
    assert_eq!(cols, 12, "Should have 12 edges (cols)");
}

#[test]
fn test_boundary_matrix_2d_torus() {
    let lattice = LatticeComplex::<2, f64>::square_torus(3);

    // Get boundary matrix ∂_2 (faces -> edges)
    let bdry_2 = lattice.boundary_matrix(2);
    let (rows, cols) = bdry_2.shape();

    // rows = num_cells(1) = 18 edges
    // cols = num_cells(2) = 9 faces
    assert_eq!(rows, 18, "Should have 18 edges (rows)");
    assert_eq!(cols, 9, "Should have 9 faces (cols)");
}

/// `∂₁ ∘ ∂₂ = 0`, which is the name this test has always carried.
///
/// Two defects were repaired here. It asserted `cols(∂₂) == rows(∂₁)` — that is `n₂` against `n₀`,
/// which is not the composability condition and held on `square_torus(2)` only because that torus
/// has four 0-cells and four 2-cells. Composability of `∂₁ ∘ ∂₂` is `cols(∂₁) == rows(∂₂)`. And
/// having checked a shape, it returned without ever forming the product the name promises.
#[test]
fn test_boundary_matrix_squared_is_zero() {
    let lattice = LatticeComplex::<2, f64>::square_torus(2);

    let bdry_2 = lattice.boundary_matrix(2);
    let bdry_1 = lattice.boundary_matrix(1);

    let (rows_1, cols_1) = bdry_1.shape();
    let (rows_2, cols_2) = bdry_2.shape();
    assert_eq!(
        cols_1, rows_2,
        "∂₁ ∘ ∂₂ needs cols(∂₁) == rows(∂₂); comparing cols(∂₂) with rows(∂₁) compares n₂ with n₀"
    );

    // The product itself. Coefficients widen to `i64` before multiplying: the entries are `i8`, and
    // a wrapped intermediate would compare equal to zero in release.
    for j in 0..cols_2 {
        for i in 0..rows_1 {
            let acc: i64 = (0..cols_1)
                .map(|t| bdry_1.get(i, t).unwrap() as i64 * bdry_2.get(t, j).unwrap() as i64)
                .sum();
            assert_eq!(acc, 0, "(∂₁ ∂₂)[{i}, {j}] must vanish");
        }
    }
}

// =============================================================================
// betti_number() tests (Lines 245-267)
// =============================================================================

#[test]
fn test_betti_number_torus_2d() {
    // 2D torus has Betti numbers: b0=1, b1=2, b2=1
    let lattice = LatticeComplex::<2, f64>::square_torus(5);

    assert_eq!(lattice.betti_number(0), 1, "b0 of 2-torus should be 1");
    assert_eq!(lattice.betti_number(1), 2, "b1 of 2-torus should be 2");
    assert_eq!(lattice.betti_number(2), 1, "b2 of 2-torus should be 1");
}

#[test]
fn test_betti_number_torus_3d() {
    // 3D torus has Betti numbers: b0=1, b1=3, b2=3, b3=1
    let lattice = LatticeComplex::<3, f64>::cubic_torus(3);

    assert_eq!(lattice.betti_number(0), 1, "b0 of 3-torus should be 1");
    assert_eq!(lattice.betti_number(1), 3, "b1 of 3-torus should be 3");
    assert_eq!(lattice.betti_number(2), 3, "b2 of 3-torus should be 3");
    assert_eq!(lattice.betti_number(3), 1, "b3 of 3-torus should be 1");
}

#[test]
fn test_betti_number_k_greater_than_dim_periodic() {
    // When k > D for all-periodic lattice, betti should be 0
    let lattice = LatticeComplex::<2, f64>::square_torus(3);

    assert_eq!(
        lattice.betti_number(3),
        0,
        "b3 of 2D torus should be 0 (k > D)"
    );
    assert_eq!(
        lattice.betti_number(10),
        0,
        "b10 of 2D torus should be 0 (k > D)"
    );
}

#[test]
fn test_betti_number_partial_periodic() {
    // Only one dimension periodic (cylinder-like)
    let lattice = LatticeComplex::<2, f64>::new([3, 3], [true, false]);

    // p_dims = 1 (only dim 0 is periodic)
    // b0 = 1, b1 = 1, b_k = 0 for k > 1
    assert_eq!(
        lattice.betti_number(0),
        1,
        "b0 of partial periodic should be 1"
    );
    assert_eq!(
        lattice.betti_number(1),
        1,
        "b1 of partial periodic (1 periodic dim) should be 1"
    );
    assert_eq!(
        lattice.betti_number(2),
        0,
        "b2 of partial periodic should be 0 (k > p_dims)"
    );
}

#[test]
fn test_betti_number_open_lattice() {
    // Open lattice (no periodic dimensions)
    // p_dims = 0, so b_k = 0 for k > 0
    let lattice = LatticeComplex::<2, f64>::square_open(3);

    assert_eq!(lattice.betti_number(0), 1, "b0 of open lattice should be 1");
    assert_eq!(
        lattice.betti_number(1),
        0,
        "b1 of open lattice should be 0 (k > p_dims)"
    );
    assert_eq!(
        lattice.betti_number(2),
        0,
        "b2 of open lattice should be 0 (k > p_dims)"
    );
}

#[test]
fn test_betti_number_4d_torus() {
    // 4D torus has Betti numbers: b0=1, b1=4, b2=6, b3=4, b4=1
    let lattice = LatticeComplex::<4, f64>::hypercubic_torus(2);

    assert_eq!(lattice.betti_number(0), 1, "b0 of 4-torus");
    assert_eq!(lattice.betti_number(1), 4, "b1 of 4-torus");
    assert_eq!(lattice.betti_number(2), 6, "b2 of 4-torus");
    assert_eq!(lattice.betti_number(3), 4, "b3 of 4-torus");
    assert_eq!(lattice.betti_number(4), 1, "b4 of 4-torus");
    assert_eq!(lattice.betti_number(5), 0, "b5 of 4-torus should be 0");
}

// =============================================================================
// Iterator edge cases
// =============================================================================

#[test]
fn test_iter_cells_empty_orientations() {
    // Request dimension higher than lattice dimension
    let lattice = LatticeComplex::<2, f64>::square_torus(3);

    // k=3 for a 2D lattice - no valid orientations (no 3-cells)
    let cells: Vec<_> = lattice.iter_cells(3).collect();
    assert!(cells.is_empty(), "No 3-cells in a 2D lattice");
}

#[test]
fn test_iter_cells_all_dimensions() {
    let lattice = LatticeComplex::<2, f64>::square_torus(2);

    // Collect cells at each dimension
    let cells_0: Vec<_> = lattice.cells(0).collect();
    let cells_1: Vec<_> = lattice.cells(1).collect();
    let cells_2: Vec<_> = lattice.cells(2).collect();

    assert_eq!(cells_0.len(), lattice.num_cells(0));
    assert_eq!(cells_1.len(), lattice.num_cells(1));
    assert_eq!(cells_2.len(), lattice.num_cells(2));
}

// =============================================================================
// Clone / PartialEq / coboundary_matrix cache tests
// =============================================================================

#[test]
fn test_lattice_complex_clone_equals_original() {
    let lat = LatticeComplex::<2, f64>::square_torus(3);
    let cloned = lat.clone();
    assert_eq!(lat, cloned);
    assert_eq!(cloned.shape(), &[3, 3]);
    assert!(cloned.periodic().iter().all(|&p| p));
}

#[test]
fn test_lattice_complex_partial_eq_different_shape() {
    let a = LatticeComplex::<2, f64>::new([3, 3], [true, true]);
    let b = LatticeComplex::<2, f64>::new([4, 4], [true, true]);
    assert_ne!(a, b);
}

#[test]
fn test_lattice_complex_partial_eq_different_periodicity() {
    let a = LatticeComplex::<2, f64>::new([3, 3], [true, true]);
    let b = LatticeComplex::<2, f64>::new([3, 3], [true, false]);
    assert_ne!(a, b);
}

#[test]
fn test_lattice_complex_coboundary_matrix_returns_transpose_of_next_boundary() {
    let lat = LatticeComplex::<2, f64>::torus([3, 4]);
    for k in 0..=2 {
        let next_boundary = lat.boundary_matrix(k + 1).into_owned();
        assert_eq!(
            *lat.coboundary_matrix(k),
            next_boundary.transpose(),
            "δ_{k}"
        );
    }
}

#[test]
fn test_lattice_complex_matrices_are_borrowed_from_the_cache() {
    // Repeated calls return the same stored matrix.
    let lat = LatticeComplex::<2, f64>::square_torus(2);
    for k in 1..=2 {
        let first = lat.boundary_matrix(k);
        let second = lat.boundary_matrix(k);
        assert!(matches!(first, Cow::Borrowed(_)));
        assert!(std::ptr::eq(&*first, &*second), "∂_{k}");
    }
    for k in 0..=2 {
        let first = lat.coboundary_matrix(k);
        let second = lat.coboundary_matrix(k);
        assert!(matches!(first, Cow::Borrowed(_)));
        assert!(std::ptr::eq(&*first, &*second), "δ_{k}");
    }
}

#[test]
fn test_num_cells_zero_dimension_edge_case() {
    // Test with shape containing zeros - edge case for dim_len == 0
    let lattice = LatticeComplex::<2, f64>::new([0, 3], [false, false]);

    // With zero length in one dimension, should have 0 cells
    assert_eq!(
        lattice.num_cells(0),
        0,
        "Zero-sized dimension should yield 0 cells"
    );
}

#[test]
fn test_lattice_complex_coboundary_matrix_above_top_grade_is_empty() {
    // δ_k = (∂_{k+1})ᵀ, and a D-dimensional lattice has no cells above grade D,
    // so there is no grade for δ_{D+1} to be the coboundary of.
    let lat = LatticeComplex::<2, f64>::square_torus(3);
    let above = lat.coboundary_matrix(3);
    assert_eq!(above.shape(), (0, 0));
    assert!(above.values().is_empty());
}
