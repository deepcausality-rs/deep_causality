/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Aperture-resolved cut-face no-slip constraint geometry (`add-aperture-resolved-noslip`,
//! Group A). `CutCellRegistry::cut_face_constraints` derives, per `Cut` cell, the wall condition
//! at the wetted fragment as aperture-weighted constraint rows — the smooth replacement for the
//! staircase `solid_incident_edges`.
//!
//! These tests pin the *row data* (which edges, which weights, the normal/tangential split) on
//! known cut geometries, across `f64` and `Float106`. The constrained projector consuming the rows
//! and driving the fragment velocity to zero is the Group B single-cut-cell gate.

use deep_causality_algebra::RealField;
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_topology::{
    CellularComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, CutConstraintKind,
    CutFaceConstraint, CutFaceFragment, LatticeCell, LatticeComplex, Primitive, SourceGeometry,
};

fn tol<R: RealField + FromPrimitive>() -> R {
    R::from_f64(1e-10).unwrap()
}

// -- emptiness: full Fluid / Solid cells contribute no cut-face rows -----------------------------

#[test]
fn empty_registry_emits_no_cut_face_rows() {
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let reg = CutCellRegistry::<2, f64>::new();
    assert!(reg.cut_face_constraints(&lattice).is_empty());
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
    assert!(reg.cut_face_constraints(&lattice).is_empty());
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

/// A cut cell at `[1,1]` with a `+y` wall (solid below), `x`-faces half-wet, `y`-low face dry and
/// `y`-high face wet. The no-penetration row reconstructs `u_y` from the two `y`-edges (each ½);
/// the tangential row reconstructs `u_x` from the single wet `x`-edge (the dry-bounded one drops).
fn axis_aligned_cut_emits_normal_and_tangential_rows<R: RealField + FromPrimitive>() {
    let lattice = LatticeComplex::<2, R>::square_open(4);
    let cell = LatticeCell::<2>::new([1, 1], 0b11);
    let idx = lattice.cells(2).position(|c| c == cell).unwrap();

    let normal = [R::zero(), R::one()];
    let centroid = [R::zero(), R::zero()];
    let fragment = CutFaceFragment::<2, R>::new(R::one(), normal, centroid, SourceGeometry::Plane);
    let apertures = [
        [R::from_f64(0.5).unwrap(), R::from_f64(0.5).unwrap()],
        [R::zero(), R::one()],
    ];
    let mut reg = CutCellRegistry::<2, R>::new();
    reg.insert(
        idx,
        CutCell::<2, R>::cut(
            R::one(),
            R::from_f64(0.5).unwrap(),
            apertures,
            vec![fragment],
        ),
    );

    let rows = reg.cut_face_constraints(&lattice);
    assert_eq!(
        rows.len(),
        2,
        "2D wall: 1 no-penetration + 1 tangential row"
    );

    let no_pen = rows
        .iter()
        .find(|r| r.kind() == CutConstraintKind::NoPenetration)
        .expect("a no-penetration row");
    let tang = rows
        .iter()
        .find(|r| r.kind() == CutConstraintKind::Tangential)
        .expect("a tangential row");

    // Row measure is the fragment area; static-body target is zero.
    assert!((no_pen.row_weight() - R::one()).abs() < tol::<R>());
    assert!(no_pen.target().abs() < tol::<R>());

    // No-penetration (n̂ = +y): the two y-edges, each weight ½.
    let y_lo = edge_index(&lattice, 1, [1, 1]);
    let y_hi = edge_index(&lattice, 1, [2, 1]);
    let mut np = no_pen.entries().to_vec();
    np.sort_by_key(|(e, _)| *e);
    let mut expect_np = [(y_lo, 0.5_f64), (y_hi, 0.5_f64)];
    expect_np.sort_by_key(|(e, _)| *e);
    assert_eq!(np.len(), 2);
    for ((e, w), (ee, ew)) in np.iter().zip(expect_np.iter()) {
        assert_eq!(e, ee);
        assert!((*w - R::from_f64(*ew).unwrap()).abs() < tol::<R>());
    }

    // Tangential (t̂ = ±x): only the wet x-edge at [1,2] survives (the y-low face is dry, so the
    // x-edge at [1,1] drops). This is the key "not the whole edge ring" property.
    let x_dry = edge_index(&lattice, 0, [1, 1]);
    let x_wet = edge_index(&lattice, 0, [1, 2]);
    assert_eq!(tang.entries().len(), 1, "the dry-bounded x-edge drops out");
    let (te, tw) = tang.entries()[0];
    assert_eq!(te, x_wet);
    assert!((tw.abs() - R::one()).abs() < tol::<R>());
    assert!(
        !tang.entries().iter().any(|(e, _)| *e == x_dry),
        "a dry-bounded edge must not be constrained"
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

// -- aperture weighting: a fully-wetted cut reduces to the uniform cell-centre average -----------

#[test]
fn fully_wetted_cut_gives_uniform_cell_centre_weights() {
    // Every aperture 1 ⇒ each parallel edge weight is 1/2^{D-1} (the aperture-blind A1 average).
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let cell = LatticeCell::<2>::new([1, 1], 0b11);
    let idx = lattice.cells(2).position(|c| c == cell).unwrap();

    // A 45° normal so both axes carry a nonzero direction component.
    let s = 1.0 / 2.0_f64.sqrt();
    let fragment = CutFaceFragment::<2, f64>::new(1.0, [s, s], [0.0, 0.0], SourceGeometry::Plane);
    let mut reg = CutCellRegistry::<2, f64>::new();
    reg.insert(
        idx,
        CutCell::<2, f64>::cut(1.0, 0.5, [[1.0, 1.0], [1.0, 1.0]], vec![fragment]),
    );

    let rows = reg.cut_face_constraints(&lattice);
    let no_pen = rows
        .iter()
        .find(|r| r.kind() == CutConstraintKind::NoPenetration)
        .unwrap();
    // n̂ = (s, s): both axes appear, each with two edges of weight ½, scaled by the ±s direction.
    assert_eq!(no_pen.entries().len(), 4);
    for (_, w) in no_pen.entries() {
        assert!((w.abs() - s * 0.5).abs() < 1e-12, "weight |s·½|, got {w}");
    }
}

// -- 3D: a +z wall emits one no-penetration + two tangential rows -------------------------------

#[test]
fn three_d_axis_aligned_cut_emits_one_normal_two_tangential() {
    let lattice = LatticeComplex::<3, f64>::open([3, 3, 3]);
    let cell = LatticeCell::<3>::new([1, 1, 1], 0b111);
    let idx = lattice.cells(3).position(|c| c == cell).unwrap();

    let fragment = CutFaceFragment::<3, f64>::new(
        1.0,
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
        SourceGeometry::Plane,
    );
    let mut reg = CutCellRegistry::<3, f64>::new();
    reg.insert(
        idx,
        CutCell::<3, f64>::cut(
            1.0,
            0.5,
            [[1.0, 1.0], [1.0, 1.0], [0.0, 1.0]],
            vec![fragment],
        ),
    );

    let rows = reg.cut_face_constraints(&lattice);
    let n_pen = rows
        .iter()
        .filter(|r| r.kind() == CutConstraintKind::NoPenetration)
        .count();
    let n_tan = rows
        .iter()
        .filter(|r| r.kind() == CutConstraintKind::Tangential)
        .count();
    assert_eq!(n_pen, 1, "one no-penetration row");
    assert_eq!(n_tan, 2, "two tangential rows spanning the wall (D-1 = 2)");

    // The no-penetration row (n̂ = +z) reconstructs u_z from the cell's 4 z-edges.
    let no_pen = rows
        .iter()
        .find(|r| r.kind() == CutConstraintKind::NoPenetration)
        .unwrap();
    assert_eq!(no_pen.entries().len(), 4, "4 z-edges of the cube");
    for (_, w) in no_pen.entries() {
        assert!((w.abs() - 0.25).abs() < 1e-12, "uniform ¼ per z-edge");
    }
}

// -- laws over many wall orientations ------------------------------------------------------------

/// The registry holding one cut cell with the given fragments `(area, normal)`.
fn one_cut_cell<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    base: [usize; D],
    apertures: [[f64; 2]; D],
    walls: &[(f64, [f64; D])],
) -> CutCellRegistry<D, f64> {
    let id = lattice
        .cells(D)
        .position(|c| *c.position() == base)
        .expect("the cell is on the lattice");
    let fragments = walls
        .iter()
        .map(|&(area, n)| CutFaceFragment::new(area, n, [0.0; D], SourceGeometry::Plane))
        .collect();
    let mut reg = CutCellRegistry::new();
    reg.insert(id, CutCell::cut(1.0, 0.5, apertures, fragments));
    reg
}

/// The direction a row contracts the velocity with: the weights of the edges along one axis sum
/// to that axis' component, because each axis' reconstruction is an average.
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
    let reg = one_cut_cell(lattice, [1; D], [[0.25, 0.75]; D], &[(2.5, n)]);
    let rows = reg.cut_face_constraints(lattice);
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
fn edge_weights_are_the_normalised_products_of_the_adjacent_apertures() {
    let lattice = LatticeComplex::<3, f64>::open([4, 5, 4]);
    let apertures = [[0.2, 0.9], [0.5, 0.7], [0.0, 0.3]];
    let base = [1, 2, 1];
    for i in 0..3 {
        let mut n = [0.0; 3];
        n[i] = -1.0;
        let reg = one_cut_cell(&lattice, base, apertures, &[(1.0, n)]);
        let rows = reg.cut_face_constraints(&lattice);
        let (p, q) = ((i + 1) % 3, (i + 2) % 3);
        let total = (apertures[p][0] + apertures[p][1]) * (apertures[q][0] + apertures[q][1]);
        let mut expected: Vec<(usize, f64)> = Vec::new();
        for sp in 0..2 {
            for sq in 0..2 {
                let mut pos = base;
                pos[p] += sp;
                pos[q] += sq;
                let w = apertures[p][sp] * apertures[q][sq] / total;
                if w > 0.0 {
                    expected.push((edge_index(&lattice, i, pos), -w));
                }
            }
        }
        expected.sort_by_key(|(e, _)| *e);
        let mut got = rows[0].entries().to_vec();
        got.sort_by_key(|(e, _)| *e);
        assert_eq!(got.len(), expected.len(), "axis {i}");
        for ((e, w), (ee, ew)) in got.iter().zip(&expected) {
            assert_eq!(e, ee, "axis {i}");
            assert!(
                (w - ew).abs() < 1e-15,
                "axis {i}, edge {e}: {w} against {ew}"
            );
        }
    }
}

#[test]
fn a_cell_with_only_dry_faces_weights_its_edges_equally() {
    let lattice = LatticeComplex::<3, f64>::open([4, 5, 4]);
    let reg = one_cut_cell(&lattice, [1; 3], [[0.0; 2]; 3], &[(1.0, [0.0, 1.0, 0.0])]);
    let rows = reg.cut_face_constraints(&lattice);
    assert_eq!(rows[0].entries().len(), 4);
    assert!(rows[0].entries().iter().all(|&(_, w)| w == 0.25));
}

#[test]
fn a_cut_cell_on_the_periodic_seam_constrains_its_own_edges() {
    // The upper corner of the last cell along a periodic axis is the first vertex.
    let lattice = LatticeComplex::<2, f64>::new([4, 5], [true, true]);
    let base = [3, 4];
    let reg = one_cut_cell(&lattice, base, [[1.0; 2]; 2], &[(1.0, [0.6, 0.8])]);
    let rows = reg.cut_face_constraints(&lattice);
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
    let reg = one_cut_cell(&lattice, [1, 1], [[1.0; 2]; 2], &walls);
    let rows = reg.cut_face_constraints(&lattice);
    let n = row_direction(&lattice, &rows[0]);
    assert!((n[0] - 0.8).abs() < 1e-15 && (n[1] - 0.6).abs() < 1e-15);
    assert_eq!(rows[0].row_weight(), 3.5);
}

#[test]
fn a_cut_cell_without_a_wall_direction_emits_no_rows() {
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let rows = |walls: &[(f64, [f64; 2])]| {
        one_cut_cell(&lattice, [1, 1], [[1.0; 2]; 2], walls)
            .cut_face_constraints(&lattice)
            .len()
    };
    assert_eq!(rows(&[]), 0, "no wall");
    assert_eq!(rows(&[(0.0, [1.0, 0.0])]), 0, "a wall of zero area");
    assert_eq!(rows(&[(1.0, [1.0, 0.0])]), 2, "a wall");
}

#[test]
fn constraint_rows_follow_the_cell_order_when_it_is_deterministic() {
    let lattice = LatticeComplex::<2, f64>::square_open(6);
    let mut reg = CutCellRegistry::<2, f64>::new();
    for id in [17, 3, 24, 8, 11, 0, 20] {
        let wall =
            CutFaceFragment::new(1.0 + id as f64, [1.0, 0.0], [0.0; 2], SourceGeometry::Plane);
        reg.insert(id, CutCell::cut(1.0, 0.5, [[1.0; 2]; 2], vec![wall]));
    }
    let weights: Vec<f64> = reg
        .with_deterministic_order()
        .cut_face_constraints(&lattice)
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
    let rows = one_cut_cell(&lattice, [1, 1], [[1.0; 2]; 2], &walls).cut_face_constraints(&lattice);
    assert_eq!(rows.len(), 2);
    let normal = directions(&lattice, &rows, CutConstraintKind::NoPenetration);
    let tangent = directions(&lattice, &rows, CutConstraintKind::Tangential);
    assert_eq!((normal.len(), tangent.len()), (1, 1));
    assert!((dot(&normal[0], &[0.6, 0.8]).abs() - 1.0).abs() < 1e-14);
    assert!(dot(&tangent[0], &[0.6, 0.8]).abs() < 1e-14);
    assert_eq!(rows[0].row_weight(), 2.0);

    let space = LatticeComplex::<3, f64>::open([4, 5, 4]);
    let walls = [(1.0, [0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, -1.0])];
    let rows = one_cut_cell(&space, [1; 3], [[1.0; 2]; 3], &walls).cut_face_constraints(&space);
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
    let rows = reg.cut_face_constraints(&plane);
    check_full_no_slip(&plane, &rows);
    assert!((rows[0].row_weight() - 0.6 * std::f64::consts::PI).abs() < 1e-14);

    let space = LatticeComplex::<3, f64>::open([4, 4, 2]);
    let rod = Primitive::cylinder(2, [1.4, 1.5, 0.0], 0.3);
    let reg = CutCellRegistry::from_primitive(&space, &CubicalReggeGeometry::unit(), &rod).unwrap();
    check_full_no_slip(&space, &reg.cut_face_constraints(&space));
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
        let t = u(&one.cut_face_constraints(&lattice));
        assert_eq!(t.len(), count, "centre {cx}: {t:?}");
        assert!(t[0][0].abs() > 0.99, "the walls run along x: {t:?}");
    }
}
