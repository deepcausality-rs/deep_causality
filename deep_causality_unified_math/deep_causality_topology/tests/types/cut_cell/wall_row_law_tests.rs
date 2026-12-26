/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The wall rows of `CutCellRegistry::cut_face_constraints` against flows that vanish on the wall.
//!
//! A row reads the velocity at the wall, so the edge integrals of a flow that is at rest there give
//! zero. The rows are linear and first order, so for a planar wall this holds to rounding for the
//! linear shear `u = (n·x − d) a` with `a ⊥ n`, whatever the inclination, the offset, the spacing,
//! the scale and the scalar type. For a curved wall the error falls with the cell size.

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive, ToPrimitive, lift};
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, CutConstraintKind,
    CutFaceConstraint, LatticeCell, LatticeComplex, Primitive,
};
use std::collections::HashMap;
use std::fmt::Debug;

/// The spacing of a test grid.
#[derive(Clone, Copy, Debug)]
enum Spacing {
    Uniform,
    PerAxis,
    Graded,
}

const SPACINGS: [Spacing; 3] = [Spacing::Uniform, Spacing::PerAxis, Spacing::Graded];

impl Spacing {
    /// The length of the `i`-th cell along `axis`. Every sum of them is exact in `BFloat16`.
    fn side(self, axis: usize, i: usize) -> f64 {
        match self {
            Spacing::Uniform => 0.5,
            Spacing::PerAxis => [0.5, 1.25, 0.75][axis],
            Spacing::Graded => [[0.5, 0.75, 1.5], [1.0, 0.5, 0.25], [0.75, 0.5, 1.0]][axis][i],
        }
    }

    fn metric<const D: usize, R: RealField + FromPrimitive>(
        self,
        lattice: &LatticeComplex<D, R>,
        scale: f64,
    ) -> CubicalReggeGeometry<D, R> {
        let length = |axis, i| lift::<R>(scale * self.side(axis, i));
        match self {
            Spacing::Uniform => CubicalReggeGeometry::uniform(length(0, 0)),
            Spacing::PerAxis => {
                CubicalReggeGeometry::per_axis(core::array::from_fn(|a| length(a, 0)))
            }
            Spacing::Graded => CubicalReggeGeometry::from_edge_lengths(
                lattice
                    .iter_cells(1)
                    .map(|c| {
                        let axis = c.orientation().trailing_zeros() as usize;
                        length(axis, c.position()[axis])
                    })
                    .collect(),
            ),
        }
    }

    /// The lower corner and the sides of the cell at `base`.
    fn cell<const D: usize>(self, base: [usize; D], scale: f64) -> ([f64; D], [f64; D]) {
        (
            core::array::from_fn(|a| scale * (0..base[a]).map(|i| self.side(a, i)).sum::<f64>()),
            core::array::from_fn(|a| scale * self.side(a, base[a])),
        )
    }
}

/// The scalar the flows are evaluated in, so that the error seen is the error of the rows.
type Wide = Float106;

fn wide(x: f64) -> Wide {
    lift(x)
}

fn dot<const D: usize, T: RealField>(a: &[T; D], b: &[T; D]) -> T {
    a.iter().zip(b).fold(T::zero(), |s, (&x, &y)| s + x * y)
}

/// The integrals of a linear velocity over the edges of the cell with lower corner `lo` and the
/// given sides, by edge index: the value at the midpoint times the length. An edge beyond the seam
/// of a periodic axis is evaluated beside its cell and stored under its wrapped index.
fn cell_edge_integrals<const D: usize, R: RealField>(
    lattice: &LatticeComplex<D, R>,
    base: [usize; D],
    (lo, sides): ([f64; D], [f64; D]),
    velocity: impl Fn([Wide; D]) -> [Wide; D],
) -> HashMap<usize, Wide> {
    let mut integrals = HashMap::new();
    for axis in 0..D {
        for corner in (0..1usize << D).filter(|c| c >> axis & 1 == 0) {
            let side = |a: usize| corner >> a & 1;
            let position = core::array::from_fn(|a| {
                let p = base[a] + side(a);
                if lattice.periodic()[a] {
                    p % lattice.shape()[a]
                } else {
                    p
                }
            });
            let midpoint = core::array::from_fn(|a| {
                wide(lo[a]) + wide(sides[a] * if a == axis { 0.5 } else { side(a) as f64 })
            });
            integrals.insert(
                lattice
                    .iter_cells(1)
                    .position(|e| e == LatticeCell::new(position, 1 << axis))
                    .expect("the edge is on the lattice"),
                velocity(midpoint)[axis] * wide(sides[axis]),
            );
        }
    }
    integrals
}

/// `Σ wₑ uₑ` of a row. Every edge of the row is in `integrals`.
fn evaluate<R: RealField>(
    row: &CutFaceConstraint<R>,
    widen: fn(R) -> Wide,
    integrals: &HashMap<usize, Wide>,
) -> f64 {
    row.entries()
        .iter()
        .fold(wide(0.0), |sum, (e, w)| sum + widen(*w) * integrals[e])
        .to_f64()
}

/// Checks the rows of the wall `n·x = n·through` in every cell it cuts and returns their number.
/// `through` is in units of `scale`.
fn check_wall<const D: usize, R>(
    lattice: &LatticeComplex<D, R>,
    widen: fn(R) -> Wide,
    spacing: Spacing,
    scale: f64,
    normal: [f64; D],
    through: [f64; D],
) -> usize
where
    R: RealField + FromPrimitive + ToPrimitive + Debug,
{
    let epsilon = R::epsilon().to_f64().unwrap();
    let length = dot(&normal, &normal).sqrt();
    let normal = normal.map(|c| lift::<R>(c / length));
    // The wall as the scalar type holds it.
    let n = normal.map(widen);
    let offset = lift::<R>(scale * dot(&n, &through.map(wide)).to_f64());
    let d = widen(offset);

    let geom = spacing.metric(lattice, scale);
    let registry =
        CutCellRegistry::from_primitive(lattice, &geom, &Primitive::halfspace(normal, offset))
            .unwrap();
    let positions: Vec<[usize; D]> = lattice.iter_cells(D).map(|c| *c.position()).collect();
    let mut checked = 0;
    for (&id, cut) in registry.iter().filter(|(_, c)| c.class().is_cut()) {
        let mut one = CutCellRegistry::new();
        one.insert(id, cut.clone());
        let rows = one.cut_face_constraints(&geom, lattice).unwrap();
        assert_eq!(rows.len(), D, "{normal:?} in {:?}", positions[id]);
        let cell = spacing.cell(positions[id], scale);
        let shortest = cell.1.iter().fold(f64::INFINITY, |m, &h| m.min(h));
        let extent = scale * 6.0;
        for k in 0..D {
            // The shear along the projection of the `k`-th axis onto the wall.
            let a: [Wide; D] = core::array::from_fn(|i| {
                wide(f64::from(u8::from(i == k))) - n[i] * n[k] / dot(&n, &n)
            });
            let shear = |x: [Wide; D]| a.map(|c| c * (dot(&n, &x) - d));
            let integrals = cell_edge_integrals(lattice, positions[id], cell, shear);
            for row in &rows {
                let slip = evaluate(row, widen, &integrals);
                assert!(
                    slip.abs() <= 8.0 * epsilon * extent * shortest,
                    "{spacing:?} scale {scale:e} normal {normal:?} cell {:?}: a slip of {:e} \
                     sides for the {:?} row",
                    positions[id],
                    slip / (shortest * shortest),
                    row.kind(),
                );
                checked += 1;
            }
        }
        // A constant velocity along an axis is read with the weight of that axis' direction.
        for i in 0..D {
            let constant = |_| core::array::from_fn(|j| wide(f64::from(u8::from(j == i))));
            let integrals = cell_edge_integrals(lattice, positions[id], cell, constant);
            let squares: f64 = rows
                .iter()
                .map(|r| (evaluate(r, widen, &integrals) / shortest).powi(2))
                .sum();
            assert!(
                (squares - 1.0).abs() < 16.0 * epsilon.max(f64::EPSILON),
                "axis {i}: {squares}"
            );
        }
    }
    checked
}

/// Walls of every inclination through several points of the grid, at each scale.
fn check_walls<R>(widen: fn(R) -> Wide, scales: &[f64])
where
    R: RealField + FromPrimitive + ToPrimitive + Debug,
{
    let plane = LatticeComplex::<2, R>::new([4, 4], [false, false]);
    let space = LatticeComplex::<3, R>::new([4, 4, 4], [false, false, false]);
    let mut checked = 0;
    for &scale in scales {
        for spacing in SPACINGS {
            for step in 0..32 {
                let (sin, cos) = (std::f64::consts::PI * step as f64 / 16.0).sin_cos();
                for through in [[0.6, 0.7], [0.3, 1.1], [0.875, 0.375]] {
                    checked += check_wall(&plane, widen, spacing, scale, [cos, sin], through);
                }
            }
            for normal in [
                [1.0, 0.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 0.6, 0.8],
                [1.0, 1.0, 1.0],
                [-2.0, 1.0, 0.5],
                [0.3, -1.0, 2.0],
                [1.0, 1e-3, -1e-2],
            ] {
                for through in [[0.6, 0.7, 0.55], [0.3, 1.1, 0.85]] {
                    checked += check_wall(&space, widen, spacing, scale, normal, through);
                }
            }
        }
    }
    assert!(checked > 1000 * scales.len(), "{checked} checks");
}

#[test]
fn a_wall_holds_a_linear_shear_at_rest_f64() {
    check_walls::<f64>(wide, &[1.0, 2f64.powi(-300), 2f64.powi(300)]);
}

#[test]
fn a_wall_holds_a_linear_shear_at_rest_float106() {
    check_walls::<Float106>(|x| x, &[1.0, 2f64.powi(-200), 2f64.powi(200)]);
}

#[test]
fn a_wall_holds_a_linear_shear_at_rest_f32() {
    check_walls::<f32>(
        |x| wide(f64::from(x)),
        &[1.0, 2f64.powi(-36), 2f64.powi(36)],
    );
}

#[test]
fn a_wall_holds_a_linear_shear_at_rest_bfloat16() {
    check_walls::<BFloat16>(|x| wide(x.to_f64()), &[1.0, 2f64.powi(-36), 2f64.powi(36)]);
}

#[test]
fn a_wall_at_the_seam_reads_the_edges_across_it() {
    let lattice = LatticeComplex::<2, f64>::new([3, 3], [true, true]);
    for spacing in SPACINGS {
        let (lo, sides) = spacing.cell([2, 2], 1.0);
        let through = [lo[0] + 0.3 * sides[0], lo[1] + 0.8 * sides[1]];
        for normal in [[1.0, 0.0], [0.0, 1.0], [0.6, 0.8], [-0.8, 0.6]] {
            assert!(check_wall(&lattice, wide, spacing, 1.0, normal, through) > 0);
        }
    }
}

/// The largest slip that the tangential rows of a unit disk see in the flow `(r − 1)` around it,
/// as a distance from the wall in units of the cell size.
fn slip_around_a_disk(cells_per_radius: usize) -> f64 {
    let h = 1.0 / cells_per_radius as f64;
    let lattice = LatticeComplex::<2, f64>::square_open(4 * cells_per_radius);
    let geom = CubicalReggeGeometry::uniform(h);
    let centre = [1.713, 1.587];
    let disk = Primitive::ball(centre, 1.0);
    let registry = CutCellRegistry::from_primitive(&lattice, &geom, &disk).unwrap();
    let integrals: Vec<f64> = lattice
        .iter_cells(1)
        .map(|edge| {
            let axis = edge.orientation().trailing_zeros() as usize;
            let mut x: [f64; 2] =
                core::array::from_fn(|a| h * edge.position()[a] as f64 - centre[a]);
            x[axis] += 0.5 * h;
            let r = dot(&x, &x).sqrt();
            h * (r - 1.0) / r * [-x[1], x[0]][axis]
        })
        .collect();
    registry
        .cut_face_constraints(&geom, &lattice)
        .unwrap()
        .iter()
        .filter(|r| r.kind() == CutConstraintKind::Tangential)
        .map(|r| {
            let slip: f64 = r.entries().iter().map(|&(e, w)| w * integrals[e]).sum();
            (slip / (h * h)).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_wall_of_a_disk_is_second_order_in_the_cell_size() {
    let slip = [8, 16, 32, 64].map(slip_around_a_disk);
    for (value, cells_per_radius) in slip.iter().zip([8.0, 16.0, 32.0, 64.0]) {
        assert!(value * cells_per_radius < 0.35, "slip {slip:?}");
    }
}

/// The coordinates of a grid far from its origin are rounded, and so is a centroid near the side of
/// its cell: here it lies up to a quarter of a side outside.
#[test]
fn a_centroid_rounded_far_from_the_origin_is_accepted() {
    let lattice = LatticeComplex::<2, BFloat16>::square_open(60);
    let geom = CubicalReggeGeometry::unit();
    let mut outside = 0;
    for step in 0..8 {
        let step = step as f64;
        for radius in [3.0, 8.0, 20.0] {
            let centre = [58.0 - radius - 0.37 * step, 30.0 + 0.13 * step];
            let disk = Primitive::ball(centre.map(lift), lift(radius));
            let registry = CutCellRegistry::from_primitive(&lattice, &geom, &disk).unwrap();
            let rows = registry.cut_face_constraints(&geom, &lattice).unwrap();
            assert!(!rows.is_empty());
            let positions: Vec<_> = lattice.iter_cells(2).map(|c| *c.position()).collect();
            for (&id, cut) in registry.iter() {
                for wall in cut.fragments() {
                    let far = |a: usize| {
                        let t = wall.centroid()[a].to_f64() - positions[id][a] as f64;
                        !(-0.1..=1.1).contains(&t)
                    };
                    outside += usize::from(far(0) || far(1));
                }
            }
        }
    }
    assert!(outside > 0, "no centroid is rounded out of its cell");
}

#[test]
fn clipped_cells_are_shared_between_equal_grids() {
    // The same cut cell in a uniform and in an equal graded metric gives the same rows.
    let lattice = LatticeComplex::<2, f64>::square_open(4);
    let cut = CutCell::from_box(&Primitive::halfspace([0.6, 0.8], 1.9), [1.0; 2], [2.0; 2]);
    let id = lattice
        .iter_cells(2)
        .position(|c| *c.position() == [1, 1])
        .unwrap();
    let mut registry = CutCellRegistry::new();
    registry.insert(id, cut.unwrap());
    let graded = CubicalReggeGeometry::from_edge_lengths(vec![1.0; lattice.num_cells(1)]);
    assert_eq!(
        registry.cut_face_constraints(&graded, &lattice).unwrap(),
        registry
            .cut_face_constraints(&CubicalReggeGeometry::unit(), &lattice)
            .unwrap()
    );
}
