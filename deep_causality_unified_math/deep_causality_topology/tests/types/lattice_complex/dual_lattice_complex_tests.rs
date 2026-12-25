/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::{DualLatticeComplex, LatticeCell, LatticeComplex};
use std::sync::Arc;

// ============================================================================
// DualLatticeComplex Constructors
// ============================================================================

#[test]
fn test_dual_lattice_new() {
    let primal = LatticeComplex::<2, f64>::new([4, 4], [true, true]);
    let dual = DualLatticeComplex::new(primal);

    assert_eq!(dual.primal().shape(), &[4, 4]);
    assert_eq!(dual.primal().periodic(), &[true, true]);
}

#[test]
fn test_dual_lattice_new_arc() {
    let primal = Arc::new(LatticeComplex::<3, f64>::cubic_torus(3));
    let dual = DualLatticeComplex::new_arc(Arc::clone(&primal));

    assert_eq!(dual.primal().shape(), &[3, 3, 3]);
}

// ============================================================================
// DualLatticeComplex Duality Operations
// ============================================================================

#[test]
fn test_dual_cell_vertex_to_volume() {
    // In 2D: dual of vertex (0-cell) is a face (2-cell)
    let primal = LatticeComplex::<2, f64>::square_torus(4);
    let dual = DualLatticeComplex::new(primal);

    let vertex = LatticeCell::<2>::vertex([1, 1]);
    let dual_cell = dual.dual_cell(&vertex);

    // Dual of 0-cell is (D-0)-cell = 2-cell
    assert_eq!(dual_cell.cell_dim(), 2);
}

#[test]
fn test_dual_cell_edge_to_edge() {
    // In 2D: dual of edge (1-cell) is an edge (1-cell)
    let primal = LatticeComplex::<2, f64>::square_torus(4);
    let dual = DualLatticeComplex::new(primal);

    let edge_x = LatticeCell::<2>::edge([1, 1], 0); // x-direction
    let dual_edge = dual.dual_cell(&edge_x);

    // Dual of 1-cell in 2D is (2-1)-cell = 1-cell
    assert_eq!(dual_edge.cell_dim(), 1);
    // The orientation should be perpendicular (complement)
    assert_eq!(dual_edge.orientation(), 0b10); // y-direction
}

#[test]
fn test_dual_cell_face_to_vertex() {
    // In 2D: dual of face (2-cell) is a vertex (0-cell)
    let primal = LatticeComplex::<2, f64>::square_torus(4);
    let dual = DualLatticeComplex::new(primal);

    let face = LatticeCell::<2>::new([0, 0], 0b11);
    let dual_cell = dual.dual_cell(&face);

    // Dual of 2-cell is (2-2)-cell = 0-cell
    assert_eq!(dual_cell.cell_dim(), 0);
}

#[test]
fn test_dual_cell_3d_edge_to_face() {
    // In 3D: dual of edge (1-cell) is a face (2-cell)
    let primal = LatticeComplex::<3, f64>::cubic_torus(3);
    let dual = DualLatticeComplex::new(primal);

    let edge_z = LatticeCell::<3>::edge([0, 0, 0], 2); // z-direction (0b100)
    let dual_cell = dual.dual_cell(&edge_z);

    // Dual of 1-cell in 3D is (3-1)-cell = 2-cell
    assert_eq!(dual_cell.cell_dim(), 2);
    // Orientation complement: !0b100 & 0b111 = 0b011 (xy-plane)
    assert_eq!(dual_cell.orientation(), 0b011);
}

#[test]
fn test_dual_dual_equals_original() {
    // Poincaré duality: dual(dual(cell)) = cell
    let primal = LatticeComplex::<2, f64>::square_torus(4);
    let dual = DualLatticeComplex::new(primal);

    let vertex = LatticeCell::<2>::vertex([2, 3]);
    let double_dual = dual.dual_cell(&dual.dual_cell(&vertex));

    assert_eq!(double_dual.position(), vertex.position());
    assert_eq!(double_dual.orientation(), vertex.orientation());
}

// ============================================================================
// DualLatticeComplex Coboundary
// ============================================================================

// The transpose law against the boundary matrix is checked for every cell of many lattices in
// `lattice_laws_tests`. The chains here are written out by hand.

#[test]
fn test_dual_coboundary_vertex() {
    // δv is the edges that end at v minus the edges that start at v.
    let dual = DualLatticeComplex::new(LatticeComplex::<2, f64>::torus([3, 4]));

    assert_eq!(
        dual.coboundary(&LatticeCell::vertex([1, 0])),
        [
            (LatticeCell::edge([0, 0], 0), 1),
            (LatticeCell::edge([1, 0], 0), -1),
            (LatticeCell::edge([1, 3], 1), 1),
            (LatticeCell::edge([1, 0], 1), -1),
        ]
    );
}

#[test]
fn test_dual_coboundary_edge() {
    // The y-axis lies above the x-axis the edge spans, so its terms carry the opposite sign.
    let dual = DualLatticeComplex::new(LatticeComplex::<2, f64>::torus([3, 4]));

    assert_eq!(
        dual.coboundary(&LatticeCell::edge([2, 2], 0)),
        [
            (LatticeCell::new([2, 1], 0b11), -1),
            (LatticeCell::new([2, 2], 0b11), 1),
        ]
    );
    assert_eq!(
        dual.coboundary(&LatticeCell::edge([2, 2], 1)),
        [
            (LatticeCell::new([1, 2], 0b11), 1),
            (LatticeCell::new([2, 2], 0b11), -1),
        ]
    );
}

#[test]
fn test_dual_coboundary_stops_at_an_open_boundary() {
    let dual = DualLatticeComplex::new(LatticeComplex::<2, f64>::open([3, 4]));

    assert_eq!(
        dual.coboundary(&LatticeCell::vertex([0, 3])),
        [
            (LatticeCell::edge([0, 3], 0), -1),
            (LatticeCell::edge([0, 2], 1), 1),
        ]
    );
}

#[test]
fn test_dual_coboundary_of_a_top_cell_and_of_a_foreign_cell_is_empty() {
    let dual = DualLatticeComplex::new(LatticeComplex::<2, f64>::open([3, 4]));

    assert!(
        dual.coboundary(&LatticeCell::new([0, 0], 0b11)).is_empty(),
        "there is no grade above the top"
    );
    assert!(
        dual.coboundary(&LatticeCell::vertex([1, 4])).is_empty(),
        "the vertex lies outside the lattice"
    );
}

/// Axis 2 does not exist in the plane, so no cell that spans it belongs to the lattice.
#[test]
fn test_dual_coboundary_of_a_cell_along_a_foreign_axis_is_empty() {
    for periodic in [false, true] {
        let dual = DualLatticeComplex::new(LatticeComplex::<2, f64>::new([3, 4], [periodic; 2]));
        for orientation in [0b100, 0b101, 0b111, 1 << 31] {
            let cell = LatticeCell::new([1, 1], orientation);
            assert!(dual.coboundary(&cell).is_empty(), "{cell:?}");
        }
    }
}
