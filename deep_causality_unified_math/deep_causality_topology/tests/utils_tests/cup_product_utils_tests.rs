/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::utils_tests::{
    axis_mask, delta, direction_cochain, lattice_index, layout_of, max_abs_diff, open_layout,
    pseudo_cochain, simplex_index, tetrahedron, torus_layout,
};
use deep_causality_topology::{CellularComplex, ChainComplex, LatticeComplex, Simplex};

#[test]
fn layouts_carry_extent_and_periodicity_per_axis() {
    assert_eq!(torus_layout(3, 4), (vec![4, 4, 4], vec![true, true, true]));
    assert_eq!(open_layout(2, 5), (vec![5, 5], vec![false, false]));
    assert_eq!(
        layout_of(&[2, 3], &[true, false]),
        (vec![2, 3], vec![true, false])
    );
}

#[test]
fn axis_mask_sets_one_bit_per_axis() {
    assert_eq!(axis_mask(&[]), 0);
    assert_eq!(axis_mask(&[0]), 1);
    assert_eq!(axis_mask(&[1, 3]), 0b1010);
}

#[test]
fn tetrahedron_has_binomial_cell_counts() {
    let c = tetrahedron();
    let counts: Vec<_> = (0..4).map(|k| c.num_cells(k)).collect();
    assert_eq!(counts, [4, 6, 4, 1]);
}

/// The coboundary of a vertex function is its difference along each edge, head minus tail.
#[test]
fn delta_of_a_vertex_function_is_its_difference_along_the_edges() {
    let c = tetrahedron();
    let f = [1.0, 4.0, 9.0, 25.0];
    let expected: Vec<f64> = c
        .cells(1)
        .map(|e| f[e.vertices()[1]] - f[e.vertices()[0]])
        .collect();
    assert_eq!(expected, [3.0, 8.0, 24.0, 5.0, 21.0, 16.0]);
    assert_eq!(delta(&c, 0, &f), expected);
}

/// Draws 334, 26, 538, 503 and 294 of `seed = 42`, mapped to `[−1, 1)`.
const REFERENCE_SEED_42: [f64; 5] = [
    334.0 / 500.0 - 1.0,
    26.0 / 500.0 - 1.0,
    538.0 / 500.0 - 1.0,
    503.0 / 500.0 - 1.0,
    294.0 / 500.0 - 1.0,
];

/// The reference values come from an independent evaluation of the recurrence
/// `s ← 6364136223846793005 s + 1442695040888963407 mod 2⁶⁴` with the draw
/// `(⌊s / 2³³⌋ mod 1000) / 500 − 1`.
#[test]
fn pseudo_cochain_follows_its_recurrence() {
    assert_eq!(pseudo_cochain(5, 42), REFERENCE_SEED_42);
    assert_ne!(pseudo_cochain(5, 42), pseudo_cochain(5, 43));
    assert!(pseudo_cochain(0, 42).is_empty());

    let long = pseudo_cochain(1000, 7);
    assert!(long.iter().all(|x| (-1.0..1.0).contains(x)));
}

#[test]
fn max_abs_diff_is_the_largest_deviation_of_either_sign() {
    assert_eq!(max_abs_diff(&[1.0, 2.0, 3.0], &[1.5, 6.0, 1.0]), 4.0);
    assert_eq!(max_abs_diff(&[6.0], &[2.0]), 4.0);
    assert_eq!(max_abs_diff(&[], &[]), 0.0);
}

#[test]
#[should_panic(expected = "cochain lengths differ")]
fn max_abs_diff_rejects_cochains_of_different_length() {
    let _ = max_abs_diff(&[1.0], &[1.0, 2.0]);
}

#[test]
fn simplex_index_inverts_the_cell_order() {
    let c = tetrahedron();
    let index = simplex_index(&c, 1);
    assert_eq!(index.len(), 6);
    assert_eq!(index[&Simplex::new(vec![0, 1])], 0);
    assert_eq!(index[&Simplex::new(vec![2, 3])], 5);
}

#[test]
fn lattice_index_inverts_the_cell_order() {
    let c = LatticeComplex::<2, f64>::square_torus(3);
    let index = lattice_index(&c, 1);
    assert_eq!(index.len(), 18);
    for (i, cell) in c.cells(1).enumerate() {
        assert_eq!(index[&cell], i);
    }
}

/// The direction cochains partition the edges, one third of them per axis of a 3-torus.
#[test]
fn direction_cochains_partition_the_edges() {
    let c = LatticeComplex::<3, f64>::cubic_torus(2);
    let parts: Vec<Vec<f64>> = (0..3).map(|dir| direction_cochain(&c, dir)).collect();
    for part in &parts {
        assert_eq!(part.iter().sum::<f64>(), 8.0);
    }
    for (i, cell) in c.cells(1).enumerate() {
        let column: Vec<f64> = parts.iter().map(|p| p[i]).collect();
        let expected: Vec<f64> = (0..3)
            .map(|dir| f64::from(u8::from(cell.orientation() == axis_mask(&[dir]))))
            .collect();
        assert_eq!(column, expected);
    }
}
