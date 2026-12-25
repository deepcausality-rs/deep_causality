/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::{
    Cell, CellComplex, CellularComplex, ChainComplex, HomologyField, HoneycombLattice,
};
use std::collections::{HashMap, HashSet};

// ============================================================================
// HoneycombLattice construction
// ============================================================================

#[test]
fn test_honeycomb_lattice_new() {
    let lattice = HoneycombLattice::new([3, 4], [false, false]);

    assert_eq!(lattice.size(), &[3, 4]);
    assert_eq!(lattice.periodic(), &[false, false]);
}

#[test]
fn test_honeycomb_lattice_periodic() {
    let periodic = HoneycombLattice::new([5, 5], [true, true]);

    assert_eq!(periodic.periodic(), &[true, true]);
}

#[test]
fn test_honeycomb_lattice_size() {
    let lattice = HoneycombLattice::new([10, 20], [false, false]);

    assert_eq!(lattice.size()[0], 10);
    assert_eq!(lattice.size()[1], 20);
}

// ============================================================================
// HoneycombLattice as CellComplex
// ============================================================================

const BOUNDARY_CONDITIONS: [[bool; 2]; 4] =
    [[false, false], [true, false], [false, true], [true, true]];
const SIZES: [[usize; 2]; 7] = [[1, 1], [1, 3], [3, 1], [2, 2], [2, 3], [3, 4], [4, 3]];

fn complex(size: [usize; 2], periodic: [bool; 2]) -> CellComplex<impl Cell> {
    HoneycombLattice::new(size, periodic)
        .as_cell_complex()
        .expect("closed under the boundary")
}

#[test]
fn test_honeycomb_open_cell_counts() {
    // A 3x4 open patch: 2·12 sites; 12 internal bonds, 3·3 to the left and 2·4 upwards; and one
    // hexagon for each of the 2·3 places where the six surrounding sites exist.
    let patch = complex([3, 4], [false, false]);
    assert_eq!(patch.num_cells(0), 24);
    assert_eq!(patch.num_cells(1), 12 + 9 + 8);
    assert_eq!(patch.num_cells(2), 6);
    assert_eq!(ChainComplex::max_dim(&patch), 2);

    // A single unit cell is one bond.
    let bond = complex([1, 1], [false, false]);
    assert_eq!(bond.num_cells(0), 2);
    assert_eq!(bond.num_cells(1), 1);
    assert_eq!(bond.num_cells(2), 0);
}

#[test]
fn test_honeycomb_periodic_cell_counts() {
    // The honeycomb tiling has 2 sites, 3 bonds and 1 hexagon per unit cell.
    for size in SIZES {
        let torus = complex(size, [true, true]);
        let units = size[0] * size[1];
        assert_eq!(torus.num_cells(0), 2 * units, "{size:?}");
        assert_eq!(torus.num_cells(1), 3 * units, "{size:?}");
        assert_eq!(torus.num_cells(2), units, "{size:?}");
    }
}

#[test]
fn test_honeycomb_homology_is_that_of_the_underlying_surface() {
    // An open patch is contractible, one periodic axis gives a circle, two give a torus.
    for size in SIZES {
        for periodic in BOUNDARY_CONDITIONS {
            let expected = match periodic {
                [false, false] => [1, 0, 0],
                [true, true] => [1, 2, 1],
                _ => [1, 1, 0],
            };
            let lattice = complex(size, periodic);
            for field in [HomologyField::Rational, HomologyField::Gf2] {
                let betti: Vec<usize> = (0..3)
                    .map(|k| {
                        lattice
                            .betti_number_over(k, field)
                            .expect("the ranks of a small lattice are computable")
                    })
                    .collect();
                assert_eq!(betti, expected, "{size:?} {periodic:?} over {field:?}");
            }
        }
    }
}

#[test]
fn test_honeycomb_boundary_of_a_hexagon_is_a_closed_hexagon() {
    // Every boundary term is a cell of the complex, a hexagon has six bonds, three met along and
    // three against their orientation, and they close up: ∂∂ = 0.
    for size in SIZES {
        for periodic in BOUNDARY_CONDITIONS {
            let lattice = complex(size, periodic);
            let bonds: HashSet<_> = CellularComplex::cells(&lattice, 1).collect();
            for hexagon in CellularComplex::cells(&lattice, 2) {
                let boundary = hexagon.boundary();
                assert_eq!(boundary.len(), 6);
                assert_eq!(boundary.iter().map(|(_, c)| *c as i32).sum::<i32>(), 0);

                let mut sites: HashMap<_, i32> = HashMap::new();
                for (bond, a) in boundary {
                    assert!(bonds.contains(&bond), "{size:?} {periodic:?}");
                    for (site, b) in bond.boundary() {
                        *sites.entry(site).or_default() += a as i32 * b as i32;
                    }
                }
                assert!(sites.values().all(|&c| c == 0), "{size:?} {periodic:?}");
            }
        }
    }
}

#[test]
fn test_honeycomb_is_a_simple_three_regular_graph_on_a_large_enough_torus() {
    // Every site has three bonds to three different sites of the other sublattice, and every bond
    // lies on two hexagons.
    let torus = complex([3, 4], [true, true]);

    let mut neighbours: HashMap<_, HashSet<_>> = HashMap::new();
    for bond in CellularComplex::cells(&torus, 1) {
        let ends: Vec<_> = bond.boundary().into_iter().map(|(v, _)| v).collect();
        assert_eq!(ends.len(), 2);
        neighbours
            .entry(ends[0].clone())
            .or_default()
            .insert(ends[1].clone());
        neighbours
            .entry(ends[1].clone())
            .or_default()
            .insert(ends[0].clone());
    }
    assert_eq!(neighbours.len(), 24);
    assert!(neighbours.values().all(|n| n.len() == 3));

    let incidence = torus.compute_boundary_matrix(2);
    let rows = incidence.row_indices();
    assert!(rows.windows(2).all(|w| w[1] - w[0] == 2));
}

// ============================================================================
// HoneycombCell boundary through the `Cell` trait
// ============================================================================

#[test]
fn test_honeycomb_vertex_boundary_is_empty() {
    // `compute_boundary_matrix(0)` returns before it consults the cells, so the vertex arm of
    // `HoneycombCell::boundary` is only observable by calling it directly.
    let patch = complex([2, 2], [false, false]);

    let vertices: Vec<_> = CellularComplex::cells(&patch, 0).collect();
    assert_eq!(vertices.len(), 8);
    for vertex in &vertices {
        assert_eq!(vertex.dim(), 0);
        assert!(vertex.boundary().is_empty());
    }
}

#[test]
fn test_honeycomb_edge_boundary_is_head_minus_tail() {
    // Bonds run from sublattice A to sublattice B. The A sites are those at even matrix indices.
    let patch = complex([2, 3], [false, false]);
    let sites = patch.cells_vec(0);

    for bond in CellularComplex::cells(&patch, 1) {
        assert_eq!(bond.dim(), 1);
        let boundary = bond.boundary();
        assert_eq!(boundary.len(), 2, "a bond has two endpoints");
        for (site, coefficient) in &boundary {
            let index = sites
                .iter()
                .position(|s| s == site)
                .expect("an endpoint is a site of the complex");
            let expected = if index % 2 == 0 { -1 } else { 1 };
            assert_eq!(*coefficient, expected);
        }
    }
}
