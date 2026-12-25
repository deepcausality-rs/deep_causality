/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Chain-complex laws of `LatticeComplex`, on unequal side lengths, in one to four dimensions, for
//! every kind of boundary condition and for periods one and two.
//!
//! The expected values come from the product structure of the lattice: it is a product of one
//! path or cycle per axis, so its cell counts, its Euler characteristic and its Betti numbers are
//! those of a product of one-dimensional complexes.

use deep_causality_linear::CsrMatrix;
use deep_causality_topology::{
    Cell, CellularComplex, ChainComplex, DualLatticeComplex, HomologyField, LatticeCell,
    LatticeComplex,
};
use std::collections::{BTreeSet, HashSet};

const O: bool = false;
const P: bool = true;

/// Number of edges of the one-dimensional factor: a path of `n` vertices, or a cycle.
fn edges_1d(n: usize, periodic: bool) -> usize {
    if periodic { n } else { n.saturating_sub(1) }
}

/// Coefficients of `Π (aᵢ + bᵢ x)`.
fn product_polynomial(factors: impl Iterator<Item = (usize, usize)>) -> Vec<usize> {
    factors.fold(vec![1], |poly, (a, b)| {
        let mut next = vec![0; poly.len() + 1];
        for (k, c) in poly.iter().enumerate() {
            next[k] += a * c;
            next[k + 1] += b * c;
        }
        next
    })
}

fn dense(m: &CsrMatrix<i8>) -> Vec<Vec<i64>> {
    let (rows, cols) = m.shape();
    let mut out = vec![vec![0i64; cols]; rows];
    for (r, row) in out.iter_mut().enumerate() {
        for i in m.row_indices()[r]..m.row_indices()[r + 1] {
            row[m.col_indices()[i]] += m.values()[i] as i64;
        }
    }
    out
}

/// The incidence number `[σ : τ]` read off the geometry: `τ` is `σ` with one axis collapsed to its
/// far end (`+`) or its near end (`-`), times `-1` for every axis `σ` spans below that one.
fn incidence<const D: usize>(
    shape: [usize; D],
    sigma: &LatticeCell<D>,
    tau: &LatticeCell<D>,
) -> i64 {
    let collapsed = sigma.orientation() ^ tau.orientation();
    if collapsed.count_ones() != 1 || collapsed & sigma.orientation() == 0 {
        return 0;
    }
    let axis = collapsed.trailing_zeros() as usize;
    if (0..D).any(|d| d != axis && sigma.position()[d] != tau.position()[d]) {
        return 0;
    }
    let below = (sigma.orientation() & (collapsed - 1)).count_ones();
    let sign = if below % 2 == 0 { 1 } else { -1 };
    let (start, at) = (sigma.position()[axis], tau.position()[axis]);
    let far = if at == (start + 1) % shape[axis] {
        1
    } else {
        0
    };
    let near = if at == start { 1 } else { 0 };
    sign * (far - near)
}

fn check_lattice<const D: usize>(shape: [usize; D], periodic: [bool; D]) {
    let at = format!("{shape:?} periodic {periodic:?}");
    let lattice = LatticeComplex::<D, f64>::new(shape, periodic);
    let axes = || shape.iter().copied().zip(periodic.iter().copied());

    // Cell counts are the coefficients of Π (vᵢ + eᵢ x).
    let counts = product_polynomial(axes().map(|(n, p)| (n, edges_1d(n, p))));
    let cells: Vec<Vec<LatticeCell<D>>> = (0..=D).map(|k| lattice.cells(k).collect()).collect();
    for k in 0..=D {
        assert_eq!(lattice.num_cells(k), counts[k], "n_{k} of {at}");
        assert_eq!(cells[k].len(), counts[k], "cells({k}) of {at}");
        assert!(cells[k].iter().all(|c| c.dim() == k), "grade {k} of {at}");

        // Orientation-major, then axis 0 fastest; a strict order also excludes duplicates.
        let key = |c: &LatticeCell<D>| {
            let mut p = c.position().to_vec();
            p.reverse();
            (c.orientation(), p)
        };
        assert!(
            cells[k].windows(2).all(|w| key(&w[0]) < key(&w[1])),
            "order of cells({k}) of {at}"
        );
    }
    assert_eq!(lattice.num_cells(D + 1), 0, "n above the top of {at}");
    assert_eq!(lattice.cells(D + 1).count(), 0, "cells above the top");

    // The Euler characteristic is multiplicative over the axes.
    let alternating: i64 = (0..=D)
        .map(|k| (1 - 2 * (k as i64 % 2)) * lattice.num_cells(k) as i64)
        .sum();
    let product: i64 = axes()
        .map(|(n, p)| n as i64 - edges_1d(n, p) as i64)
        .product();
    assert_eq!(alternating, product, "Euler characteristic of {at}");

    // The boundary matrix against the geometric incidence numbers.
    let boundary: Vec<Vec<Vec<i64>>> = (0..=D + 1)
        .map(|k| dense(&lattice.boundary_matrix(k)))
        .collect();
    for k in 1..=D {
        for (i, tau) in cells[k - 1].iter().enumerate() {
            for (j, sigma) in cells[k].iter().enumerate() {
                assert_eq!(
                    boundary[k][i][j],
                    incidence(shape, sigma, tau),
                    "∂_{k}[{tau:?}, {sigma:?}] of {at}"
                );
            }
        }
    }
    assert_eq!(lattice.boundary_matrix(0).shape(), (0, counts[0]));
    assert_eq!(lattice.boundary_matrix(D + 1).shape(), (counts[D], 0));
    assert_eq!(lattice.boundary_matrix(D + 2).shape(), (0, 0));

    // ∂∘∂ = 0.
    for k in 1..D {
        for row in &boundary[k] {
            for j in 0..counts[k + 1] {
                let entry: i64 = row
                    .iter()
                    .zip(&boundary[k + 1])
                    .map(|(a, b_row)| a * b_row[j])
                    .sum();
                assert_eq!(entry, 0, "∂_{k}∂_{} of {at}", k + 1);
            }
        }
    }

    // δ_k = (∂_{k+1})ᵀ, as a matrix and cell by cell through the dual lattice.
    let dual = DualLatticeComplex::new(lattice.clone());
    for k in 0..=D {
        let delta = dense(&lattice.coboundary_matrix(k));
        let upper = if k < D { counts[k + 1] } else { 0 };
        assert_eq!(delta.len(), upper, "rows of δ_{k} of {at}");
        for (i, tau) in cells[k].iter().enumerate() {
            let mut row = vec![0i64; upper];
            for (sigma, c) in dual.coboundary(tau) {
                let j = cells[k + 1]
                    .iter()
                    .position(|s| *s == sigma)
                    .expect("a coboundary term is a cell of the lattice");
                row[j] += c as i64;
            }
            for j in 0..upper {
                assert_eq!(delta[j][i], boundary[k + 1][i][j], "δ_{k} of {at}");
                assert_eq!(row[j], boundary[k + 1][i][j], "δ({tau:?}) of {at}");
            }
        }
    }

    // Betti numbers of T^p, against the rank computation over two fields.
    let betti = product_polynomial(periodic.iter().filter(|&&p| p).map(|_| (1, 1)));
    for k in 0..=D + 1 {
        let expected = if k < betti.len() { betti[k] } else { 0 };
        assert_eq!(lattice.betti_number(k), expected, "b_{k} of {at}");
        for field in [HomologyField::Rational, HomologyField::Gf2] {
            let computed = lattice
                .betti_number_over(k, field)
                .expect("the ranks of a small lattice are computable");
            assert_eq!(computed, expected, "b_{k} over {field:?} of {at}");
        }
    }
}

#[test]
fn chain_complex_laws_in_one_dimension() {
    for n in 1..=5 {
        check_lattice([n], [O]);
        check_lattice([n], [P]);
    }
}

#[test]
fn chain_complex_laws_in_two_dimensions() {
    for periodic in [[O, O], [P, O], [O, P], [P, P]] {
        for shape in [[2, 3], [4, 3], [1, 3], [3, 1], [2, 1], [1, 1]] {
            check_lattice(shape, periodic);
        }
    }
}

#[test]
fn chain_complex_laws_in_three_dimensions() {
    for periodic in [[O, O, O], [P, O, O], [O, P, O], [O, P, P], [P, P, P]] {
        for shape in [[2, 3, 4], [3, 1, 2]] {
            check_lattice(shape, periodic);
        }
    }
}

#[test]
fn chain_complex_laws_in_four_dimensions() {
    check_lattice([2, 3, 2, 3], [O, O, O, O]);
    check_lattice([2, 1, 3, 2], [P, P, P, P]);
    check_lattice([2, 3, 1, 2], [P, O, P, O]);
    check_lattice([1, 2, 2, 3], [O, P, O, P]);
}

/// `S¹ × S¹ × S¹ × S¹` with four different periods.
#[test]
fn four_torus_has_the_binomial_betti_numbers() {
    let torus = LatticeComplex::<4, f64>::torus([2, 3, 4, 5]);
    let betti: Vec<usize> = (0..=5).map(|k| torus.betti_number(k)).collect();
    assert_eq!(betti, [1, 4, 6, 4, 1, 0]);
}

/// A lattice with an axis of extent zero has no cells and therefore no homology.
#[test]
fn a_lattice_without_cells_has_trivial_homology() {
    for periodic in [[O, O], [P, O], [O, P], [P, P]] {
        for shape in [[0, 3], [3, 0], [0, 0]] {
            let lattice = LatticeComplex::<2, f64>::new(shape, periodic);
            for k in 0..=3 {
                assert_eq!(lattice.num_cells(k), 0, "{shape:?} {periodic:?} k={k}");
                assert_eq!(lattice.cells(k).count(), 0, "{shape:?} {periodic:?} k={k}");
                assert_eq!(lattice.betti_number(k), 0, "{shape:?} {periodic:?} k={k}");
                assert_eq!(
                    lattice
                        .betti_number_over(k, HomologyField::Rational)
                        .expect("the rank of an empty matrix is zero"),
                    0,
                    "{shape:?} {periodic:?} k={k}"
                );
            }
        }
    }
}

/// The D-cubes around a hinge start at the hinge or one step before it along each of the two axes
/// the hinge does not span.
fn check_hinge_neighbors<const D: usize>(shape: [usize; D], periodic: [bool; D]) {
    let lattice = LatticeComplex::<D, f64>::new(shape, periodic);
    let cubes: Vec<LatticeCell<D>> = lattice.cells(D).collect();

    for (id, hinge) in lattice.cells(D - 2).enumerate() {
        let expected: BTreeSet<usize> = cubes
            .iter()
            .enumerate()
            .filter(|(_, cube)| {
                (0..D).all(|d| {
                    let (h, c) = (hinge.position()[d], cube.position()[d]);
                    let spans = hinge.orientation() & (1 << d) != 0;
                    h == c || (!spans && h == (c + 1) % shape[d])
                })
            })
            .map(|(i, _)| i)
            .collect();

        let found = lattice.hinge_top_cube_neighbors(id);
        assert_eq!(found.len(), expected.len(), "duplicates at {hinge:?}");
        assert_eq!(
            found.into_iter().collect::<BTreeSet<_>>(),
            expected,
            "cubes around {hinge:?} of {shape:?} {periodic:?}"
        );
    }
    let past_the_end = lattice.num_cells(D - 2);
    assert!(lattice.hinge_top_cube_neighbors(past_the_end).is_empty());
}

#[test]
fn hinge_neighbors_are_the_surrounding_cubes() {
    for periodic in [[O, O], [P, O], [O, P], [P, P]] {
        check_hinge_neighbors([4, 3], periodic);
        check_hinge_neighbors([2, 3], periodic);
    }
    check_hinge_neighbors([2, 3, 4], [O, O, O]);
    check_hinge_neighbors([3, 2, 4], [P, O, P]);
    check_hinge_neighbors([2, 3, 2, 3], [P, P, O, P]);
}

/// Equality, cloning and the memoized matrices.
#[test]
fn a_clone_reproduces_every_operator() {
    let lattice = LatticeComplex::<3, f64>::new([2, 3, 4], [P, O, P]);
    // Fill part of the caches, so that the clone starts from filled and from empty slots.
    let _ = lattice.boundary_matrix(1);
    let _ = lattice.coboundary_matrix(1);
    let copy = lattice.clone();
    let fresh = LatticeComplex::<3, f64>::new([2, 3, 4], [P, O, P]);

    assert_eq!(copy, lattice);
    for k in 0..=4 {
        assert_eq!(copy.boundary_matrix(k), fresh.boundary_matrix(k));
        assert_eq!(copy.coboundary_matrix(k), fresh.coboundary_matrix(k));
    }
}

#[test]
fn the_uniform_layout_reports_shape_and_periodicity() {
    let lattice = LatticeComplex::<3, f64>::new([2, 3, 4], [P, O, P]);
    assert_eq!(
        lattice.uniform_lattice_layout(),
        Some((vec![2, 3, 4], vec![P, O, P]))
    );
}

/// The dual of a k-cell spans the complementary axes at the same position, and dualizing twice
/// returns the cell, for every cell of a lattice with four different extents.
#[test]
fn the_dual_cell_is_an_involution_on_every_grade() {
    let lattice = LatticeComplex::<4, f64>::torus([1, 2, 3, 2]);
    let dual = DualLatticeComplex::new(lattice.clone());
    for k in 0..=4 {
        let mut images = HashSet::new();
        for cell in lattice.cells(k) {
            let star = dual.dual_cell(&cell);
            assert_eq!(star.cell_dim(), 4 - k);
            assert_eq!(star.position(), cell.position());
            assert_eq!(star.orientation() | cell.orientation(), 0b1111);
            assert_eq!(star.orientation() & cell.orientation(), 0);
            assert_eq!(dual.dual_cell(&star), cell);
            images.insert(star);
        }
        assert_eq!(images.len(), lattice.num_cells(4 - k));
    }
}
