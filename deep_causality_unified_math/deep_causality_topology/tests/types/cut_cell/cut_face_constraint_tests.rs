/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The wall rows of `CutCellRegistry::cut_face_constraints`: which edges, which weights and which
//! kinds a cut cell yields, on hand-made fragments and on clipped bodies. The laws of the rows
//! against flows that vanish on the wall are in `wall_row_law_tests`; the projector that consumes
//! the rows is tested in `leray_weighted_tests`.

use deep_causality_algebra::RealField;
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_topology::{
    CellularComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, CutConstraintKind,
    CutFaceConstraint, CutFaceFragment, LatticeCell, LatticeComplex, Primitive, SourceGeometry,
    TopologyErrorEnum,
};
use std::fmt::Debug;

fn tol<R: RealField + FromPrimitive>() -> R {
    R::from_f64(1e-10).unwrap()
}

/// The rows of `reg` on the unit metric.
fn unit_rows<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    reg: &CutCellRegistry<D, f64>,
) -> Vec<CutFaceConstraint<f64>> {
    reg.cut_face_constraints(&CubicalReggeGeometry::unit(), lattice)
        .unwrap()
}

// -- emptiness: full Fluid / Solid cells contribute no cut-face rows -----------------------------

#[test]
fn empty_registry_emits_no_cut_face_rows() {
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let reg = CutCellRegistry::<2, f64>::new();
    assert!(unit_rows(&lattice, &reg).is_empty());
}

#[test]
fn full_fluid_and_solid_cells_emit_no_cut_face_rows() {
    // A registry holding only explicit Fluid and Solid cells (no Cut cells) yields no rows: the
    // cut-face path is for partially-wetted cells; a Solid cell's interior pin is the staircase
    // path's job (spec scenario "Fully-fluid and fully-solid cells are unaffected").
    let lattice = LatticeComplex::<2, f64>::square_torus(4);
    let top = |base: [usize; 2]| {
        lattice
            .cells(2)
            .position(|c| *c.position() == base)
            .unwrap()
    };
    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(top([1, 1]), CutCell::<2, f64>::solid(1.0));
    reg.insert(top([2, 2]), CutCell::<2, f64>::fluid(1.0));
    assert!(unit_rows(&lattice, &reg).is_empty());
}

// -- 2D mechanics: an axis-aligned cut emits one no-penetration + one tangential row -------------

fn edge_index<const D: usize, R: RealField>(
    lattice: &LatticeComplex<D, R>,
    axis: usize,
    pos: [usize; D],
) -> usize {
    lattice
        .cells(1)
        .position(|c| c.orientation().trailing_zeros() as usize == axis && *c.position() == pos)
        .unwrap()
}

/// The entries of a row in ascending edge order.
fn sorted_entries<R: RealField>(row: &CutFaceConstraint<R>) -> Vec<(usize, R)> {
    let mut entries = row.entries().to_vec();
    entries.sort_by_key(|(e, _)| *e);
    entries
}

/// Compares a row with the expected `(edge, weight)` entries, given in any order.
fn assert_entries<R: RealField + FromPrimitive + Debug>(
    row: &CutFaceConstraint<R>,
    mut expected: Vec<(usize, f64)>,
) {
    expected.sort_by_key(|(e, _)| *e);
    let got = sorted_entries(row);
    assert_eq!(got.len(), expected.len(), "{got:?} against {expected:?}");
    for ((e, w), (ee, ew)) in got.iter().zip(&expected) {
        assert_eq!(e, ee);
        assert!(
            (*w - R::from_f64(*ew).unwrap()).abs() < tol::<R>(),
            "edge {e}: {w:?} against {ew}"
        );
    }
}

/// A `+y` wall a quarter of the way up the cell `[1, 1]`. The no-penetration row reads `u_y` from
/// the two `y`-edges, each ½. The tangential row reads `u_x` at the wall: ¾ of the lower `x`-edge
/// and ¼ of the upper one.
fn axis_aligned_cut_emits_normal_and_tangential_rows<R: RealField + FromPrimitive + Debug>() {
    let real = |x: f64| R::from_f64(x).unwrap();
    let lattice = LatticeComplex::<2, R>::square_open(4);
    let cell = LatticeCell::<2>::new([1, 1], 0b11);
    let idx = lattice.cells(2).position(|c| c == cell).unwrap();

    let fragment = CutFaceFragment::<2, R>::new(
        R::one(),
        [R::zero(), R::one()],
        [real(1.5), real(1.25)],
        SourceGeometry::Plane,
    );
    let apertures = [[real(0.75), real(0.75)], [R::zero(), R::one()]];
    let mut reg = CutCellRegistry::<2, R>::new();
    reg.insert(
        idx,
        CutCell::<2, R>::cut(R::one(), real(0.75), apertures, vec![fragment]),
    );

    let rows = reg
        .cut_face_constraints(&CubicalReggeGeometry::unit(), &lattice)
        .unwrap();
    let kinds: Vec<_> = rows.iter().map(|r| r.kind()).collect();
    assert_eq!(
        kinds,
        [
            CutConstraintKind::NoPenetration,
            CutConstraintKind::Tangential
        ]
    );
    for row in &rows {
        // The measure is the fragment area; a static body has target zero.
        assert_eq!(row.row_weight(), R::one());
        assert_eq!(row.target(), R::zero());
    }
    let edge = |axis, pos| edge_index(&lattice, axis, pos);
    assert_entries(
        &rows[0],
        vec![(edge(1, [1, 1]), 0.5), (edge(1, [2, 1]), 0.5)],
    );
    assert_entries(
        &rows[1],
        vec![(edge(0, [1, 1]), 0.75), (edge(0, [1, 2]), 0.25)],
    );
}

#[test]
fn axis_aligned_cut_emits_normal_and_tangential_rows_f64() {
    axis_aligned_cut_emits_normal_and_tangential_rows::<f64>();
}

#[test]
fn axis_aligned_cut_emits_normal_and_tangential_rows_float106() {
    axis_aligned_cut_emits_normal_and_tangential_rows::<Float106>();
}

// -- 3D: a +z wall emits one no-penetration + two tangential rows -------------------------------

#[test]
fn three_d_axis_aligned_cut_emits_one_normal_two_tangential() {
    let lattice = LatticeComplex::<3, f64>::open([3, 3, 3]);
    let reg = one_cut_cell(
        &lattice,
        [1, 1, 1],
        [0.5, 0.5, 0.25],
        &[(1.0, [0.0, 0.0, 1.0])],
    );
    let rows = unit_rows(&lattice, &reg);
    let count = |kind| rows.iter().filter(|r| r.kind() == kind).count();
    assert_eq!(count(CutConstraintKind::NoPenetration), 1);
    assert_eq!(count(CutConstraintKind::Tangential), 2);

    // The no-penetration row reads u_z from the cell's four z-edges.
    let edge = |axis, pos| edge_index(&lattice, axis, pos);
    let z_edges = [[1, 1, 1], [2, 1, 1], [1, 2, 1], [2, 2, 1]];
    assert_entries(
        &rows[0],
        z_edges.iter().map(|&p| (edge(2, p), 0.25)).collect(),
    );
    // Each tangential row reads one component: half of each side, ¾ below the wall and ¼ above.
    assert_entries(
        &rows[1],
        vec![
            (edge(0, [1, 1, 1]), 0.375),
            (edge(0, [1, 2, 1]), 0.375),
            (edge(0, [1, 1, 2]), 0.125),
            (edge(0, [1, 2, 2]), 0.125),
        ],
    );
}

// -- the weights of an inclined wall --------------------------------------------------------------

/// The rows of a wall with normal `(0.6, 0.8)` in the cell `[1, 2]` whose centroid is at
/// `(0.75, 0.25)` in the cell. The tangent is `(0.8, −0.6)`. Interpolation across the cell gives
/// `u_x` the weights ¾ and ¼, `u_y` ¼ and ¾; the shift from the edge midpoints to the centroid,
/// `(¼, −¼)`, adds `±0.168` in the normal row and `±0.024` in the tangential one.
#[test]
fn an_inclined_wall_weights_the_edges_by_position_and_circulation() {
    let lattice = LatticeComplex::<2, f64>::square_open(5);
    let reg = one_cut_cell(&lattice, [1, 2], [0.75, 0.25], &[(1.0, [0.6, 0.8])]);
    let rows = unit_rows(&lattice, &reg);
    assert_eq!(rows.len(), 2);
    let entries = |[bottom, top, left, right]: [f64; 4]| {
        vec![
            (edge_index(&lattice, 0, [1, 2]), bottom),
            (edge_index(&lattice, 0, [1, 3]), top),
            (edge_index(&lattice, 1, [1, 2]), left),
            (edge_index(&lattice, 1, [2, 2]), right),
        ]
    };
    assert_entries(
        &rows[0],
        entries([0.45 - 0.168, 0.15 + 0.168, 0.2 + 0.168, 0.6 - 0.168]),
    );
    assert_entries(
        &rows[1],
        entries([0.6 - 0.024, 0.2 + 0.024, -0.15 + 0.024, -0.45 - 0.024]),
    );
}

/// The coefficients are line integrals, so a component is divided by the side it is integrated
/// over: on cells of 2 by 1 the tangent `(0.8, −0.6)` weights the `x`-edges by `0.8 · ½ / 2`. The
/// graded metric has the same sides at the cell.
#[test]
fn a_row_divides_each_component_by_its_side() {
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let wall = CutFaceFragment::new(1.0, [0.6, 0.8], [3.0, 1.5], SourceGeometry::Plane);
    let id = lattice
        .cells(2)
        .position(|c| *c.position() == [1, 1])
        .unwrap();
    let mut reg = CutCellRegistry::new();
    reg.insert(id, CutCell::cut(2.0, 1.0, [[0.5; 2]; 2], vec![wall]));
    let sides = [[2.0, 2.0, 5.0], [1.0, 1.0, 3.0]];
    let graded = lattice
        .iter_cells(1)
        .map(|c| {
            let axis = c.orientation().trailing_zeros() as usize;
            sides[axis][c.position()[axis]]
        })
        .collect();
    for geom in [
        CubicalReggeGeometry::per_axis([2.0, 1.0]),
        CubicalReggeGeometry::from_edge_lengths(graded),
    ] {
        let rows = reg.cut_face_constraints(&geom, &lattice).unwrap();
        assert_entries(
            &rows[1],
            vec![
                (edge_index(&lattice, 0, [1, 1]), 0.2),
                (edge_index(&lattice, 0, [1, 2]), 0.2),
                (edge_index(&lattice, 1, [1, 1]), -0.3),
                (edge_index(&lattice, 1, [2, 1]), -0.3),
            ],
        );
    }
}

// -- laws over many wall orientations ------------------------------------------------------------

/// The registry holding one cut cell with the given fragments `(area, normal)`, all with their
/// centroid at `local` in the unit cell.
fn one_cut_cell<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    base: [usize; D],
    local: [f64; D],
    walls: &[(f64, [f64; D])],
) -> CutCellRegistry<D, f64> {
    let id = lattice
        .cells(D)
        .position(|c| *c.position() == base)
        .expect("the cell is on the lattice");
    let centroid = core::array::from_fn(|a| base[a] as f64 + local[a]);
    let fragments = walls
        .iter()
        .map(|&(area, n)| CutFaceFragment::new(area, n, centroid, SourceGeometry::Plane))
        .collect();
    let mut reg = CutCellRegistry::new();
    reg.insert(id, CutCell::cut(1.0, 0.5, [[0.5; 2]; D], fragments));
    reg
}

/// The direction a row contracts the velocity with: the weights of the edges along one axis sum
/// to that axis' component, because a constant velocity has no derivative.
fn row_direction<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    row: &CutFaceConstraint<f64>,
) -> [f64; D] {
    let edges: Vec<LatticeCell<D>> = lattice.cells(1).collect();
    let mut dir = [0.0; D];
    for &(e, w) in row.entries() {
        dir[edges[e].orientation().trailing_zeros() as usize] += w;
    }
    dir
}

fn dot<const D: usize>(a: &[f64; D], b: &[f64; D]) -> f64 {
    (0..D).map(|i| a[i] * b[i]).sum()
}

fn check_wall_frame<const D: usize>(lattice: &LatticeComplex<D, f64>, raw: [f64; D]) {
    let n = raw.map(|c| c / dot(&raw, &raw).sqrt());
    let reg = one_cut_cell(lattice, [1; D], [0.25; D], &[(2.5, n)]);
    let rows = unit_rows(lattice, &reg);
    assert_eq!(rows.len(), D);
    assert_eq!(rows[0].kind(), CutConstraintKind::NoPenetration);
    let frame: Vec<[f64; D]> = rows.iter().map(|r| row_direction(lattice, r)).collect();
    for i in 0..D {
        assert_eq!(rows[i].row_weight(), 2.5);
        assert_eq!(rows[i].target(), 0.0);
        assert!((frame[0][i] - n[i]).abs() < 1e-14, "normal {n:?}");
        for j in 0..D {
            let want = if i == j { 1.0 } else { 0.0 };
            let got = dot(&frame[i], &frame[j]);
            assert!(
                (got - want).abs() < 1e-14,
                "normal {n:?}: rows {i}, {j} have product {got}"
            );
        }
    }
    assert!(
        rows[1..]
            .iter()
            .all(|r| r.kind() == CutConstraintKind::Tangential)
    );
}

#[test]
fn the_rows_of_a_wall_contract_with_an_orthonormal_frame() {
    let plane = LatticeComplex::<2, f64>::square_open(4);
    let space = LatticeComplex::<3, f64>::open([4, 5, 4]);
    // `1e-7` puts the normal just off an axis, where Gram-Schmidt cancels most of that axis.
    for c in [0.0, 1e-9, 1e-7, 1e-4, 0.3, 1.0, -2.0] {
        check_wall_frame(&plane, [1.0, c]);
        check_wall_frame(&plane, [c, -1.0]);
        for d in [0.0, 1e-7, -0.6] {
            check_wall_frame(&space, [1.0, c, d]);
            check_wall_frame(&space, [c, -1.0, d]);
            check_wall_frame(&space, [d, c, 1.0]);
        }
    }
}

#[test]
fn edge_weights_are_multilinear_in_the_centroid() {
    let lattice = LatticeComplex::<3, f64>::open([4, 5, 4]);
    let base = [1, 2, 1];
    // The weights of the edges at offsets (0, 0), (1, 0), (0, 1), (1, 1) along the next two axes.
    let expected = [
        [0.4375, 0.4375, 0.0625, 0.0625],     // y = 1/2, z = 1/8
        [0.65625, 0.09375, 0.21875, 0.03125], // z = 1/8, x = 1/4
        [0.375, 0.125, 0.375, 0.125],         // x = 1/4, y = 1/2
    ];
    for (i, weights) in expected.iter().enumerate() {
        let mut n = [0.0; 3];
        n[i] = -1.0;
        let reg = one_cut_cell(&lattice, base, [0.25, 0.5, 0.125], &[(1.0, n)]);
        let (p, q) = ((i + 1) % 3, (i + 2) % 3);
        let entries = weights.iter().enumerate().map(|(corner, w)| {
            let mut pos = base;
            pos[p] += corner & 1;
            pos[q] += corner >> 1;
            (edge_index(&lattice, i, pos), -w)
        });
        assert_entries(&unit_rows(&lattice, &reg)[0], entries.collect());
    }
}

#[test]
fn an_edge_without_weight_is_left_out() {
    // A wall on the upper side of its cell lies on the upper `x`-edge.
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let reg = one_cut_cell(&lattice, [1, 1], [0.5, 1.0], &[(1.0, [0.0, 1.0])]);
    let rows = unit_rows(&lattice, &reg);
    assert_entries(&rows[1], vec![(edge_index(&lattice, 0, [1, 2]), 1.0)]);
}

#[test]
fn the_centroids_of_several_walls_combine_by_area() {
    // Walls at 0.2 and 0.6 of the cell with areas 3 and 1 have their mean at 0.3.
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let wall =
        |area, y| CutFaceFragment::new(area, [0.0, 1.0], [1.5, 1.0 + y], SourceGeometry::Plane);
    let id = lattice
        .cells(2)
        .position(|c| *c.position() == [1, 1])
        .unwrap();
    let mut reg = CutCellRegistry::new();
    reg.insert(
        id,
        CutCell::cut(
            1.0,
            0.5,
            [[0.5; 2]; 2],
            vec![wall(3.0, 0.2), wall(1.0, 0.6)],
        ),
    );
    let rows = unit_rows(&lattice, &reg);
    assert_entries(
        &rows[1],
        vec![
            (edge_index(&lattice, 0, [1, 1]), 0.7),
            (edge_index(&lattice, 0, [1, 2]), 0.3),
        ],
    );
}

#[test]
fn a_wall_without_area_does_not_count() {
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let wall =
        |area, centroid| CutFaceFragment::new(area, [0.0, 1.0], centroid, SourceGeometry::Plane);
    let id = lattice
        .cells(2)
        .position(|c| *c.position() == [1, 1])
        .unwrap();
    // The second centroid lies outside the cell.
    let walls = vec![wall(1.0, [1.5, 1.2]), wall(0.0, [3.5, 3.5])];
    let mut reg = CutCellRegistry::new();
    reg.insert(id, CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], walls));
    let rows = unit_rows(&lattice, &reg);
    assert_entries(
        &rows[1],
        vec![
            (edge_index(&lattice, 0, [1, 1]), 0.8),
            (edge_index(&lattice, 0, [1, 2]), 0.2),
        ],
    );
}

#[test]
fn a_centroid_outside_its_cell_is_refused() {
    let lattice = LatticeComplex::<2, f64>::square_open(5);
    let rows = |locals: &[[f64; 2]]| {
        let walls = locals.iter().map(|l| {
            let centroid = [1.0 + l[0], 2.0 + l[1]];
            CutFaceFragment::new(1.0, [0.0, 1.0], centroid, SourceGeometry::Plane)
        });
        let id = lattice
            .cells(2)
            .position(|c| *c.position() == [1, 2])
            .unwrap();
        let mut reg = CutCellRegistry::new();
        reg.insert(id, CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], walls.collect()));
        reg.cut_face_constraints(&CubicalReggeGeometry::unit(), &lattice)
    };
    for outside in [
        [-0.01, 0.5],
        [1.01, 0.5],
        [0.5, -0.01],
        [0.5, 1.01],
        [f64::NAN, 0.5],
        [0.5, f64::INFINITY],
    ] {
        let err = rows(&[outside]).unwrap_err();
        assert!(matches!(err.0, TopologyErrorEnum::InvalidInput(_)));
    }
    // The mean of these two lies inside.
    assert!(rows(&[[0.5, -0.4], [0.5, 1.4]]).is_err());
    // Rounding is no reason to refuse, and gives the row of the side itself.
    for (local, side) in [(-1e-12, 2), (1.0 + 1e-12, 3)] {
        let rows = rows(&[[0.5, local]]).unwrap();
        assert_entries(&rows[1], vec![(edge_index(&lattice, 0, [1, side]), 1.0)]);
    }
}

#[test]
fn a_registry_that_does_not_fit_the_lattice_is_refused() {
    let lattice = LatticeComplex::<2, f64>::square_open(3);
    let wall = CutFaceFragment::new(1.0, [0.0, 1.0], [0.5, 0.5], SourceGeometry::Plane);
    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(4, CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], vec![wall]));
    let err = reg
        .cut_face_constraints(&CubicalReggeGeometry::unit(), &lattice)
        .unwrap_err();
    assert!(matches!(err.0, TopologyErrorEnum::InvalidInput(_)));
    // A per-edge metric without a length for each edge.
    let mut reg = CutCellRegistry::<2, f64>::new();
    let wall = CutFaceFragment::new(1.0, [0.0, 1.0], [0.5, 0.5], SourceGeometry::Plane);
    reg.insert(0, CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], vec![wall]));
    let short = CubicalReggeGeometry::from_edge_lengths(vec![1.0; 2]);
    assert!(reg.cut_face_constraints(&short, &lattice).is_err());
}

#[test]
fn a_cut_cell_on_the_periodic_seam_constrains_its_own_edges() {
    // The upper corner of the last cell along a periodic axis is the first vertex.
    let lattice = LatticeComplex::<2, f64>::new([4, 5], [true, true]);
    let base = [3, 4];
    let reg = one_cut_cell(&lattice, base, [0.5; 2], &[(1.0, [0.6, 0.8])]);
    let rows = unit_rows(&lattice, &reg);
    let mut edges: Vec<usize> = rows[0].entries().iter().map(|(e, _)| *e).collect();
    edges.sort_unstable();
    let mut expected = vec![
        edge_index(&lattice, 0, [3, 4]),
        edge_index(&lattice, 0, [3, 0]),
        edge_index(&lattice, 1, [3, 4]),
        edge_index(&lattice, 1, [0, 4]),
    ];
    expected.sort_unstable();
    assert_eq!(edges, expected);
}

#[test]
fn several_walls_in_a_cell_combine_by_area() {
    // `2·(1, 0) + 1.5·(0, 1)` has direction `(0.8, 0.6)`; the measure is the total area.
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let walls = [(2.0, [1.0, 0.0]), (1.5, [0.0, 1.0])];
    let reg = one_cut_cell(&lattice, [1, 1], [0.5; 2], &walls);
    let rows = unit_rows(&lattice, &reg);
    let n = row_direction(&lattice, &rows[0]);
    assert!((n[0] - 0.8).abs() < 1e-15 && (n[1] - 0.6).abs() < 1e-15);
    assert_eq!(rows[0].row_weight(), 3.5);
}

#[test]
fn a_cut_cell_without_a_wall_direction_emits_no_rows() {
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let rows = |walls: &[(f64, [f64; 2])]| {
        unit_rows(&lattice, &one_cut_cell(&lattice, [1, 1], [0.5; 2], walls)).len()
    };
    assert_eq!(rows(&[]), 0, "no wall");
    assert_eq!(rows(&[(0.0, [1.0, 0.0])]), 0, "a wall of zero area");
    assert_eq!(rows(&[(1.0, [1.0, 0.0])]), 2, "a wall");
}

#[test]
fn constraint_rows_follow_the_cell_order_when_it_is_deterministic() {
    let lattice = LatticeComplex::<2, f64>::square_open(6);
    let mut reg = CutCellRegistry::<2, f64>::new();
    let centres: Vec<[f64; 2]> = lattice
        .cells(2)
        .map(|c| c.position().map(|p| p as f64 + 0.5))
        .collect();
    for id in [17, 3, 24, 8, 11, 0, 20] {
        let wall = CutFaceFragment::new(
            1.0 + id as f64,
            [1.0, 0.0],
            centres[id],
            SourceGeometry::Plane,
        );
        reg.insert(id, CutCell::cut(1.0, 0.5, [[1.0; 2]; 2], vec![wall]));
    }
    let weights: Vec<f64> = unit_rows(&lattice, &reg.with_deterministic_order())
        .iter()
        .step_by(2)
        .map(|r| r.row_weight() - 1.0)
        .collect();
    assert_eq!(weights, [0.0, 3.0, 8.0, 11.0, 17.0, 20.0, 24.0]);
}

/// The directions of the rows of one kind.
fn directions<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    rows: &[CutFaceConstraint<f64>],
    kind: CutConstraintKind,
) -> Vec<[f64; D]> {
    rows.iter()
        .filter(|r| r.kind() == kind)
        .map(|r| row_direction(lattice, r))
        .collect()
}

#[test]
fn opposed_walls_keep_their_common_frame() {
    // The normals cancel; both walls still have the same tangent. A wall without a normal adds
    // its area only.
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let walls = [(0.75, [0.6, 0.8]), (0.5, [0.0, 0.0]), (0.75, [-0.6, -0.8])];
    let rows = unit_rows(&lattice, &one_cut_cell(&lattice, [1, 1], [0.5; 2], &walls));
    assert_eq!(rows.len(), 2);
    let normal = directions(&lattice, &rows, CutConstraintKind::NoPenetration);
    let tangent = directions(&lattice, &rows, CutConstraintKind::Tangential);
    assert_eq!((normal.len(), tangent.len()), (1, 1));
    assert!((dot(&normal[0], &[0.6, 0.8]).abs() - 1.0).abs() < 1e-14);
    assert!(dot(&tangent[0], &[0.6, 0.8]).abs() < 1e-14);
    assert_eq!(rows[0].row_weight(), 2.0);

    let space = LatticeComplex::<3, f64>::open([4, 5, 4]);
    let walls = [(1.0, [0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, -1.0])];
    let rows = unit_rows(&space, &one_cut_cell(&space, [1; 3], [0.5; 3], &walls));
    let tangent = directions(&space, &rows, CutConstraintKind::Tangential);
    assert_eq!((rows.len(), tangent.len()), (3, 2));
    assert!(tangent.iter().all(|t| t[2].abs() < 1e-15));
}

/// Rows whose directions are an orthonormal basis, all of them tangential.
fn check_full_no_slip<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    rows: &[CutFaceConstraint<f64>],
) {
    let t = directions(lattice, rows, CutConstraintKind::Tangential);
    assert_eq!((rows.len(), t.len()), (D, D));
    for i in 0..D {
        for j in 0..D {
            let want = if i == j { 1.0 } else { 0.0 };
            assert!((dot(&t[i], &t[j]) - want).abs() < 1e-14, "{t:?}");
        }
    }
}

#[test]
fn a_body_inside_a_cell_stops_the_flow_in_every_direction() {
    let plane = LatticeComplex::<2, f64>::square_open(5);
    let geom = CubicalReggeGeometry::unit();
    let disk = Primitive::ball([1.4, 2.5], 0.3);
    let reg = CutCellRegistry::from_primitive(&plane, &geom, &disk).unwrap();
    let rows = unit_rows(&plane, &reg);
    check_full_no_slip(&plane, &rows);
    assert!((rows[0].row_weight() - 0.6 * std::f64::consts::PI).abs() < 1e-14);

    let space = LatticeComplex::<3, f64>::open([4, 4, 2]);
    let rod = Primitive::cylinder(2, [1.4, 1.5, 0.0], 0.3);
    let reg = CutCellRegistry::from_primitive(&space, &CubicalReggeGeometry::unit(), &rod).unwrap();
    check_full_no_slip(&space, &unit_rows(&space, &reg));
}

#[test]
fn a_disk_across_a_narrow_strip_stops_the_flow_along_its_walls() {
    // Cells of width 0.2 in the middle of a disk of radius 1.2 see its top and bottom at once.
    let lattice = LatticeComplex::<2, f64>::square_open(12);
    let geom = CubicalReggeGeometry::per_axis([0.2, 4.0]);
    let u =
        |rows: &[CutFaceConstraint<f64>]| directions(&lattice, rows, CutConstraintKind::Tangential);
    for (cx, count) in [(1.1, 1), (1.07, 2)] {
        let disk = Primitive::ball([cx, 6.0], 1.2);
        let reg = CutCellRegistry::from_primitive(&lattice, &geom, &disk).unwrap();
        let id = lattice
            .cells(2)
            .position(|c| *c.position() == [5, 1])
            .unwrap();
        let mut one = CutCellRegistry::new();
        one.insert(id, reg.get(id).expect("the middle strip is cut").clone());
        let t = u(&one.cut_face_constraints(&geom, &lattice).unwrap());
        assert_eq!(t.len(), count, "centre {cx}: {t:?}");
        assert!(t[0][0].abs() > 0.99, "the walls run along x: {t:?}");
    }
}
