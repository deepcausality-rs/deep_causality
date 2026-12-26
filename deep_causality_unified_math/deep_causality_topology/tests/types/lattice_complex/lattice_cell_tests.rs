/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::{Cell, LatticeCell};

// ============================================================================
// LatticeCell Constructors
// ============================================================================

#[test]
fn test_lattice_cell_new() {
    let cell = LatticeCell::<3>::new([1, 2, 3], 0b101);

    assert_eq!(cell.position(), &[1, 2, 3]);
    assert_eq!(cell.orientation(), 0b101);
}

#[test]
fn test_lattice_cell_vertex() {
    let vertex = LatticeCell::<2>::vertex([5, 10]);

    assert_eq!(vertex.position(), &[5, 10]);
    assert_eq!(vertex.orientation(), 0);
    assert!(vertex.is_vertex());
}

#[test]
fn test_lattice_cell_edge() {
    // Edge along dimension 0 (x-axis)
    let edge_x = LatticeCell::<3>::edge([0, 0, 0], 0);
    assert_eq!(edge_x.orientation(), 0b001);
    assert!(edge_x.is_edge());

    // Edge along dimension 1 (y-axis)
    let edge_y = LatticeCell::<3>::edge([0, 0, 0], 1);
    assert_eq!(edge_y.orientation(), 0b010);
    assert!(edge_y.is_edge());

    // Edge along dimension 2 (z-axis)
    let edge_z = LatticeCell::<3>::edge([0, 0, 0], 2);
    assert_eq!(edge_z.orientation(), 0b100);
    assert!(edge_z.is_edge());
}

// ============================================================================
// LatticeCell Getters
// ============================================================================

#[test]
fn test_lattice_cell_position() {
    let cell = LatticeCell::<4>::new([1, 2, 3, 4], 0b1111);
    assert_eq!(cell.position(), &[1, 2, 3, 4]);
}

#[test]
fn test_lattice_cell_cell_dim() {
    // 0-cell (vertex) has dimension 0
    let vertex = LatticeCell::<3>::vertex([0, 0, 0]);
    assert_eq!(vertex.cell_dim(), 0);

    // 1-cell (edge) has dimension 1
    let edge = LatticeCell::<3>::edge([0, 0, 0], 1);
    assert_eq!(edge.cell_dim(), 1);

    // 2-cell (face) has dimension 2
    let face = LatticeCell::<3>::new([0, 0, 0], 0b011);
    assert_eq!(face.cell_dim(), 2);

    // 3-cell (volume) has dimension 3
    let volume = LatticeCell::<3>::new([0, 0, 0], 0b111);
    assert_eq!(volume.cell_dim(), 3);
}

// ============================================================================
// LatticeCell Predicates
// ============================================================================

#[test]
fn test_lattice_cell_is_vertex() {
    let vertex = LatticeCell::<2>::new([0, 0], 0);
    assert!(vertex.is_vertex());

    let edge = LatticeCell::<2>::new([0, 0], 1);
    assert!(!edge.is_vertex());
}

#[test]
fn test_lattice_cell_is_edge() {
    let edge1 = LatticeCell::<3>::new([0, 0, 0], 0b001);
    assert!(edge1.is_edge());

    let edge2 = LatticeCell::<3>::new([0, 0, 0], 0b010);
    assert!(edge2.is_edge());

    let vertex = LatticeCell::<3>::new([0, 0, 0], 0);
    assert!(!vertex.is_edge());

    let face = LatticeCell::<3>::new([0, 0, 0], 0b011);
    assert!(!face.is_edge());
}

#[test]
fn test_lattice_cell_is_face() {
    let face_xy = LatticeCell::<3>::new([0, 0, 0], 0b011);
    assert!(face_xy.is_face());

    let face_xz = LatticeCell::<3>::new([0, 0, 0], 0b101);
    assert!(face_xz.is_face());

    let face_yz = LatticeCell::<3>::new([0, 0, 0], 0b110);
    assert!(face_yz.is_face());

    let volume = LatticeCell::<3>::new([0, 0, 0], 0b111);
    assert!(!volume.is_face());
}

// ============================================================================
// LatticeCell Operations
// ============================================================================

#[test]
fn test_lattice_cell_vertices_vertex() {
    // A vertex has only itself as vertex
    let vertex = LatticeCell::<2>::vertex([3, 4]);
    let vertices = vertex.vertices();

    assert_eq!(vertices.len(), 1);
    assert_eq!(vertices[0], [3, 4]);
}

#[test]
fn test_lattice_cell_vertices_edge() {
    // An edge has 2 vertices
    let edge = LatticeCell::<2>::edge([1, 2], 0); // x-direction
    let vertices = edge.vertices();

    assert_eq!(vertices.len(), 2);
    assert!(vertices.contains(&[1, 2]));
    assert!(vertices.contains(&[2, 2]));
}

#[test]
fn test_lattice_cell_vertices_face() {
    // A face (2-cell) has 4 vertices
    let face = LatticeCell::<2>::new([0, 0], 0b11); // xy-plane
    let vertices = face.vertices();

    assert_eq!(vertices.len(), 4);
    assert!(vertices.contains(&[0, 0]));
    assert!(vertices.contains(&[1, 0]));
    assert!(vertices.contains(&[0, 1]));
    assert!(vertices.contains(&[1, 1]));
}

#[test]
fn test_lattice_cell_vertices_are_in_the_documented_order() {
    // Corner `i` is offset along the j-th active axis exactly when bit `j` of `i` is set, with the
    // active axes taken in ascending order.
    let face = LatticeCell::<3>::new([4, 5, 6], 0b101); // xz-plane
    assert_eq!(
        face.vertices(),
        [[4, 5, 6], [5, 5, 6], [4, 5, 7], [5, 5, 7]]
    );

    let cube = LatticeCell::<3>::new([0, 0, 0], 0b111);
    assert_eq!(
        cube.vertices(),
        [
            [0, 0, 0],
            [1, 0, 0],
            [0, 1, 0],
            [1, 1, 0],
            [0, 0, 1],
            [1, 0, 1],
            [0, 1, 1],
            [1, 1, 1],
        ]
    );
}

// ============================================================================
// LatticeCell Cell trait
// ============================================================================

#[test]
fn test_lattice_cell_dim_trait() {
    let edge = LatticeCell::<3>::edge([0, 0, 0], 1);
    assert_eq!(Cell::dim(&edge), 1);

    let face = LatticeCell::<3>::new([0, 0, 0], 0b101);
    assert_eq!(Cell::dim(&face), 2);
}

#[test]
fn test_lattice_cell_boundary_vertex() {
    // Vertices have empty boundary
    let vertex = LatticeCell::<2>::vertex([0, 0]);
    let boundary = Cell::boundary(&vertex);

    assert!(boundary.is_empty());
}

#[test]
fn test_lattice_cell_boundary_edge() {
    // ∂[p, p + e] = (p + e) - p.
    let edge = LatticeCell::<2>::edge([3, 7], 1);

    assert_eq!(
        Cell::boundary(&edge),
        [
            (LatticeCell::vertex([3, 8]), 1),
            (LatticeCell::vertex([3, 7]), -1),
        ]
    );
}

#[test]
fn test_lattice_cell_boundary_face() {
    // The xz-face: far minus near along x, then near minus far along z.
    let face = LatticeCell::<3>::new([1, 2, 3], 0b101);

    assert_eq!(
        Cell::boundary(&face),
        [
            (LatticeCell::edge([2, 2, 3], 2), 1),
            (LatticeCell::edge([1, 2, 3], 2), -1),
            (LatticeCell::edge([1, 2, 4], 0), -1),
            (LatticeCell::edge([1, 2, 3], 0), 1),
        ]
    );
}

#[test]
fn test_lattice_cell_boundary_of_boundary_vanishes() {
    use std::collections::HashMap;

    for orientation in 0u32..16 {
        let cell = LatticeCell::<4>::new([1, 2, 3, 4], orientation);
        assert_eq!(Cell::boundary(&cell).len(), 2 * cell.cell_dim());

        let mut sum: HashMap<LatticeCell<4>, i32> = HashMap::new();
        for (face, a) in Cell::boundary(&cell) {
            for (edge, b) in Cell::boundary(&face) {
                *sum.entry(edge).or_default() += a as i32 * b as i32;
            }
        }
        assert!(sum.values().all(|&c| c == 0), "∂∂ of {cell:?}");
    }
}

#[test]
#[should_panic(expected = "Direction must be less than D")]
fn test_lattice_cell_edge_refuses_a_direction_beyond_the_dimension() {
    let _ = LatticeCell::<2>::edge([0, 0], 2);
}
