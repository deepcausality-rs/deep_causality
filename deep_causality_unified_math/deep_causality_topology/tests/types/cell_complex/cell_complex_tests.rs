/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::Cell;
use deep_causality_topology::{CellComplex, CellularComplex, ChainComplex};

/// A mock cell with proper boundary implementation for testing. `id` and `dim` identify it.
#[derive(Clone, Debug)]
struct TestCell {
    id: usize,
    dim: usize,
    boundary_cells: Vec<(usize, usize, i8)>, // (id, dim, coeff)
}

impl PartialEq for TestCell {
    fn eq(&self, other: &Self) -> bool {
        (self.id, self.dim) == (other.id, other.dim)
    }
}

impl Eq for TestCell {}

impl std::hash::Hash for TestCell {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.id, self.dim).hash(state);
    }
}

impl TestCell {
    fn vertex(id: usize) -> Self {
        Self {
            id,
            dim: 0,
            boundary_cells: Vec::new(),
        }
    }

    fn edge(id: usize, v0: usize, v1: usize) -> Self {
        Self {
            id,
            dim: 1,
            boundary_cells: vec![(v0, 0, -1), (v1, 0, 1)],
        }
    }

    fn face(id: usize, edges: Vec<(usize, i8)>) -> Self {
        Self {
            id,
            dim: 2,
            boundary_cells: edges.into_iter().map(|(e, c)| (e, 1, c)).collect(),
        }
    }
}

impl Cell for TestCell {
    fn dim(&self) -> usize {
        self.dim
    }

    fn boundary(&self) -> Vec<(Self, i8)> {
        self.boundary_cells
            .iter()
            .map(|(id, dim, coeff)| {
                (
                    TestCell {
                        id: *id,
                        dim: *dim,
                        boundary_cells: Vec::new(),
                    },
                    *coeff,
                )
            })
            .collect()
    }
}

// =============================================================================
// cells_vec() edge cases
// =============================================================================

#[test]
fn test_cells_vec_out_of_bounds() {
    let cells = vec![TestCell::vertex(0), TestCell::vertex(1)];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // Requesting dimension higher than exists should return empty slice
    let result = complex.cells_vec(5);
    assert!(
        result.is_empty(),
        "Out-of-bounds dimension should return empty slice"
    );
}

#[test]
fn test_cells_vec_valid_dimensions() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    assert_eq!(complex.cells_vec(0).len(), 2, "Should have 2 vertices");
    assert_eq!(complex.cells_vec(1).len(), 1, "Should have 1 edge");
}

// =============================================================================
// dimension() tests
// =============================================================================

#[test]
fn test_dimension_empty_complex() {
    let complex = CellComplex::<TestCell>::from_cells(vec![]).expect("closed under the boundary");
    assert_eq!(complex.dimension(), 0);
}

// =============================================================================
// compute_boundary_matrix() edge cases
// =============================================================================

#[test]
fn test_compute_boundary_matrix_k_zero() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // ∂₀ maps C₀ into a group with no generators, so it has no rows — and one column per 0-cell,
    // because those cells exist. A `(0, 0)` matrix here would break `cols(∂₀) == rows(∂₁)` and
    // leave the `∂∘∂ = 0` composite unformable at the bottom of the complex.
    let bdry = complex.compute_boundary_matrix(0);
    assert_eq!(
        bdry.shape(),
        (0, complex.num_cells(0)),
        "∂_0 has no rows and one column per 0-cell"
    );
    assert_eq!(
        bdry.shape().1,
        complex.boundary_matrix(1).shape().0,
        "cols(∂_0) must equal rows(∂_1)"
    );
}

#[test]
fn test_compute_boundary_matrix_k_beyond_dim() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // k > dimension: should return empty matrix
    let bdry = complex.compute_boundary_matrix(10);
    assert_eq!(bdry.shape(), (0, 0), "∂_k for k > dim should be empty");
}

#[test]
fn test_compute_boundary_matrix_valid() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::vertex(2),
        TestCell::edge(3, 0, 1),
        TestCell::edge(4, 1, 2),
        TestCell::edge(5, 2, 0),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // ∂_1 maps edges to vertices
    let bdry = complex.compute_boundary_matrix(1);
    let (rows, cols) = bdry.shape();

    assert_eq!(rows, 3, "Should have 3 vertices (rows)");
    assert_eq!(cols, 3, "Should have 3 edges (cols)");
}

// =============================================================================
// betti_number() tests (uses rank_of_matrix internally)
// =============================================================================

#[test]
fn test_betti_number_single_vertex() {
    let cells = vec![TestCell::vertex(0)];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // Single vertex: b0 = 1, b_k = 0 for k > 0
    assert_eq!(
        complex.betti_number(0),
        1,
        "b0 of single vertex should be 1"
    );
    assert_eq!(
        complex.betti_number(1),
        0,
        "b1 of single vertex should be 0"
    );
}

#[test]
fn test_betti_number_disconnected_vertices() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::vertex(2),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // 3 disconnected vertices: b0 = 3
    assert_eq!(
        complex.betti_number(0),
        3,
        "b0 of 3 disconnected vertices should be 3"
    );
}

#[test]
fn test_betti_number_connected_graph() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // Two vertices connected by edge: b0 = 1 (connected), b1 = 0
    assert_eq!(
        complex.betti_number(0),
        1,
        "b0 of connected graph should be 1"
    );
}

#[test]
fn test_betti_number_triangle() {
    // Triangle: 3 vertices, 3 edges, 1 face
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::vertex(2),
        TestCell::edge(3, 0, 1),
        TestCell::edge(4, 1, 2),
        TestCell::edge(5, 2, 0),
        TestCell::face(6, vec![(3, 1), (4, 1), (5, -1)]),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // Filled triangle (disk): b0=1, b1=0, b2=0
    assert_eq!(complex.betti_number(0), 1, "b0 of filled triangle");
}

// =============================================================================
// ChainComplex trait implementation tests
// =============================================================================

#[test]
fn test_cwcomplex_cells_iterator() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // Test cells() iterator
    let vertices: Vec<_> = complex.cells(0).collect();
    let edges: Vec<_> = complex.cells(1).collect();

    assert_eq!(vertices.len(), 2);
    assert_eq!(edges.len(), 1);
}

#[test]
fn test_cwcomplex_max_dim() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    assert_eq!(complex.max_dim(), 1, "max_dim should be 1 for edge complex");
}

#[test]
fn test_cwcomplex_boundary_matrix() {
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];

    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // Test via ChainComplex trait
    let bdry = complex.boundary_matrix(1);
    let (rows, cols) = bdry.shape();

    assert_eq!(rows, 2, "Should have 2 rows (vertices)");
    assert_eq!(cols, 1, "Should have 1 column (edge)");
}

#[test]
fn test_coboundary_matrix_is_transpose_of_next_boundary() {
    // Exercises `CellComplex::coboundary_matrix`, which recomputes
    // δ_k = (∂_{k+1})ᵀ on each call.
    let cells = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::edge(2, 0, 1),
    ];
    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    // ∂_1 is 2x1 (vertices x edges); its transpose δ_0 must be 1x2.
    let boundary_1 = complex.boundary_matrix(1);
    let (b_rows, b_cols) = boundary_1.shape();
    assert_eq!((b_rows, b_cols), (2, 1));

    let coboundary_0 = complex.coboundary_matrix(0);
    let (c_rows, c_cols) = coboundary_0.shape();
    assert_eq!(
        (c_rows, c_cols),
        (b_cols, b_rows),
        "δ_0 must be the transpose of ∂_1"
    );
}

#[test]
fn test_coboundary_matrix_empty_beyond_dimension() {
    // Beyond the top dimension, ∂_{k+1} is empty, so its transpose is empty too.
    let cells = vec![TestCell::vertex(0), TestCell::vertex(1)];
    let complex = CellComplex::from_cells(cells).expect("closed under the boundary");

    let coboundary = complex.coboundary_matrix(5);
    assert_eq!(coboundary.shape(), (0, 0));
}

/// A cell whose boundary names an absent cell has no boundary column, so no complex is built.
#[test]
fn from_cells_rejects_a_collection_that_is_not_closed_under_the_boundary() {
    let missing_vertex = vec![TestCell::vertex(0), TestCell::edge(10, 0, 99)];
    let missing_edge = vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::vertex(2),
        TestCell::edge(3, 0, 1),
        TestCell::edge(4, 1, 2),
        TestCell::face(6, vec![(3, 1), (4, 1), (5, -1)]),
    ];
    let no_vertices = vec![TestCell::edge(10, 0, 1)];
    let boundary_of_a_vertex = vec![TestCell {
        id: 0,
        dim: 0,
        boundary_cells: vec![(1, 0, 1)],
    }];
    for (cells, named) in [
        (missing_vertex, "1-cell 0"),
        (missing_edge, "2-cell 0"),
        (no_vertices, "1-cell 0"),
        (boundary_of_a_vertex, "0-cell 0"),
    ] {
        let error = CellComplex::from_cells(cells)
            .err()
            .expect("a cell is missing");
        assert!(error.to_string().contains(named), "{error}");
    }
}

/// No complex has cells of grade `usize::MAX`.
#[test]
fn the_matrices_of_the_largest_grade_are_empty() {
    let complex = square_with_diagonal();
    assert_eq!(complex.boundary_matrix(usize::MAX).shape(), (0, 0));
    assert_eq!(complex.coboundary_matrix(usize::MAX).shape(), (0, 0));
}

// =============================================================================
// Matrices and homology of complexes with known invariants
// =============================================================================

fn dense(matrix: &deep_causality_linear::CsrMatrix<i8>) -> Vec<Vec<i8>> {
    let (rows, cols) = matrix.shape();
    (0..rows)
        .map(|r| (0..cols).map(|c| matrix.get_value_at(r, c)).collect())
        .collect()
}

/// The outline of a square with one diagonal: 4 vertices and 5 edges.
fn square_with_diagonal() -> CellComplex<TestCell> {
    CellComplex::from_cells(vec![
        TestCell::vertex(0),
        TestCell::vertex(1),
        TestCell::vertex(2),
        TestCell::vertex(3),
        TestCell::edge(0, 0, 1),
        TestCell::edge(1, 1, 2),
        TestCell::edge(2, 2, 3),
        TestCell::edge(3, 0, 3),
        TestCell::edge(4, 0, 2),
    ])
    .expect("closed under the boundary")
}

#[test]
fn test_boundary_matrix_entries_are_the_incidence_numbers() {
    let complex = square_with_diagonal();
    assert_eq!(
        dense(&complex.boundary_matrix(1)),
        [
            [-1, 0, 0, -1, -1],
            [1, -1, 0, 0, 0],
            [0, 1, -1, 0, 1],
            [0, 0, 1, 1, 0],
        ]
    );
    // δ₀ is the transpose: each edge reads head minus tail.
    assert_eq!(
        dense(&complex.coboundary_matrix(0)),
        [
            [-1, 1, 0, 0],
            [0, -1, 1, 0],
            [0, 0, -1, 1],
            [-1, 0, 0, 1],
            [-1, 0, 1, 0],
        ]
    );
    // Four vertices and five edges, connected: two independent cycles.
    assert_eq!((complex.betti_number(0), complex.betti_number(1)), (1, 2));
}

/// The zero maps at both ends of the complex carry the shape that keeps `∂ₖ ∂ₖ₊₁` formable.
#[test]
fn test_boundary_matrices_compose_at_every_grade() {
    let complex = square_with_diagonal();
    let shapes: Vec<_> = (0..4).map(|k| complex.boundary_matrix(k).shape()).collect();
    assert_eq!(shapes, [(0, 4), (4, 5), (5, 0), (0, 0)]);
}

/// A closed surface with one vertex, two edge loops and one face glued along `word`.
/// The boundary of a loop lists its vertex twice with opposite signs.
fn one_vertex_surface(word: Vec<(usize, i8)>) -> CellComplex<LoopCell> {
    CellComplex::from_cells(vec![
        LoopCell::Point,
        LoopCell::Loop(0),
        LoopCell::Loop(1),
        LoopCell::Disk(word),
    ])
    .expect("closed under the boundary")
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum LoopCell {
    Point,
    Loop(usize),
    Disk(Vec<(usize, i8)>),
}

impl Cell for LoopCell {
    fn dim(&self) -> usize {
        match self {
            LoopCell::Point => 0,
            LoopCell::Loop(_) => 1,
            LoopCell::Disk(_) => 2,
        }
    }

    fn boundary(&self) -> Vec<(Self, i8)> {
        match self {
            LoopCell::Point => vec![],
            LoopCell::Loop(_) => vec![(LoopCell::Point, 1), (LoopCell::Point, -1)],
            LoopCell::Disk(word) => word
                .iter()
                .map(|&(edge, sign)| (LoopCell::Loop(edge), sign))
                .collect(),
        }
    }
}

/// The torus `a b a⁻¹ b⁻¹` has Betti numbers `(1, 2, 1)` and the Klein bottle `a b a⁻¹ b` has
/// `(1, 1, 0)` over the rationals (Hatcher, *Algebraic Topology*, §2.2, Examples 2.36–2.37).
/// Repeated boundary cells add, so the Klein bottle's face has boundary `2b`.
#[test]
fn test_repeated_boundary_cells_add_up() {
    let betti = |c: &CellComplex<LoopCell>| [0, 1, 2].map(|k| c.betti_number(k));

    let torus = one_vertex_surface(vec![(0, 1), (1, 1), (0, -1), (1, -1)]);
    assert_eq!(dense(&torus.boundary_matrix(1)), [[0, 0]]);
    assert_eq!(dense(&torus.boundary_matrix(2)), [[0], [0]]);
    assert_eq!(betti(&torus), [1, 2, 1]);

    let klein = one_vertex_surface(vec![(0, 1), (1, 1), (0, -1), (1, 1)]);
    assert_eq!(dense(&klein.boundary_matrix(2)), [[0], [2]]);
    assert_eq!(betti(&klein), [1, 1, 0]);
}

/// A term with the coefficient zero contributes nothing, so its cell may be absent; a term with
/// another coefficient may not.
#[test]
fn test_a_zero_boundary_term_needs_no_cell() {
    let with_term = |coeff: i8| {
        let edge = TestCell {
            id: 2,
            dim: 1,
            boundary_cells: vec![(0, 0, -1), (1, 0, 1), (9, 0, coeff)],
        };
        CellComplex::from_cells(vec![TestCell::vertex(0), TestCell::vertex(1), edge])
    };
    let complex = with_term(0).expect("closed under the boundary");
    assert_eq!(dense(&complex.boundary_matrix(1)), [[-1], [1]]);
    assert!(with_term(1).is_err());
}
