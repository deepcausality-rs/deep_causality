/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws every clipped cell obeys, whatever its shape and position: the discrete divergence
//! theorem, complement symmetry, additivity under subdivision, and closed-form measures of
//! simplices, prisms, circular segments and whole disks. All boxes have unequal sides and none
//! sits at the origin.

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_topology::{
    CellClass, CubicalReggeGeometry, CutCell, CutCellRegistry, LatticeComplex, Primitive,
    SourceGeometry, TopologyErrorEnum,
};
use std::f64::consts::PI;

fn assert_close(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: got {got}, want {want}");
}

fn clip<const D: usize>(prim: &Primitive<D, f64>, lo: [f64; D], hi: [f64; D]) -> CutCell<D, f64> {
    CutCell::from_box(prim, lo, hi).expect("a supported primitive clips every box")
}

/// The full area of the face perpendicular to `axis`.
fn face_area<const D: usize>(lo: &[f64; D], hi: &[f64; D], axis: usize) -> f64 {
    (0..D)
        .filter(|&b| b != axis)
        .map(|b| hi[b] - lo[b])
        .product()
}

/// `∮ n dS` over the immersed surface, from the apertures alone: a constant field has no flux
/// out of the fluid region, so the wetted areas of opposite faces differ by the wall's component.
fn wall_vector<const D: usize>(cell: &CutCell<D, f64>, lo: &[f64; D], hi: &[f64; D]) -> [f64; D] {
    core::array::from_fn(|a| {
        (cell.apertures()[a][1] - cell.apertures()[a][0]) * face_area(lo, hi, a)
    })
}

/// `∮ x·n dS` over the cell's wetted faces, with `x` measured from `origin`.
fn face_support<const D: usize>(
    cell: &CutCell<D, f64>,
    lo: &[f64; D],
    hi: &[f64; D],
    origin: &[f64; D],
) -> f64 {
    (0..D)
        .map(|a| {
            let [low, high] = cell.apertures()[a];
            face_area(lo, hi, a) * ((hi[a] - origin[a]) * high - (lo[a] - origin[a]) * low)
        })
        .sum()
}

// -- half-space ------------------------------------------------------------------------------

/// Checks both forms of the divergence theorem, that the centroid lies on the plane and in the
/// cell, and that exchanging solid and fluid complements every measure.
fn check_halfspace_laws<const D: usize>(
    normal: [f64; D],
    offset: f64,
    lo: [f64; D],
    hi: [f64; D],
) -> CellClass {
    let prim = Primitive::<D, f64>::halfspace(normal, offset);
    let Primitive::Halfspace { normal: n, offset } = prim.clone() else {
        panic!("halfspace builds a Halfspace");
    };
    let cell = clip(&prim, lo, hi);
    let what = format!("n = {n:?}, offset = {offset}");
    let full: f64 = (0..D).map(|a| hi[a] - lo[a]).product();
    assert_close(cell.full_volume(), full, 1e-14 * full, &what);

    let flipped = clip(
        &Primitive::<D, f64>::halfspace(n.map(|c| -c), -offset),
        lo,
        hi,
    );
    assert_close(
        cell.fluid_volume() + flipped.fluid_volume(),
        full,
        1e-13 * full,
        &format!("fluid + solid, {what}"),
    );
    if !cell.class().is_cut() {
        return cell.class();
    }

    let [f] = cell.fragments() else {
        panic!("one fragment expected, {what}");
    };
    assert_eq!(f.source(), SourceGeometry::Plane);
    assert_eq!(f.outward_normal(), &n);

    let wall = wall_vector(&cell, &lo, &hi);
    for a in 0..D {
        let scale = face_area(&lo, &hi, a);
        assert_close(
            wall[a],
            f.area() * n[a],
            1e-12 * scale,
            &format!("wall vector component {a}, {what}"),
        );
        for side in 0..2 {
            assert_close(
                cell.apertures()[a][side] + flipped.apertures()[a][side],
                1.0,
                1e-13,
                &format!("complementary apertures, {what}"),
            );
        }
        let c = f.centroid()[a];
        let slack = 1e-13 * (hi[a] - lo[a]);
        assert!(
            c >= lo[a] - slack && c <= hi[a] + slack,
            "centroid {c} outside the cell along {a}, {what}"
        );
        assert_close(
            c,
            flipped.fragments()[0].centroid()[a],
            1e-11 * (hi[a] - lo[a]),
            &format!("the two sides share a centroid, {what}"),
        );
    }

    let on_plane: f64 = (0..D).map(|a| n[a] * f.centroid()[a]).sum();
    assert_close(on_plane, offset, 1e-13, &format!("n·centroid, {what}"));

    let support = face_support(&cell, &lo, &hi, &[0.0; D]) - offset * f.area();
    assert_close(
        support,
        D as f64 * cell.fluid_volume(),
        1e-12 * full,
        &format!("volume from the divergence theorem, {what}"),
    );
    CellClass::Cut
}

#[test]
fn halfspace_cuts_satisfy_the_divergence_theorem_and_complement_symmetry() {
    let components = [-0.7, 0.0, 1e-9, 0.4, 1.0];
    let fractions = [0.03, 0.2, 0.45, 0.8, 0.97];
    let mut cuts = 0;

    // The plane passes through the point at `s` of the cell's diagonal, so it always cuts.
    let (lo2, hi2) = ([-0.4, 1.1], [0.3, 3.1]);
    let (lo3, hi3) = ([-0.4, 1.1, 0.2], [0.3, 3.1, 0.7]);
    for nx in components {
        for ny in components {
            for s in fractions {
                if nx != 0.0 || ny != 0.0 {
                    let offset = nx * (lo2[0] + s * 0.7) + ny * (lo2[1] + s * 2.0);
                    assert!(check_halfspace_laws([nx, ny], offset, lo2, hi2).is_cut());
                    cuts += 1;
                }
                for nz in [-0.6, 0.0, 0.9] {
                    if nx == 0.0 && ny == 0.0 && nz == 0.0 {
                        continue;
                    }
                    let offset =
                        nx * (lo3[0] + s * 0.7) + ny * (lo3[1] + s * 2.0) + nz * (lo3[2] + s * 0.5);
                    assert!(check_halfspace_laws([nx, ny, nz], offset, lo3, hi3).is_cut());
                    cuts += 1;
                }
            }
        }
    }
    assert_eq!(cuts, 24 * 5 + 74 * 5);

    // Four dimensions: a spacetime cell.
    let (lo4, hi4) = ([-0.4, 1.1, 0.2, 2.0], [0.3, 3.1, 0.7, 2.9]);
    for s in fractions {
        let n = [0.3, -0.5, 0.7, 0.2];
        let offset = (0..4)
            .map(|a| n[a] * (lo4[a] + s * (hi4[a] - lo4[a])))
            .sum();
        assert!(check_halfspace_laws(n, offset, lo4, hi4).is_cut());
    }
    // One dimension: a cut interval.
    assert!(check_halfspace_laws([1.0], 0.6, [0.5], [2.5]).is_cut());
}

#[test]
fn a_plane_cutting_off_a_corner_leaves_the_simplex_measures() {
    // The plane meets the three edges at a corner after `a`, `b`, `c`. The simplex it cuts off
    // has volume `abc/6`, the triangle has area `½·√(a²b² + b²c² + c²a²)`, and its centroid is a
    // third of the way along each edge.
    let (lo, hi) = ([-0.4, 1.1, 0.2], [0.3, 3.1, 0.7]);
    let e = [0.5, 0.9, 0.3];
    for corner in 0..8usize {
        let at = |a: usize| (corner >> a) & 1 == 1;
        let vertex: [f64; 3] = core::array::from_fn(|a| if at(a) { hi[a] } else { lo[a] });
        let step: [f64; 3] = core::array::from_fn(|a| if at(a) { -e[a] } else { e[a] });
        let n: [f64; 3] = core::array::from_fn(|a| 1.0 / step[a]);
        let offset = 1.0 + (0..3).map(|a| n[a] * vertex[a]).sum::<f64>();
        let cell = clip(&Primitive::<3, f64>::halfspace(n, offset), lo, hi);

        let solid = cell.full_volume() - cell.fluid_volume();
        assert_close(solid, e[0] * e[1] * e[2] / 6.0, 1e-13, "simplex volume");
        let f = &cell.fragments()[0];
        let area =
            0.5 * ((e[0] * e[1]).powi(2) + (e[1] * e[2]).powi(2) + (e[2] * e[0]).powi(2)).sqrt();
        assert_close(f.area(), area, 1e-13, "triangle area");
        for a in 0..3 {
            assert_close(
                f.centroid()[a],
                vertex[a] + step[a] / 3.0,
                1e-13,
                "triangle centroid",
            );
            // The face through the corner loses a right triangle, the opposite face nothing.
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let dry = 0.5 * e[b] * e[c] / face_area(&lo, &hi, a);
            let near = usize::from(at(a));
            assert_close(cell.apertures()[a][near], 1.0 - dry, 1e-13, "near face");
            assert_close(cell.apertures()[a][1 - near], 1.0, 1e-13, "far face");
        }
    }
}

#[test]
fn the_central_section_of_a_cube_is_a_regular_hexagon() {
    // `x + y + z = 3/2` meets the unit cube in a regular hexagon of side `√2/2`, area `3√3/4`.
    let cell = clip(
        &Primitive::<3, f64>::halfspace([1.0; 3], 1.5 + 6.0),
        [1.0, 2.0, 3.0],
        [2.0, 3.0, 4.0],
    );
    assert_close(cell.fluid_volume(), 0.5, 1e-14, "half the cube");
    let f = &cell.fragments()[0];
    assert_close(f.area(), 0.75 * 3f64.sqrt(), 1e-14, "hexagon area");
    for (a, c) in [1.5, 2.5, 3.5].into_iter().enumerate() {
        assert_close(f.centroid()[a], c, 1e-14, "hexagon centroid");
    }
}

#[test]
fn a_nearly_axis_aligned_plane_clips_the_trapezoid_it_leaves() {
    // The line `y = 0.4 + s·x` over a `w × 1` cell leaves a trapezoid of area `w(0.4 + s·w/2)`
    // below it, and a wall of length `w·√(1 + s²)` with its midpoint at `x = w/2`. `s` reaches
    // the size of the rounding of `cos(π/2)`.
    let w = 0.7;
    for s in [0.3, 1e-3, 1e-6, 1e-9, 1e-12, 1e-15, 6e-17, 1e-30] {
        for sign in [1.0, -1.0] {
            let slope = sign * s;
            let prim = Primitive::<2, f64>::halfspace([-slope, 1.0], 0.4);
            let cell = clip(&prim, [0.0, 0.0], [w, 1.0]);
            let what = format!("slope {slope}");
            let solid = w * (0.4 + slope * w / 2.0);
            assert_close(w - cell.fluid_volume(), solid, 1e-14, &what);
            let f = &cell.fragments()[0];
            assert_close(f.area(), w * (1.0 + slope * slope).sqrt(), 1e-14, &what);
            assert_close(f.centroid()[0], w / 2.0, 1e-14, &what);
            assert_close(f.centroid()[1], 0.4 + slope * w / 2.0, 1e-14, &what);
            assert_close(cell.apertures()[0][0], 0.6, 1e-14, &what);
            assert_close(cell.apertures()[0][1], 0.6 - slope * w, 1e-14, &what);
        }
    }
}

#[test]
fn a_plane_nearly_parallel_to_two_axes_halves_a_box() {
    let prim = Primitive::<3, f64>::halfspace([1e-10, 1.0, -1e-10], 2.1);
    let cell = clip(&prim, [-0.5, 1.1, -0.25], [0.5, 3.1, 0.25]);
    assert_close(cell.volume_fraction(), 0.5, 1e-14, "fluid fraction");
    assert_close(cell.fragments()[0].area(), 0.5, 1e-14, "wall area");
}

#[test]
fn subdividing_a_cell_preserves_every_measure() {
    let (lo, hi) = ([-0.4, 1.1, 0.2], [0.3, 3.1, 0.7]);
    let prim = Primitive::<3, f64>::halfspace([0.8, -0.45, 1.3], -0.1);
    let whole = clip(&prim, lo, hi);
    let wall = &whole.fragments()[0];
    for axis in 0..3 {
        let split = lo[axis] + 0.37 * (hi[axis] - lo[axis]);
        let (mut mid_hi, mut mid_lo) = (hi, lo);
        mid_hi[axis] = split;
        mid_lo[axis] = split;
        let parts = [clip(&prim, lo, mid_hi), clip(&prim, mid_lo, hi)];
        assert_close(
            parts.iter().map(CutCell::fluid_volume).sum(),
            whole.fluid_volume(),
            1e-13,
            "volume",
        );
        let walls = || parts.iter().flat_map(|p| p.fragments());
        assert_close(walls().map(|f| f.area()).sum(), wall.area(), 1e-13, "area");
        for a in 0..3 {
            assert_close(
                walls().map(|f| f.area() * f.centroid()[a]).sum(),
                wall.area() * wall.centroid()[a],
                1e-13,
                "first moment",
            );
        }
    }
}

#[test]
fn a_plane_on_a_cell_face_cuts_nothing() {
    let (lo, hi) = ([0.25, -1.0], [0.75, 2.0]);
    let class = |n, offset| clip(&Primitive::<2, f64>::halfspace(n, offset), lo, hi).class();
    assert_eq!(class([1.0, 0.0], 0.25), CellClass::Fluid);
    assert_eq!(class([1.0, 0.0], 0.75), CellClass::Solid);
    assert_eq!(class([-1.0, 0.0], -0.75), CellClass::Fluid);
    assert_eq!(class([-1.0, 0.0], -0.25), CellClass::Solid);
    // Touching a single corner.
    assert_eq!(class([1.0, 1.0], -0.75), CellClass::Fluid);
    assert_eq!(class([1.0, 1.0], 2.75), CellClass::Solid);
}

#[test]
fn slivers_below_the_volume_tolerance_are_not_cut_cells() {
    // The tolerance is `1e-12` of the cell volume, here on a cell of volume 8.
    let class = |offset| {
        clip(
            &Primitive::<2, f64>::halfspace([1.0, 0.0], offset),
            [0.0, 0.0],
            [2.0, 4.0],
        )
        .class()
    };
    assert_eq!(class(2.0 * 0.5e-12), CellClass::Fluid);
    assert_eq!(class(2.0 * 2e-12), CellClass::Cut);
    assert_eq!(class(2.0 * (1.0 - 0.5e-12)), CellClass::Solid);
    assert_eq!(class(2.0 * (1.0 - 2e-12)), CellClass::Cut);
}

#[test]
fn a_cut_cell_of_any_size_and_shape_records_its_wall() {
    // A wall across a cell is as large as the cell's smallest cross-section at least, so the
    // surface tolerance has to follow the cell down in every direction.
    let s = 1e-13;
    let cube = clip(
        &Primitive::<3, f64>::halfspace([0.0, 1.0, 0.0], 0.5 * s),
        [0.0; 3],
        [s; 3],
    );
    assert_close(cube.fragments()[0].area(), s * s, 1e-12 * s * s, "cube");
    for thin in 0..2 {
        let mut hi = [0.5; 2];
        hi[thin] = s;
        let mut n = [0.0; 2];
        n[1 - thin] = 1.0;
        let cell = clip(&Primitive::<2, f64>::halfspace(n, 0.25), [0.0; 2], hi);
        assert_close(cell.fragments()[0].area(), s, 1e-12 * s, "thin cell");
    }
    // A corner of side `e` cut off a unit cell: the solid fraction `e²/2` just passes the volume
    // tolerance, with a wall of `√2·e`.
    let e = 2e-6;
    let corner = clip(
        &Primitive::<2, f64>::halfspace([1.0, 1.0], e),
        [0.0; 2],
        [1.0; 2],
    );
    let wall = corner.fragments()[0].area();
    assert_close(wall, 2f64.sqrt() * e, 1e-18, "corner wall");
}

// -- the constructor -------------------------------------------------------------------------

#[test]
fn halfspace_normalises_the_normal_at_every_magnitude() {
    for scale in [1e-200, 1e-3, 1.0, 7.0, 1e200] {
        let prim = Primitive::<2, f64>::halfspace([3.0 * scale, -4.0 * scale], 10.0 * scale);
        let Primitive::Halfspace { normal, offset } = prim else {
            panic!("halfspace builds a Halfspace");
        };
        assert_close(normal[0], 0.6, 1e-15, "x component");
        assert_close(normal[1], -0.8, 1e-15, "y component");
        assert_close(offset, 2.0, 1e-15, "offset");
    }
    assert_eq!(
        Primitive::<2, f64>::halfspace([0.0, 0.0], 3.0),
        Primitive::Halfspace {
            normal: [0.0, 0.0],
            offset: 3.0
        }
    );
}

#[test]
fn halfspace_keeps_an_offset_near_the_scalar_limit() {
    // `offset / 0.9` overflows, `offset / |normal|` does not.
    let raw = 0.95 * f64::MAX;
    let Primitive::Halfspace { normal, offset } = Primitive::<2, f64>::halfspace([0.9, 0.9], raw)
    else {
        panic!("halfspace builds a Halfspace");
    };
    let half = 0.5f64.sqrt();
    assert_close(normal[0], half, 1e-15, "x component");
    assert!(
        (offset / (raw / 0.9f64.hypot(0.9)) - 1.0).abs() < 1e-15,
        "{offset}"
    );
}

/// The class of the cell `[0, 1] × [0, 2]` with the solid `{ x ≤ width }`.
fn class_at_width<R: RealField + FromPrimitive>(width: R) -> CellClass {
    let two = R::one() + R::one();
    let plane = Primitive::<2, R>::halfspace([R::one(), R::zero()], width);
    CutCell::from_box(&plane, [R::zero(); 2], [R::one(), two])
        .expect("a half-space clips every box")
        .class()
}

fn check_tolerance_follows_the_scalar<R: RealField + FromPrimitive>() {
    let lift = |v: f64| R::from_f64(v).expect("a small constant lifts");
    let eps = R::epsilon();
    // A sliver of one rounding error is no cut, and one of the square root of it is.
    assert_eq!(class_at_width(eps), CellClass::Fluid);
    assert_eq!(class_at_width(R::one() - eps), CellClass::Solid);
    assert_eq!(class_at_width(eps.sqrt()), CellClass::Cut);
    assert_eq!(class_at_width(R::one() - eps.sqrt()), CellClass::Cut);
    assert_eq!(class_at_width(lift(0.5)), CellClass::Cut);
}

#[test]
fn the_smallest_cut_follows_the_precision_of_the_scalar() {
    check_tolerance_follows_the_scalar::<BFloat16>();
    check_tolerance_follows_the_scalar::<f32>();
    check_tolerance_follows_the_scalar::<f64>();
    check_tolerance_follows_the_scalar::<Float106>();
    // At `f64` the bound is a relative volume of `1e-12`.
    assert_eq!(class_at_width(1.0e-12), CellClass::Fluid);
    assert_eq!(class_at_width(1.0e-12 * (1.0 + 1e-9)), CellClass::Cut);
}

#[test]
fn a_zero_normal_makes_the_cell_solid_or_fluid_by_the_sign_of_the_offset() {
    let class = |offset| {
        clip(
            &Primitive::<2, f64>::halfspace([0.0, 0.0], offset),
            [0.0; 2],
            [1.0, 2.0],
        )
        .class()
    };
    assert_eq!(class(0.0), CellClass::Solid);
    assert_eq!(class(1.0), CellClass::Solid);
    assert_eq!(class(-1.0), CellClass::Fluid);
}

#[test]
fn each_primitive_names_its_source() {
    let plane = Primitive::<3, f64>::halfspace([0.0, 0.0, 1.0], 0.0);
    assert_eq!(plane.source(), SourceGeometry::Plane);
    let cylinder = Primitive::<3, f64>::cylinder(1, [0.0; 3], 1.0);
    assert_eq!(cylinder.source(), SourceGeometry::Cylinder);
    let ball = Primitive::<3, f64>::ball([0.0; 3], 1.0);
    assert_eq!(ball.source(), SourceGeometry::Sphere);
}

#[test]
fn class_predicates_name_exactly_one_class() {
    let flags = |c: CellClass| [c.is_fluid(), c.is_cut(), c.is_solid()];
    assert_eq!(flags(CellClass::Fluid), [true, false, false]);
    assert_eq!(flags(CellClass::Cut), [false, true, false]);
    assert_eq!(flags(CellClass::Solid), [false, false, true]);
}

// -- disk ------------------------------------------------------------------------------------

/// Checks a cell cut by a single arc against the divergence theorem. Returns the arc length.
fn check_arc_laws(cell: &CutCell<2, f64>, lo: [f64; 2], hi: [f64; 2], c: [f64; 2], r: f64) -> f64 {
    let [f] = cell.fragments() else {
        panic!("one fragment expected in {lo:?}..{hi:?}");
    };
    let full = cell.full_volume();
    let diag = (hi[0] - lo[0]).hypot(hi[1] - lo[1]);
    // Differences of coordinates carry the rounding of the radius.
    let tol = 1e-13 * (r + diag);

    // The wall vector is the chord turned by a right angle: `2r·sin(arc / 2r)` along the normal.
    let wall = wall_vector(cell, &lo, &hi);
    let chord = 2.0 * r * (f.area() / (2.0 * r)).sin();
    for a in 0..2 {
        assert_close(
            wall[a],
            chord * f.outward_normal()[a],
            tol,
            &format!("wall vector in {lo:?}..{hi:?}"),
        );
        assert_close(
            f.centroid()[a],
            c[a] + r * f.outward_normal()[a],
            tol,
            "the anchor lies on the circle",
        );
        assert!(f.centroid()[a] >= lo[a] - tol && f.centroid()[a] <= hi[a] + tol);
    }
    // `2V = ∮ x·n` with `x` measured from the disk centre, where `x·n = −r` on the arc. The chord
    // ends carry a rounding of `r·ε`, which the sum multiplies by coordinates of size `r`.
    let support = face_support(cell, &lo, &hi, &c) - r * f.area();
    assert_close(
        support,
        2.0 * cell.fluid_volume(),
        1e-13 * full + 16.0 * f64::EPSILON * r * r,
        &format!("area from the divergence theorem in {lo:?}..{hi:?}"),
    );
    f.area()
}

#[test]
fn disk_cuts_satisfy_the_divergence_theorem_and_sum_to_the_whole_disk() {
    // An off-centre disk on an anisotropic grid. No cell sees more than one arc.
    let (c, r) = ([2.13, 1.71], 1.37);
    let (dx, dy) = (0.31, 0.23);
    let disk = Primitive::<2, f64>::ball(c, r);
    let (mut solid, mut arc, mut cuts, mut solids) = (0.0, 0.0, 0, 0);
    for i in 0..13 {
        for j in 0..15 {
            let lo = [i as f64 * dx, j as f64 * dy];
            let hi = [(i + 1) as f64 * dx, (j + 1) as f64 * dy];
            let cell = clip(&disk, lo, hi);
            solid += cell.full_volume() - cell.fluid_volume();
            match cell.class() {
                CellClass::Cut => {
                    arc += check_arc_laws(&cell, lo, hi, c, r);
                    cuts += 1;
                }
                CellClass::Solid => solids += 1,
                CellClass::Fluid => {}
            }
        }
    }
    assert_close(solid, PI * r * r, 1e-12, "disk area");
    assert_close(arc, 2.0 * PI * r, 1e-12, "circumference");
    assert!(cuts > 20 && solids > 20, "{cuts} cut, {solids} solid");
}

#[test]
fn a_circular_segment_has_its_closed_form_measures() {
    // The part of the disk beyond `x = d`: area `r²·acos(d/r) − d·√(r² − d²)`, arc
    // `2r·acos(d/r)`, and a chord of `2√(r² − d²)` on the face.
    let (r, d) = (1.5f64, 0.9f64);
    let c = [0.3, -0.2];
    let half_angle = (d / r).acos();
    let half_chord = (r * r - d * d).sqrt();
    for (axis, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
        let mut lo = [c[0] - 2.0, c[1] - 2.0];
        let mut hi = [c[0] + 3.0, c[1] + 3.0];
        if sign > 0.0 {
            lo[axis] = c[axis] + d;
        } else {
            hi[axis] = c[axis] - d;
        }
        let cell = clip(&Primitive::<2, f64>::ball(c, r), lo, hi);
        assert_close(
            cell.full_volume() - cell.fluid_volume(),
            r * r * half_angle - d * half_chord,
            1e-13,
            "segment area",
        );
        let f = &cell.fragments()[0];
        assert_close(f.area(), 2.0 * r * half_angle, 1e-13, "segment arc");
        let mut n = [0.0; 2];
        n[axis] = sign;
        for a in 0..2 {
            assert_close(f.outward_normal()[a], n[a], 1e-13, "segment normal");
            assert_close(f.centroid()[a], c[a] + r * n[a], 1e-13, "segment anchor");
        }
        let near = usize::from(sign < 0.0);
        let width = hi[1 - axis] - lo[1 - axis];
        let aperture = cell.apertures()[axis][near];
        assert_close(aperture, 1.0 - 2.0 * half_chord / width, 1e-13, "chord");
        assert_close(cell.apertures()[axis][1 - near], 1.0, 0.0, "far face");
    }
}

#[test]
fn a_disk_inside_the_cell_keeps_its_whole_circumference_as_four_oriented_walls() {
    let axes = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
    let (c, r) = ([0.7, 1.9], 0.4);
    // The second box touches the disk on two sides.
    for (lo, hi) in [([0.0, 1.0], [2.0, 4.0]), ([c[0] - r, 1.0], [2.0, c[1] + r])] {
        let cell = clip(&Primitive::<2, f64>::ball(c, r), lo, hi);
        assert_eq!(cell.class(), CellClass::Cut);
        // A side the disk touches to rounding holds a chord of the square root of that.
        for aperture in cell.apertures().as_flattened() {
            assert_close(*aperture, 1.0, 1e-7, "wet face");
        }
        assert_close(
            cell.fluid_volume(),
            cell.full_volume() - PI * r * r,
            1e-14,
            "fluid area",
        );
        assert_eq!(cell.fragments().len(), 4);
        for (f, n) in cell.fragments().iter().zip(&axes) {
            assert_close(f.area(), 0.5 * PI * r, 1e-15, "a quarter of the circle");
            assert_eq!(f.outward_normal(), n);
            assert_eq!(f.centroid(), &[c[0] + r * n[0], c[1] + r * n[1]]);
        }
    }

    let long = clip(
        &Primitive::<3, f64>::cylinder(1, [c[0], 9.0, c[1]], r),
        [0.0, 0.0, 1.0],
        [2.0, 5.0, 4.0],
    );
    assert_eq!(long.fragments().len(), 4);
    for (f, n) in long.fragments().iter().zip(&axes) {
        assert_close(f.area(), 0.5 * PI * r * 5.0, 1e-14, "lateral area");
        assert_eq!(f.outward_normal(), &[n[0], 0.0, n[1]]);
        assert_eq!(f.centroid(), &[c[0] + r * n[0], 2.5, c[1] + r * n[1]]);
    }
}

/// The wall of the disk of radius 1 about `(1, 1)` in the cell `[0, side] × [0, 2]`, in `f64`:
/// its length, and the sum of its normals weighted by it.
fn wall_of_a_unit_disk<R: RealField + FromPrimitive>(side: f64) -> (usize, f64, [f64; 2]) {
    let lift = |v: f64| R::from_f64(v).expect("a small constant lifts");
    let disk = Primitive::<2, R>::ball([R::one(); 2], R::one());
    let cell = CutCell::from_box(&disk, [R::zero(); 2], [lift(side), lift(2.0)]).expect("a disk");
    let read = |v: R| v.to_f64().expect("a small value converts");
    let mut length = 0.0;
    let mut vector = [0.0; 2];
    for f in cell.fragments() {
        length += read(f.area());
        for (v, &n) in vector.iter_mut().zip(f.outward_normal()) {
            *v += read(f.area()) * read(n);
        }
    }
    (cell.fragments().len(), length, vector)
}

fn check_a_clipped_circle_is_not_whole<R: RealField + FromPrimitive>() {
    let tol = 4.0 * R::epsilon().to_f64().expect("epsilon converts") + 1e-14;
    // A circle that touches all four sides is whole.
    let (count, length, vector) = wall_of_a_unit_disk::<R>(2.0);
    assert_eq!(count, 4);
    assert_close(length, 2.0 * PI, 2.0 * PI * tol, "whole circle");
    assert_close(vector[0], 0.0, tol, "the whole circle closes");

    // The side at `1 + 61/64` cuts off a cap that `BFloat16` resolves.
    let (_, length, vector) = wall_of_a_unit_disk::<R>(1.0 + 61.0 / 64.0);
    let gap = 2.0 * (61.0f64 / 64.0).acos();
    assert_close(length, 2.0 * PI - gap, 2.0 * PI * tol, "clipped circle");
    assert!(
        vector[0] < -0.5 * gap,
        "the wall misses the normals of the gap: {vector:?}"
    );
}

#[test]
fn a_clipped_circle_keeps_its_gap_at_every_precision() {
    check_a_clipped_circle_is_not_whole::<BFloat16>();
    check_a_clipped_circle_is_not_whole::<f32>();
    check_a_clipped_circle_is_not_whole::<f64>();
    check_a_clipped_circle_is_not_whole::<Float106>();
}

#[test]
fn an_arc_whose_squared_chord_underflows_is_recorded() {
    for thin in [1e-150, 1e-170, 1e-300] {
        let cell = clip(
            &Primitive::<2, f64>::ball([0.0; 2], 1.0),
            [0.5, 0.0],
            [1.5, thin],
        );
        assert_eq!(cell.class(), CellClass::Cut);
        let [f] = cell.fragments() else {
            panic!("one wall expected at height {thin}");
        };
        assert_close(f.area() / thin, 1.0, 1e-14, "arc length");
        assert_close(f.outward_normal()[0], 1.0, 1e-15, "normal");
        assert_close(f.outward_normal()[1], 0.0, 1e-15, "normal");
    }
}

#[test]
fn a_disk_across_a_narrow_strip_keeps_one_wall_per_side() {
    // The strip `|x − cx| ≤ w` cuts the circle into a cap above and a cap below.
    let (c, r, w) = ([0.5, 0.2], 1.0f64, 0.1f64);
    let cell = clip(
        &Primitive::<2, f64>::ball(c, r),
        [c[0] - w, c[1] - 1.5],
        [c[0] + w, c[1] + 1.25],
    );
    let [top, bottom] = cell.fragments() else {
        panic!("two walls expected, got {:?}", cell.fragments());
    };
    for (f, up) in [(top, 1.0), (bottom, -1.0)] {
        assert_close(f.area(), 2.0 * r * (w / r).asin(), 1e-14, "cap length");
        assert_close(f.outward_normal()[0], 0.0, 1e-14, "cap normal");
        assert_close(f.outward_normal()[1], up, 1e-15, "cap normal");
        assert_close(f.centroid()[1], c[1] + up * r, 1e-15, "cap anchor");
    }
}

#[test]
fn the_walls_of_a_cell_with_several_arcs_satisfy_the_divergence_theorem() {
    // Every box straddling a disk of its own size: up to four arcs, some of them longer than a
    // half circle. A wall of length `s` contributes its chord `2r·sin(s/2r)` along its normal.
    let (c, r) = ([0.13, -0.21], 0.5);
    let disk = Primitive::<2, f64>::ball(c, r);
    let mut seen = [0usize; 6];
    let sides = [0.05, 0.31, 0.44, 0.47, 0.499, 0.52, 0.7];
    for left in sides {
        for right in sides {
            for (below, above) in [
                (0.3, 0.45),
                (0.47, 0.49),
                (0.6, 0.2),
                (0.8, 0.9),
                (0.48, 0.7),
            ] {
                let lo = [c[0] - left, c[1] - below];
                let hi = [c[0] + right, c[1] + above];
                let cell = clip(&disk, lo, hi);
                if !cell.class().is_cut() {
                    continue;
                }
                seen[cell.fragments().len()] += 1;
                let wall = wall_vector(&cell, &lo, &hi);
                let mut total = 0.0;
                let mut chords = [0.0; 2];
                for f in cell.fragments() {
                    total += f.area();
                    let chord = 2.0 * r * (f.area() / (2.0 * r)).sin();
                    for a in 0..2 {
                        chords[a] += chord * f.outward_normal()[a];
                        assert_close(
                            f.centroid()[a],
                            c[a] + r * f.outward_normal()[a],
                            1e-15,
                            "anchor",
                        );
                        assert!(
                            f.centroid()[a] >= lo[a] - 1e-14 && f.centroid()[a] <= hi[a] + 1e-14
                        );
                    }
                }
                for a in 0..2 {
                    assert_close(
                        chords[a],
                        wall[a],
                        1e-13,
                        &format!("walls in {lo:?}..{hi:?}"),
                    );
                }
                assert_close(
                    face_support(&cell, &lo, &hi, &c) - r * total,
                    2.0 * cell.fluid_volume(),
                    1e-13,
                    "area from the divergence theorem",
                );
            }
        }
    }
    assert!(seen[1..5].iter().all(|&n| n > 0), "arc counts {seen:?}");
}

#[test]
fn a_large_disk_cuts_only_the_cells_its_circle_crosses() {
    // Every cell whose corners all lie inside the circle is solid and every cell clear of it is
    // fluid, however large the radius is against the cell.
    for r in [30.0, 1.0e3, 1.0e5, 1.0e7] {
        let disk = Primitive::<2, f64>::ball([0.0, 0.0], r);
        for angle in [0.1, 0.8, 1.3, 2.9, 4.4, 5.9f64] {
            let (dir_x, dir_y) = (angle.cos(), angle.sin());
            for (distance, class) in [
                (0.25 * r, CellClass::Solid),
                (r - 3.0, CellClass::Solid),
                (r, CellClass::Cut),
                (r + 3.0, CellClass::Fluid),
                (2.0 * r, CellClass::Fluid),
            ] {
                let lo = [distance * dir_x - 0.5, distance * dir_y - 0.75];
                let hi = [lo[0] + 1.0, lo[1] + 1.5];
                let cell = clip(&disk, lo, hi);
                assert_eq!(cell.class(), class, "r = {r}, distance {distance}");
                if class == CellClass::Cut {
                    check_arc_laws(&cell, lo, hi, [0.0, 0.0], r);
                }
            }
        }
    }
}

#[test]
fn a_cell_with_long_sides_inside_the_disk_is_solid() {
    let disk = Primitive::<2, f64>::ball([1.0, 2.0], 10.0);
    let cell = clip(&disk, [0.0, 1.0], [3.0, 5.0]);
    assert_eq!(cell.class(), CellClass::Solid);
    assert_eq!(cell.full_volume(), 12.0);
}

#[test]
fn a_disk_clip_agrees_with_extended_precision_at_a_large_radius() {
    let r = 4096.0;
    let (lo, hi) = ([4094.75, 40.0], [4096.0, 41.5]);
    let wide = |v: [f64; 2]| v.map(Float106::from);
    let got = clip(&Primitive::<2, f64>::ball([0.0, 0.0], r), lo, hi);
    let want = CutCell::from_box(
        &Primitive::<2, Float106>::ball(wide([0.0, 0.0]), Float106::from(r)),
        wide(lo),
        wide(hi),
    )
    .expect("a disk clips in two dimensions");
    // The corners are known to about `r·ε`, so the area is known to `r·ε` times the side.
    let tol = 16.0 * r * f64::EPSILON;
    assert_close(got.fluid_volume(), want.fluid_volume().hi(), tol, "area");
    let (g, w) = (&got.fragments()[0], &want.fragments()[0]);
    assert_close(g.area(), w.area().hi(), tol, "arc");
}

#[test]
fn the_wall_of_a_closed_body_closes_at_second_order() {
    // Each arc of length `s` exceeds its chord by about `s³/24r²`, so `Σ area·n` around the body
    // is bounded by the circumference times `diag²/24r²`.
    let (c, r) = ([2.13, 1.71], 1.37);
    let disk = Primitive::<2, f64>::ball(c, r);
    for n in [16usize, 32, 64] {
        let (dx, dy) = (4.0 / n as f64, 3.5 / n as f64);
        let mut sum = [0.0; 2];
        for i in 0..n {
            for j in 0..n {
                let lo = [i as f64 * dx, j as f64 * dy];
                let cell = clip(&disk, lo, [lo[0] + dx, lo[1] + dy]);
                for f in cell.fragments() {
                    sum[0] += f.area() * f.outward_normal()[0];
                    sum[1] += f.area() * f.outward_normal()[1];
                }
            }
        }
        // An arc is at most a tenth longer than the cell diagonal at these ratios.
        let bound = 2.0 * PI * r * 1.21 * (dx * dx + dy * dy) / (24.0 * r * r);
        let gap = sum[0].hypot(sum[1]);
        assert!(gap <= bound, "n = {n}: gap {gap} exceeds {bound}");
    }
}

// -- cylinder --------------------------------------------------------------------------------

#[test]
fn a_cylinder_cut_is_the_disk_cut_extruded_along_each_axis() {
    let (c, r) = ([0.2, -0.1], 1.1);
    let (lo2, hi2) = ([0.5, 0.3], [1.2, 0.9]);
    let (base, top) = (2.0, 5.0);
    let length = top - base;
    let disk = clip(&Primitive::<2, f64>::ball(c, r), lo2, hi2);
    let arc = &disk.fragments()[0];
    for axis in 0..3 {
        let perp: Vec<usize> = (0..3).filter(|&a| a != axis).collect();
        let place = |v: [f64; 2], along: f64| {
            let mut out = [along; 3];
            out[perp[0]] = v[0];
            out[perp[1]] = v[1];
            out
        };
        let prim = Primitive::<3, f64>::cylinder(axis, place(c, 77.0), r);
        let cell = clip(&prim, place(lo2, base), place(hi2, top));

        assert_eq!(cell.class(), CellClass::Cut);
        assert_close(
            cell.fluid_volume(),
            disk.fluid_volume() * length,
            1e-14,
            "volume",
        );
        for side in 0..2 {
            assert_close(
                cell.apertures()[axis][side],
                disk.volume_fraction(),
                1e-14,
                "end face",
            );
            for (k, &a) in perp.iter().enumerate() {
                assert_close(
                    cell.apertures()[a][side],
                    disk.apertures()[k][side],
                    1e-14,
                    "side face",
                );
            }
        }
        let f = &cell.fragments()[0];
        assert_eq!(f.source(), SourceGeometry::Cylinder);
        assert_close(f.area(), arc.area() * length, 1e-14, "lateral area");
        assert_eq!(f.outward_normal(), &place(*arc.outward_normal(), 0.0));
        assert_eq!(f.centroid(), &place(*arc.centroid(), 3.5));
    }
}

#[test]
fn a_cylinder_classifies_cells_clear_of_its_surface() {
    let prim = Primitive::<3, f64>::cylinder(0, [0.0; 3], 2.0);
    let class = |lo: [f64; 3]| clip(&prim, lo, lo.map(|v| v + 0.5)).class();
    assert_eq!(class([9.0, 0.1, 0.1]), CellClass::Solid);
    assert_eq!(class([9.0, 1.8, 1.8]), CellClass::Fluid);
    assert_eq!(class([9.0, 1.2, 1.3]), CellClass::Cut);
}

#[test]
fn unsupported_primitives_name_the_reason() {
    let cylinder_in_2d = CutCell::from_box(
        &Primitive::<2, f64>::cylinder(0, [0.0; 2], 1.0),
        [0.0; 2],
        [1.0; 2],
    );
    let axis_out_of_range = CutCell::from_box(
        &Primitive::<3, f64>::cylinder(3, [0.0; 3], 1.0),
        [0.0; 3],
        [1.0; 3],
    );
    for (message, detail) in [
        (cylinder_in_2d.map(|_| ()), "D = 2, axis = 0"),
        (axis_out_of_range.map(|_| ()), "D = 3, axis = 3"),
    ] {
        match message.expect_err("an unsupported cylinder is refused").0 {
            TopologyErrorEnum::InvalidInput(m) => {
                assert!(m.contains("Cylinder cut") && m.contains(detail), "{m}")
            }
            e => panic!("unexpected error {e:?}"),
        }
    }
    let ball = Primitive::<3, f64>::ball([0.0; 3], 1.0);
    match CutCell::from_box(&ball, [0.0; 3], [1.0; 3])
        .expect_err("a three-dimensional ball is refused")
        .0
    {
        TopologyErrorEnum::InvalidInput(m) => assert!(m.contains("got D = 3"), "{m}"),
        e => panic!("unexpected error {e:?}"),
    }
}

// -- registries from a primitive -------------------------------------------------------------

/// Every recorded cell equals the clip of its physical box, every other cell is fluid.
fn check_registry(
    lattice: &LatticeComplex<2, f64>,
    geom: &CubicalReggeGeometry<2, f64>,
    prim: &Primitive<2, f64>,
    node: impl Fn(usize, usize) -> f64,
) {
    let reg = CutCellRegistry::from_primitive(lattice, geom, prim).expect("supported primitive");
    let mut recorded = 0;
    for (i, cell) in lattice.iter_cells(2).enumerate() {
        let p = *cell.position();
        let lo = [node(0, p[0]), node(1, p[1])];
        let hi = [node(0, p[0] + 1), node(1, p[1] + 1)];
        let want = clip(prim, lo, hi);
        match reg.get(i) {
            None => assert_eq!(want.class(), CellClass::Fluid, "cell {p:?}"),
            Some(got) => {
                recorded += 1;
                assert_eq!(got.class(), want.class(), "cell {p:?}");
                assert_close(got.full_volume(), want.full_volume(), 1e-13, "full");
                assert_close(got.fluid_volume(), want.fluid_volume(), 1e-13, "fluid");
                for a in 0..2 {
                    for side in 0..2 {
                        assert_close(
                            got.apertures()[a][side],
                            want.apertures()[a][side],
                            1e-12,
                            "aperture",
                        );
                    }
                }
            }
        }
    }
    assert_eq!(reg.len(), recorded);
    assert!(recorded > 3, "the body covers several cells");
}

#[test]
fn a_registry_clips_each_cell_at_its_physical_position() {
    let disk = Primitive::<2, f64>::ball([1.9, 1.1], 0.8);
    for periodic in [[true, true], [false, true], [false, false]] {
        let lattice = LatticeComplex::<2, f64>::new([8, 6], periodic);
        let spacing = [0.5, 0.4];
        check_registry(
            &lattice,
            &CubicalReggeGeometry::per_axis(spacing),
            &disk,
            |a, i| i as f64 * spacing[a],
        );
        // Geometric grading: edge `i` of axis `a` has length `base·ratioⁱ`.
        let (base, ratio) = ([0.3, 0.25], [1.2f64, 1.1f64]);
        check_registry(
            &lattice,
            &CubicalReggeGeometry::from_graded_geometric(&lattice, base, ratio),
            &disk,
            |a, i| base[a] * (ratio[a].powi(i as i32) - 1.0) / (ratio[a] - 1.0),
        );
    }
}

/// The registry of `body` is the registry of the same body shifted by `by` cells, read at the
/// shifted cells.
fn check_translation<const D: usize>(
    lattice: &LatticeComplex<D, f64>,
    spacing: [f64; D],
    by: [usize; D],
    body: impl Fn([f64; D]) -> Primitive<D, f64>,
    center: [f64; D],
) {
    let geom = CubicalReggeGeometry::per_axis(spacing);
    let build = |c| CutCellRegistry::from_primitive(lattice, &geom, &body(c)).expect("supported");
    let home = build(center);
    let moved = build(core::array::from_fn(|a| {
        (center[a] + by[a] as f64 * spacing[a]) % (lattice.shape()[a] as f64 * spacing[a])
    }));
    assert_eq!(home.len(), moved.len());
    assert!(home.len() > 4);
    let cells: Vec<_> = lattice.iter_cells(D).collect();
    for (&id, cut) in home.iter() {
        let p = cells[id].position();
        let q: [usize; D] = core::array::from_fn(|a| (p[a] + by[a]) % lattice.shape()[a]);
        let at = cells
            .iter()
            .position(|c| *c.position() == q)
            .expect("on the torus");
        let got = moved.get(at).expect("the shifted cell is recorded");
        assert_eq!(got.class(), cut.class(), "cell {p:?} moved to {q:?}");
        assert_close(got.fluid_volume(), cut.fluid_volume(), 1e-13, "volume");
        assert_eq!(got.fragments().len(), cut.fragments().len());
        let area = |c: &CutCell<D, f64>| c.fragments().iter().map(|f| f.area()).sum::<f64>();
        assert_close(area(got), area(cut), 1e-12, "wall area");
        for a in 0..D {
            for side in 0..2 {
                let (g, w) = (got.apertures()[a][side], cut.apertures()[a][side]);
                assert_close(g, w, 1e-12, "aperture");
            }
        }
    }
}

#[test]
fn a_body_across_a_periodic_seam_is_the_shifted_body() {
    let torus = LatticeComplex::<2, f64>::square_torus(8);
    let ball = |c| Primitive::<2, f64>::ball(c, 0.63);
    for by in [[4, 0], [0, 4], [4, 4], [3, 5], [5, 3]] {
        check_translation(&torus, [0.25, 0.3], by, ball, [1.02, 1.21]);
    }
    let space = LatticeComplex::<3, f64>::cubic_torus(6);
    for axis in 0..3 {
        let rod = |c| Primitive::<3, f64>::cylinder(axis, c, 0.4);
        check_translation(&space, [0.25; 3], [3, 3, 3], rod, [0.77, 0.71, 0.74]);
    }
}

#[test]
fn a_body_centre_may_lie_in_any_period() {
    let lattice = LatticeComplex::<2, f64>::new([8, 9], [true, false]);
    let geom = CubicalReggeGeometry::unit();
    let build = |x| {
        CutCellRegistry::from_primitive(&lattice, &geom, &Primitive::ball([x, 4.0], 1.5))
            .expect("supported")
    };
    assert_eq!(build(3.25), build(11.25));
    assert_eq!(build(3.25), build(-12.75));
    // Nothing continues past an open axis.
    let beside = Primitive::ball([4.0, -2.0], 1.5);
    let reg = CutCellRegistry::from_primitive(&lattice, &geom, &beside).expect("supported");
    assert!(reg.is_empty());
}

#[test]
fn both_ends_of_a_body_can_cut_the_same_cell() {
    // One cell around the period: the disk on the seam enters it from both sides.
    let lattice = LatticeComplex::<2, f64>::new([1, 4], [true, false]);
    let geom = CubicalReggeGeometry::unit();
    let r = 0.4;
    let disk = Primitive::ball([0.0, 1.5], r);
    let reg = CutCellRegistry::from_primitive(&lattice, &geom, &disk).expect("supported");
    assert_eq!(reg.len(), 1);
    let cell = reg.get(1).expect("the second cell holds the disk");
    assert_close(cell.fluid_volume(), 1.0 - PI * r * r, 1e-15, "fluid area");
    let mouth = 1.0 - 2.0 * r;
    for side in 0..2 {
        assert_close(cell.apertures()[0][side], mouth, 1e-15, "seam face");
        assert_close(cell.apertures()[1][side], 1.0, 0.0, "open face");
    }
    let [right, left] = cell.fragments() else {
        panic!("one wall per side expected");
    };
    assert_close(
        right.area() + left.area(),
        2.0 * PI * r,
        1e-14,
        "circumference",
    );
    assert_close(right.outward_normal()[0], 1.0, 1e-15, "right wall");
    assert_close(left.outward_normal()[0], -1.0, 1e-15, "left wall");
}

#[test]
fn a_body_wider_than_the_period_is_refused() {
    let lattice = LatticeComplex::<2, f64>::new([4, 9], [true, false]);
    let geom = CubicalReggeGeometry::unit();
    let build =
        |r| CutCellRegistry::from_primitive(&lattice, &geom, &Primitive::ball([1.0, 4.0], r));
    assert!(build(2.0).is_ok());
    match build(2.1).expect_err("the body overlaps itself").0 {
        TopologyErrorEnum::InvalidInput(m) => assert!(m.contains("periodic axis 0"), "{m}"),
        e => panic!("unexpected error {e:?}"),
    }
}

#[test]
fn a_body_centre_keeps_its_phase_at_any_distance() {
    // The periods 7 and 0.7 are no powers of two, so a rounded quotient loses the phase.
    fn build<R: RealField + FromPrimitive>(spacing: R, x: R, y: f64) -> CutCellRegistry<2, R> {
        let lattice = LatticeComplex::<2, R>::new([7, 9], [true, false]);
        let lift = |v: f64| R::from_f64(v).expect("a small constant lifts");
        let disk = Primitive::ball([x, lift(y) * spacing], lift(1.5) * spacing);
        CutCellRegistry::from_primitive(&lattice, &CubicalReggeGeometry::uniform(spacing), &disk)
            .expect("supported")
    }
    // `2^70 mod 7 = 2` and `2^72 mod 7 = 1`.
    let (far, farther) = (2f64.powi(70), 2f64.powi(72));
    for (x, phase) in [(far, 2.0), (-far, 5.0), (farther, 1.0), (-farther, 6.0)] {
        let home = build(1.0, phase, 4.0);
        assert!(!home.is_empty());
        assert_eq!(build(1.0, x, 4.0), home, "centre {x}");
        let f106 = |x| build(Float106::from(1.0), Float106::from(x), 4.0);
        assert_eq!(f106(x), f106(phase), "centre {x}");
    }
    assert_eq!(build(1.0, 1e300, 4.0), build(1.0, 1e300 % 7.0, 4.0));
    let bf16 = |x: f64| {
        build(
            BFloat16::round_from_f64(1.0),
            BFloat16::round_from_f64(x),
            4.0,
        )
    };
    assert_eq!(bf16(2f64.powi(40)), bf16(2.0));
    // An axis whose length is not representable exactly.
    let period = (0..7).fold(0.0, |acc, _| acc + 0.1);
    assert_eq!(build(0.1, 1e6, 4.0), build(0.1, 1e6 % period, 4.0));
    // A centre at infinity reaches no cell.
    assert!(build(1.0, f64::INFINITY, 4.0).is_empty());
}

#[test]
fn caps_from_both_ends_of_a_body_count_together() {
    // A disk one part in 10⁸ wider than its cell reaches into the next one from both sides. Each
    // cap is `4/3·√(2r)·δ^(3/2) = 0.7e-12` of the cell, the two together are above the tolerance.
    let lattice = LatticeComplex::<2, f64>::new([2, 4], [true, false]);
    let geom = CubicalReggeGeometry::unit();
    let build = |cap: f64| {
        let r = 0.5 + (0.75 * cap).powf(2.0 / 3.0);
        CutCellRegistry::from_primitive(&lattice, &geom, &Primitive::ball([0.5, 1.5], r))
            .expect("supported")
    };
    let reg = build(0.7e-12);
    let beside = reg.get(3).expect("the two caps cut the cell");
    assert_eq!(beside.class(), CellClass::Cut);
    assert_close(1.0 - beside.fluid_volume(), 1.4e-12, 1e-15, "both caps");
    let [a, b] = beside.fragments() else {
        panic!("one wall per cap expected");
    };
    assert_close(a.outward_normal()[0], 1.0, 1e-12, "wall of the left cap");
    assert_close(b.outward_normal()[0], -1.0, 1e-12, "wall of the right cap");
    // Two caps that stay below the tolerance together leave the cell fluid.
    assert!(build(0.4e-12).get(3).is_none());
}

#[test]
fn both_ends_of_a_body_cut_a_cell_whose_doubled_volume_overflows() {
    let lattice = LatticeComplex::<2, f64>::new([1, 2], [true, false]);
    let build = |h: f64| {
        let geom = CubicalReggeGeometry::uniform(h);
        let disk = Primitive::ball([0.0, 0.5 * h], 0.25 * h);
        CutCellRegistry::from_primitive(&lattice, &geom, &disk).expect("supported")
    };
    let h = 2f64.powi(511) * 1.75;
    assert!((h * h).is_finite() && (h * h * 2.0).is_infinite());
    let (large, unit) = (build(h), build(1.0));
    let (large, unit) = (large.get(0).expect("cut"), unit.get(0).expect("cut"));
    assert_close(
        large.volume_fraction(),
        unit.volume_fraction(),
        1e-15,
        "wet fraction",
    );
    assert_close(unit.volume_fraction(), 1.0 - PI / 16.0, 1e-15, "a disk");
}

#[test]
fn a_registry_refuses_a_per_edge_metric_with_missing_lengths() {
    let lattice = LatticeComplex::<2, f64>::open([4, 4]);
    let edges = lattice.iter_cells(1).count();
    let disk = Primitive::ball([1.5, 1.5], 0.8);
    let build = |count| {
        let geom = CubicalReggeGeometry::from_edge_lengths(vec![1.0; count]);
        CutCellRegistry::from_primitive(&lattice, &geom, &disk)
    };
    assert!(build(edges).is_ok());
    match build(edges / 2)
        .expect_err("the second axis has no lengths")
        .0
    {
        TopologyErrorEnum::InvalidInput(m) => assert!(m.contains("no length for edge"), "{m}"),
        e => panic!("unexpected error {e:?}"),
    }
}
