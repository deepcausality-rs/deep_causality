/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::{Cell, CellComplex, ChainComplex};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum TestCell {
    Vertex(usize),
    Edge(usize, usize),        // connects vertices
    Face(usize, usize, usize), // triangle
}

impl Cell for TestCell {
    fn dim(&self) -> usize {
        match self {
            TestCell::Vertex(_) => 0,
            TestCell::Edge(_, _) => 1,
            TestCell::Face(_, _, _) => 2,
        }
    }

    fn boundary(&self) -> Vec<(Self, i8)> {
        match self {
            TestCell::Vertex(_) => vec![],
            TestCell::Edge(a, b) => {
                vec![(TestCell::Vertex(*b), 1), (TestCell::Vertex(*a), -1)]
            }
            TestCell::Face(a, b, c) => {
                vec![
                    (TestCell::Edge(*b, *c), 1),
                    (TestCell::Edge(*a, *c), -1),
                    (TestCell::Edge(*a, *b), 1),
                ]
            }
        }
    }
}

fn create_circle_complex() -> CellComplex<TestCell> {
    // A triangle is topologically a circle if we only include edges
    CellComplex::from_cells(vec![
        TestCell::Vertex(0),
        TestCell::Vertex(1),
        TestCell::Vertex(2),
        TestCell::Edge(0, 1),
        TestCell::Edge(1, 2),
        TestCell::Edge(0, 2),
    ])
    .expect("closed under the boundary")
}

#[test]
fn test_homology_circle() {
    // Circle (empty triangle):
    // b0 = 1 (1 component)
    // b1 = 1 (1 hole)
    let complex = create_circle_complex();

    assert_eq!(ChainComplex::betti_number(&complex, 0), 1);
    assert_eq!(ChainComplex::betti_number(&complex, 1), 1);
}

#[test]
fn test_homology_disk() {
    // Disk (filled triangle):
    // b0 = 1
    // b1 = 0 (hole filled)
    let cells = vec![
        TestCell::Vertex(0),
        TestCell::Vertex(1),
        TestCell::Vertex(2),
        TestCell::Edge(0, 1),
        TestCell::Edge(1, 2),
        TestCell::Edge(0, 2),
        TestCell::Face(0, 1, 2),
    ];
    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    assert_eq!(ChainComplex::betti_number(&complex, 0), 1);
    assert_eq!(ChainComplex::betti_number(&complex, 1), 0);
}

#[test]
fn test_homology_two_components() {
    // Two disjoint edges: (0-1) and (2-3)
    let cells = vec![
        TestCell::Vertex(0),
        TestCell::Vertex(1),
        TestCell::Edge(0, 1),
        TestCell::Vertex(2),
        TestCell::Vertex(3),
        TestCell::Edge(2, 3),
    ];
    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // b0 = 2 components
    assert_eq!(ChainComplex::betti_number(&complex, 0), 2);
    // b1 = 0 loops
    assert_eq!(ChainComplex::betti_number(&complex, 1), 0);
}

#[test]
fn test_boundary_matrix_invalid_k() {
    let complex = create_circle_complex();

    // k=0 boundary is empty
    let b0 = complex.compute_boundary_matrix(0);
    assert!(b0.values().is_empty());

    // k out of bounds is empty
    let b_inf = complex.compute_boundary_matrix(100);
    assert!(b_inf.values().is_empty());
}
