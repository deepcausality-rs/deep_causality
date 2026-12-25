/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `KRing<const K>` — Chebyshev-distance-≤-K neighborhood on `LatticeComplex<D>`.

use deep_causality_topology::{KRing, LatticeComplex, Moore, Neighborhood};

#[test]
fn test_k_ring_zero_yields_empty() {
    let c = LatticeComplex::<2, f64>::new([4, 4], [false, false]);
    let n: Vec<_> = KRing::<0>.neighbors(&c, 4).collect();
    assert!(n.is_empty(), "KRing<0> excludes the target itself");
}

#[test]
fn test_k_ring_one_matches_moore() {
    // KRing<1> is equivalent to Moore on the same lattice.
    let c = LatticeComplex::<2, f64>::new([4, 4], [false, false]);
    let mut a: Vec<_> = KRing::<1>.neighbors(&c, 4).collect();
    let mut b: Vec<_> = Moore.neighbors(&c, 4).collect();
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b);
}

#[test]
fn test_k_ring_two_torus_full_count() {
    // On a 5x5 torus the top grid is 5x5 = 25. KRing<2> yields (2*2 + 1)^2 - 1 = 24.
    let c = LatticeComplex::<2, f64>::new([5, 5], [true, true]);
    let n: Vec<_> = KRing::<2>.neighbors(&c, 0).collect();
    assert_eq!(n.len(), 24);
}

#[test]
fn test_k_ring_two_open_corner_clipped() {
    // 6x6 open lattice -> 5x5 top grid. From corner (0,0) with K=2, candidates
    // come from a (2K+1) x (2K+1) = 5x5 stencil clipped to the upper-right
    // quadrant: positions (0..=2) x (0..=2) minus the origin = 9 - 1 = 8.
    let c = LatticeComplex::<2, f64>::new([6, 6], [false, false]);
    let n: Vec<_> = KRing::<2>.neighbors(&c, 0).collect();
    assert_eq!(n.len(), 8);
}

#[test]
fn test_k_ring_invalid_cell_id_is_empty() {
    let c = LatticeComplex::<2, f64>::new([4, 4], [false, false]);
    let n: Vec<_> = KRing::<2>.neighbors(&c, 9999).collect();
    assert!(n.is_empty());
}

/// The cells at Chebyshev distance `1..=k`, by scanning every cell of the grid.
fn brute_force<const D: usize>(
    cells: [usize; D],
    periodic: [bool; D],
    k: usize,
    target: usize,
) -> Vec<usize> {
    let position = |mut id: usize| -> [usize; D] {
        core::array::from_fn(|a| {
            let p = id % cells[a];
            id /= cells[a];
            p
        })
    };
    let t = position(target);
    (0..cells.iter().product())
        .filter(|&id| {
            let p = position(id);
            let distance = (0..D)
                .map(|a| {
                    let d = p[a].abs_diff(t[a]);
                    if periodic[a] { d.min(cells[a] - d) } else { d }
                })
                .max()
                .expect("a grid has at least one axis");
            distance >= 1 && distance <= k
        })
        .collect()
}

/// Checks `KRing<K>` at every cell of a grid with `cells` top cells per axis.
fn check_every_cell<const K: usize, const D: usize>(cells: [usize; D], periodic: [bool; D]) {
    let shape = core::array::from_fn(|a| cells[a] + usize::from(!periodic[a]));
    let c = LatticeComplex::<D, f64>::new(shape, periodic);
    for target in 0..cells.iter().product() {
        let mut got: Vec<_> = KRing::<K>.neighbors(&c, target).collect();
        got.sort_unstable();
        assert_eq!(
            got,
            brute_force(cells, periodic, K, target),
            "K = {K}, cells {cells:?}, periodic {periodic:?}, target {target}"
        );
    }
}

#[test]
fn test_k_ring_lists_each_cell_within_the_distance_once() {
    check_every_cell::<1, 2>([4, 3], [false, true]);
    check_every_cell::<2, 2>([6, 5], [false, false]);
    check_every_cell::<2, 2>([7, 4], [true, false]);
    check_every_cell::<1, 3>([3, 4, 5], [false, true, false]);
    check_every_cell::<2, 3>([5, 6, 3], [true, false, false]);
}

#[test]
fn test_k_ring_on_an_axis_the_ring_wraps_around() {
    // Several offsets reach the same cell, and some reach the target itself.
    check_every_cell::<1, 2>([2, 5], [true, true]);
    check_every_cell::<1, 2>([1, 4], [true, false]);
    check_every_cell::<2, 2>([3, 4], [true, true]);
    check_every_cell::<3, 1>([5], [true]);
}

#[test]
fn test_k_ring_of_any_radius_covers_the_grid() {
    // A radius beyond the grid reaches every other cell, for every representable radius.
    fn reach<const K: usize>(periodic: [bool; 2]) -> Vec<usize> {
        let c = LatticeComplex::<2, f64>::new([5, 4], periodic);
        let mut ids: Vec<_> = KRing::<K>.neighbors(&c, 7).collect();
        ids.sort_unstable();
        ids
    }
    for periodic in [[true, true], [true, false], [false, false]] {
        let all = reach::<9>(periodic);
        let cells = (0..2)
            .map(|a| [5, 4][a] - usize::from(!periodic[a]))
            .product::<usize>();
        let others: Vec<_> = (0..cells).filter(|&id| id != 7).collect();
        assert_eq!(all, others);
        assert_eq!(reach::<{ usize::MAX }>(periodic), all);
        assert_eq!(reach::<{ usize::MAX / 2 + 1 }>(periodic), all);
        assert_eq!(reach::<{ usize::MAX / 2 }>(periodic), all);
    }
}

#[test]
fn test_k_ring_wraps_on_an_axis_of_the_largest_extent() {
    const N: usize = usize::MAX;
    let c = LatticeComplex::<1, f64>::torus([N]);
    for (target, ring) in [
        (0, [N - 2, N - 1, 1, 2]),
        (1, [N - 1, 0, 2, 3]),
        (N / 2, [N / 2 - 2, N / 2 - 1, N / 2 + 1, N / 2 + 2]),
        (N - 2, [N - 4, N - 3, N - 1, 0]),
        (N - 1, [N - 3, N - 2, 0, 1]),
    ] {
        let got: Vec<_> = KRing::<2>.neighbors(&c, target).collect();
        assert_eq!(got, ring, "target {target}");
    }
}
