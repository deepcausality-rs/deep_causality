/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the cut-cell registry accessors: the cell-merging floor's
//! no-op arm, the staircase no-slip edge set on an open lattice, and the dual
//! clip on a degenerate lattice.

use deep_causality_topology::{
    CellularComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, LatticeCell, LatticeComplex,
};

const TOL: f64 = 1e-12;

/// Index of the top cell whose base is `base` on a 2-D lattice.
fn top_index(lattice: &LatticeComplex<2, f64>, base: [usize; 2]) -> usize {
    let top = LatticeCell::<2>::new(base, 0b11);
    lattice.cells(2).position(|c| c == top).unwrap()
}

#[test]
fn clipped_cell_volume_keeps_a_free_volume_above_the_floor() {
    // Cell merging inflates only volumes below `min_fraction · full`. A cut
    // cell holding 0.8 of a unit cell is already above a 0.2 floor, so the
    // clipped volume is its own 0.8.
    let lattice = LatticeComplex::<2, f64>::square_torus(4);
    let geom = CubicalReggeGeometry::<2, f64>::uniform(1.0);
    let base = [1usize, 1usize];
    let top = LatticeCell::<2>::new(base, 0b11);
    let idx = top_index(&lattice, base);

    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(
        idx,
        CutCell::<2, f64>::cut(1.0, 0.8, [[1.0, 1.0], [1.0, 1.0]], Vec::new()),
    );
    let stab = reg.with_cell_merging(0.2);

    let v = stab.clipped_cell_volume(&geom, &lattice, &top);
    assert!((v - 0.8).abs() < TOL, "expected the unfloored 0.8, got {v}");
}

#[test]
fn clipped_cell_volume_leaves_a_dry_cell_at_zero() {
    // A fully solid cell has zero free volume. The floor applies to free
    // volumes only, so an interior-solid cell stays dry and is dropped from the
    // dynamics rather than inflated.
    let lattice = LatticeComplex::<2, f64>::square_torus(4);
    let geom = CubicalReggeGeometry::<2, f64>::uniform(1.0);
    let base = [2usize, 1usize];
    let top = LatticeCell::<2>::new(base, 0b11);
    let idx = top_index(&lattice, base);

    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(idx, CutCell::<2, f64>::solid(1.0));
    let stab = reg.with_cell_merging(0.25);

    let v = stab.clipped_cell_volume(&geom, &lattice, &top);
    assert_eq!(v, 0.0, "a dry cell keeps its zero volume");
}

#[test]
fn solid_incident_edges_on_an_open_lattice_pins_the_solid_cube_ring() {
    // Open 3x3 lattice: top cells have bases (0,0), (1,0), (0,1), (1,1). Mark
    // the cube at base (0,0) solid; it spans [0,1] x [0,1], so exactly its four
    // bounding edges are pinned:
    //   axis-0 edges at (0,0) and (0,1)  -> flat indices 0 and 2,
    //   axis-1 edges at (0,0) and (1,0)  -> flat indices 6 and 7.
    // The `iter_cells(1)` order is axis-major with axis 0 varying fastest:
    // six axis-0 edges (2 x 3 positions) precede six axis-1 edges (3 x 2).
    let lattice = LatticeComplex::<2, f64>::square_open(3);
    let idx = top_index(&lattice, [0, 0]);

    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(idx, CutCell::<2, f64>::solid(1.0));

    let pinned = reg.solid_incident_edges(&lattice);
    assert_eq!(pinned, vec![0, 2, 6, 7]);
}

#[test]
fn solid_incident_edges_is_empty_without_solid_cells() {
    // A registry holding only cut cells pins nothing: the staircase set covers
    // solid cells, whose interiors carry no flow.
    let lattice = LatticeComplex::<2, f64>::square_open(3);
    let idx = top_index(&lattice, [0, 0]);

    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(
        idx,
        CutCell::<2, f64>::cut(1.0, 0.5, [[0.5, 0.5], [0.5, 0.5]], Vec::new()),
    );

    assert!(reg.solid_incident_edges(&lattice).is_empty());
}

#[test]
fn dual_fluid_fraction_is_zero_on_a_lattice_with_a_zero_extent() {
    // A lattice with a zero extent along one axis holds no cells, so an edge's
    // dual has no in-bounds incident cube. Every corner is outside the domain
    // and contributes 0, and the fraction is the empty average: 0.
    let lattice = LatticeComplex::<2, f64>::open([3, 0]);
    let reg = CutCellRegistry::<2, f64>::new();
    let edge = LatticeCell::<2>::new([0, 0], 0b01);

    assert_eq!(
        reg.dual_fluid_fraction(&CubicalReggeGeometry::unit(), &lattice, &edge),
        0.0
    );
}

#[test]
fn dual_fluid_fraction_of_an_interior_edge_on_an_empty_registry_is_one() {
    // On a torus with no registered cells every incident cube is fluid, so the
    // dual clip is the identity.
    let lattice = LatticeComplex::<2, f64>::square_torus(4);
    let reg = CutCellRegistry::<2, f64>::new();
    let edge = LatticeCell::<2>::new([1, 1], 0b01);

    assert_eq!(
        reg.dual_fluid_fraction(&CubicalReggeGeometry::unit(), &lattice, &edge),
        1.0
    );
}

/// A registry over every top cell whose fluid fraction `(id + 1) / (count + 1)` differs from cell
/// to cell; every third cell is solid instead.
fn distinct_fractions<const D: usize>(lattice: &LatticeComplex<D, f64>) -> CutCellRegistry<D, f64> {
    let count = lattice.iter_cells(D).count();
    let mut reg = CutCellRegistry::new();
    for id in 0..count {
        let fraction = (id + 1) as f64 / (count + 1) as f64;
        let cut = if id % 3 == 0 {
            CutCell::solid(2.0)
        } else {
            CutCell::cut(2.0, 2.0 * fraction, [[0.5; 2]; D], Vec::new())
        };
        reg.insert(id, cut);
    }
    reg
}

/// The top cells that have `cell` on their boundary, found by scanning all of them: the cube at
/// `base` spans `base[a]..=base[a] + 1` along every axis.
fn incident_cubes<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    cell: &LatticeCell<D>,
) -> Vec<usize> {
    lattice
        .iter_cells(D)
        .enumerate()
        .filter(|(_, cube)| {
            (0..D).all(|a| {
                let (p, b) = (cell.position()[a], cube.position()[a]);
                let upper = if lattice.periodic()[a] {
                    (b + 1) % lattice.shape()[a]
                } else {
                    b + 1
                };
                let spans = cell.orientation() & (1 << a) != 0;
                p == b || (!spans && p == upper)
            })
        })
        .map(|(id, _)| id)
        .collect()
}

fn check_incidence_accessors<const D: usize>(shape: [usize; D], periodic: [bool; D]) {
    let lattice = LatticeComplex::<D, f64>::new(shape, periodic);
    let reg = distinct_fractions(&lattice);
    for k in 0..=D {
        for cell in lattice.iter_cells(k) {
            let sum: f64 = incident_cubes(&lattice, &cell)
                .into_iter()
                .map(|id| {
                    reg.get(id)
                        .expect("every cell is recorded")
                        .volume_fraction()
                })
                .sum();
            let want = sum / (1u32 << (D - k)) as f64;
            let got = reg.dual_fluid_fraction(&CubicalReggeGeometry::unit(), &lattice, &cell);
            assert!(
                (got - want).abs() < TOL,
                "{periodic:?}, {cell:?}: got {got}, want {want}"
            );
        }
    }
    let pinned: Vec<usize> = lattice
        .iter_cells(1)
        .enumerate()
        .filter(|(_, edge)| {
            incident_cubes(&lattice, edge)
                .into_iter()
                .any(|id| id % 3 == 0)
        })
        .map(|(id, _)| id)
        .collect();
    assert_eq!(reg.solid_incident_edges(&lattice), pinned, "{periodic:?}");
    assert!(pinned.len() < lattice.iter_cells(1).count());
}

#[test]
fn dual_fractions_and_pinned_edges_follow_from_the_incident_cubes() {
    for periodic in [[false, false], [true, false], [false, true], [true, true]] {
        check_incidence_accessors([5, 4], periodic);
    }
    check_incidence_accessors([4, 5, 3], [false, false, false]);
    check_incidence_accessors([4, 5, 3], [true, false, true]);
    check_incidence_accessors([7], [false]);
}

#[test]
fn a_dual_fraction_wraps_a_position_given_past_a_periodic_axis() {
    let lattice = LatticeComplex::<2, f64>::new([5, 4], [true, false]);
    let reg = distinct_fractions(&lattice);
    let at = |x| {
        reg.dual_fluid_fraction(
            &CubicalReggeGeometry::unit(),
            &lattice,
            &LatticeCell::<2>::vertex([x, 1]),
        )
    };
    assert_eq!(at(5), at(0));
}

#[test]
fn cell_merging_raises_only_free_measures_below_the_floor() {
    let lattice = LatticeComplex::<2, f64>::square_torus(4);
    let geom = CubicalReggeGeometry::<2, f64>::per_axis([2.0, 3.0]);
    let base = [1, 2];
    let top = LatticeCell::<2>::new(base, 0b11);
    for (fraction, floor, want) in [
        (0.1, 0.3, 0.3),
        (0.3, 0.3, 0.3),
        (0.7, 0.3, 0.7),
        (0.0, 0.3, 0.0),
        (0.4, 0.9, 0.9),
    ] {
        let mut reg = CutCellRegistry::<2, f64>::new();
        reg.insert(
            top_index(&lattice, base),
            CutCell::cut(6.0, 6.0 * fraction, [[0.5; 2]; 2], Vec::new()),
        );
        let reg = reg.with_cell_merging(floor);
        let volume = reg.clipped_cell_volume(&geom, &lattice, &top);
        assert!((volume - 6.0 * want).abs() < TOL, "{fraction}: {volume}");
        // The dual of the top cell itself is the cell's own fraction.
        let dual = reg.dual_fluid_fraction(&CubicalReggeGeometry::unit(), &lattice, &top);
        assert!((dual - want).abs() < TOL, "{fraction}: {dual}");
        // A vertex of the cell averages it with three fluid cells.
        let vertex = reg.dual_fluid_fraction(
            &CubicalReggeGeometry::unit(),
            &lattice,
            &LatticeCell::vertex(base),
        );
        let mean = ((3.0 + fraction) / 4.0).max(floor);
        assert!((vertex - mean).abs() < TOL, "{fraction}: {vertex}");
    }
}

#[test]
fn a_registry_built_from_a_map_holds_its_cells() {
    let cells = std::collections::HashMap::from([
        (3, CutCell::<2, f64>::solid(1.0)),
        (5, CutCell::cut(1.0, 0.25, [[0.5; 2]; 2], Vec::new())),
    ]);
    let reg = CutCellRegistry::from_map(cells.clone());
    assert_eq!(reg.len(), 2);
    assert_eq!(reg.get(3), cells.get(&3));
    assert_eq!(reg.get(5), cells.get(&5));
    assert_eq!(reg.cell_merging_floor(), None);
}

#[test]
fn the_volume_fraction_of_a_zero_volume_cell_is_zero() {
    let cut = CutCell::<2, f64>::cut(0.0, 0.0, [[0.5; 2]; 2], Vec::new());
    assert_eq!(cut.volume_fraction(), 0.0);
    let cut = CutCell::<2, f64>::cut(8.0, 2.0, [[0.5; 2]; 2], Vec::new());
    assert_eq!(cut.volume_fraction(), 0.25);
}

/// On a graded metric the star times the primal volume is the wet part of the dual cell: every
/// incident cube holds the box between `cell` and the midpoints of its own edges.
fn check_graded_star(shape: [usize; 2], periodic: [bool; 2]) {
    let lattice = LatticeComplex::<2, f64>::new(shape, periodic);
    let geom = CubicalReggeGeometry::from_graded_geometric(&lattice, [1.0, 0.5], [1.7, 0.6]);
    let reg = distinct_fractions(&lattice);
    let spacing = |a: usize, i: usize| [1.0, 0.5][a] * [1.7f64, 0.6][a].powi(i as i32);
    let cubes: Vec<_> = lattice.iter_cells(2).collect();
    for k in 0..=2 {
        let star = geom.cut_hodge_star_matrix(&lattice, &reg, k).unwrap();
        for (i, cell) in lattice.iter_cells(k).enumerate() {
            let active = |a: usize| cell.orientation() & (1 << a) != 0;
            let wet: f64 = incident_cubes(&lattice, &cell)
                .into_iter()
                .map(|id| {
                    let part: f64 = (0..2)
                        .filter(|&a| !active(a))
                        .map(|a| 0.5 * spacing(a, cubes[id].position()[a]))
                        .product();
                    part * reg
                        .get(id)
                        .expect("every cell is recorded")
                        .volume_fraction()
                })
                .sum();
            let primal: f64 = (0..2)
                .filter(|&a| active(a))
                .map(|a| spacing(a, cell.position()[a]))
                .product();
            let got = star.get_value_at(i, i) * primal;
            assert!(
                (got - wet).abs() < 1e-12 * wet.max(1.0),
                "{cell:?}: {got} against {wet}"
            );
        }
    }
}

#[test]
fn the_cut_star_of_a_graded_metric_holds_the_wet_dual_volumes() {
    check_graded_star([5, 4], [false, false]);
    check_graded_star([5, 4], [true, false]);
    check_graded_star([4, 5], [true, true]);
}

#[test]
fn a_dual_fraction_weights_each_cube_by_its_share_of_the_dual_cell() {
    // Edges of length 1 and 3 meet at the middle vertex; its dual cell reaches 0.5 into the wet
    // one and 1.5 into the dry one.
    let lattice = LatticeComplex::<1, f64>::open([3]);
    let geom = CubicalReggeGeometry::from_edge_lengths(vec![1.0, 3.0]);
    let mut reg = CutCellRegistry::<1, f64>::new();
    reg.insert(1, CutCell::solid(3.0));
    let vertex = LatticeCell::<1>::vertex([1]);
    assert_eq!(reg.dual_fluid_fraction(&geom, &lattice, &vertex), 0.25);
    let uniform = CubicalReggeGeometry::uniform(3.0);
    assert_eq!(reg.dual_fluid_fraction(&uniform, &lattice, &vertex), 0.5);
}

#[test]
#[should_panic(expected = "one length per lattice edge")]
fn a_dual_fraction_refuses_a_per_edge_metric_with_missing_lengths() {
    let lattice = LatticeComplex::<1, f64>::open([3]);
    let geom = CubicalReggeGeometry::from_edge_lengths(vec![1.0]);
    let mut reg = CutCellRegistry::<1, f64>::new();
    reg.insert(1, CutCell::solid(3.0));
    reg.dual_fluid_fraction(&geom, &lattice, &LatticeCell::<1>::vertex([1]));
}

#[test]
fn a_graded_dual_fraction_wraps_a_position_given_past_a_periodic_axis() {
    let lattice = LatticeComplex::<2, f64>::torus([3, 4]);
    let geom = CubicalReggeGeometry::from_edge_lengths(
        (0..lattice.iter_cells(1).count())
            .map(|i| 1.0 + 0.25 * i as f64)
            .collect(),
    );
    let reg = distinct_fractions(&lattice);
    for k in 0..=2 {
        for cell in lattice.iter_cells(k) {
            let [x, y] = *cell.position();
            let want = reg.dual_fluid_fraction(&geom, &lattice, &cell);
            for past in [[x + 3, y], [x, y + 4], [x + 6, y + 4]] {
                let same = LatticeCell::<2>::new(past, cell.orientation());
                assert_eq!(reg.dual_fluid_fraction(&geom, &lattice, &same), want);
            }
        }
    }
}
