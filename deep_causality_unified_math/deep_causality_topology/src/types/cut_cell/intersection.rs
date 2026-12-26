/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Building cut cells and registries from analytic primitives, via the exact closed-form
//! clipping in [`super::geometry`].

use super::carrier::CutCell;
use super::cut_face_fragment::CutFaceFragment;
use super::geometry::{
    circle_in_rect_arcs, cube_section, cube_solid_fraction, half_chord, rect_disk_solid_area, rmax,
    rmin,
};
use super::primitive::Primitive;
use super::registry::CutCellRegistry;
use crate::TopologyError;
use crate::traits::chain_complex::ChainComplex;
use crate::types::cubical_regge_geometry::{CubicalReggeGeometry, SignatureMarker};
use crate::types::lattice_complex::LatticeComplex;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// Length of `[seg_lo, seg_hi]` covered by the disk's chord at a fixed perpendicular
/// coordinate: the disk spans `[seg_center − h, seg_center + h]` along the segment axis,
/// where `h = sqrt(r² − (face_coord − fixed_center)²)`.
fn disk_chord_overlap<R: RealField>(
    face_coord: R,
    fixed_center: R,
    seg_lo: R,
    seg_hi: R,
    seg_center: R,
    r: R,
) -> R {
    let h = half_chord(face_coord - fixed_center, r);
    let lo = rmax(seg_center - h, seg_lo);
    let hi = rmin(seg_center + h, seg_hi);
    rmax(hi - lo, R::zero())
}

/// The two tolerances a cut-cell measure is gated against, one per dimensionality.
///
/// Grouped rather than passed as two parameters because a tolerance has to carry the dimensions
/// of the quantity it gates, and keeping them together is what makes picking the wrong one a
/// visible mistake instead of a silent one. They were a single volume-scaled number compared
/// against a volume, an area and a length alike.
#[derive(Debug, Clone, Copy)]
struct Tolerances<R> {
    /// Gates the solid and fluid volumes, the `D`-measures. Relative to the cell volume.
    volume: R,
    /// Gates the cut surface, a `(D−1)`-measure: the planar cross-section of a half-space cut,
    /// the curved patch of a cylinder, the arc of a disk. Relative to the smallest product of
    /// `D−1` of the cell's extents, which is the shortest edge at `D = 2` and the smallest
    /// 2-face at `D = 3`.
    surface: R,
}

impl<const D: usize, R: RealField + FromPrimitive> CutCell<D, R> {
    /// Classify and clip the axis-aligned box `[lo, hi]` against `primitive`, returning the
    /// [`CutCell`] overlay (or `Fluid` / `Solid` for an uncut box). All volumes and areas are
    /// physical measures. Returns an error for an unsupported primitive/dimension combination
    /// (e.g. a 3D ball — deferred per design D3).
    pub fn from_box(
        primitive: &Primitive<D, R>,
        lo: [R; D],
        hi: [R; D],
    ) -> Result<Self, TopologyError> {
        Self::clip_box(primitive, lo, hi, relative_tolerance::<R>())
    }

    /// The box `[lo, hi]` clipped against the union of `bodies`, which do not overlap. The volume
    /// tolerance applies to what they clip together, so caps too small to cut the cell one by one
    /// still cut it when their sum is large enough.
    fn from_disjoint_bodies(
        bodies: &[Primitive<D, R>],
        lo: [R; D],
        hi: [R; D],
    ) -> Result<Self, TopologyError> {
        if let [body] = bodies {
            return Self::from_box(body, lo, hi);
        }
        let mut full = R::one();
        for a in 0..D {
            full *= hi[a] - lo[a];
        }
        let mut cut = Self::fluid(full);
        for body in bodies {
            cut = cut.with_disjoint_body(Self::clip_box(body, lo, hi, R::zero())?);
        }
        let tolerance = full * relative_tolerance::<R>();
        if full - cut.fluid_volume() <= tolerance {
            return Ok(Self::fluid(full));
        }
        if cut.fluid_volume() <= tolerance {
            return Ok(Self::solid(full));
        }
        Ok(cut)
    }

    /// [`Self::from_box`] with the relative volume at or below which the solid or the fluid part
    /// counts as absent.
    fn clip_box(
        primitive: &Primitive<D, R>,
        lo: [R; D],
        hi: [R; D],
        volume_tolerance: R,
    ) -> Result<Self, TopologyError> {
        let mut l = [R::zero(); D];
        let mut full = R::one();
        for a in 0..D {
            l[a] = hi[a] - lo[a];
            full *= l[a];
        }
        // Two tolerances, because two quantities are gated and a tolerance has to carry the
        // dimensions of what it is compared against. Volumes are `D`-measures. Every cut-surface
        // measure is a `(D−1)`-measure: the planar cross-section of a half-space cut, the curved
        // patch of a cylinder, the arc of a disk.
        //
        // Both gates were once a single volume-scaled number, so the meaning of the surface
        // comparison depended on the cell's absolute size. A 1e13 x 1 x 1 cell gave a tolerance of
        // 10 against a cut cross-section of area 1, and a cell cut exactly in half recorded no
        // cut-face fragment at all.
        //
        // The surface scale is the smallest product of `D−1` of the cell's extents. Smallest,
        // because a tolerance discards a fragment that is negligible against the cell, and the
        // smallest extent is the scale a genuine fragment is at least as large as. The largest
        // reintroduces the original defect in a subtler form: a 1e13 x 1 x 1 cell has a largest
        // 2-face of 1e13, so the tolerance would again be 10 against a real cross-section of 1.
        // `D−1` of them, because a face spanned by two fixed axes is an area whatever `D` is, and
        // at `D = 2` that gated a length: on a 1e13 x 1 cell, a cross-section of 1 against a
        // tolerance of 10.
        let mut smallest_cross = R::one();
        for k in 0..D {
            let mut cross = R::one();
            for (a, &la) in l.iter().enumerate() {
                if a != k {
                    cross *= la;
                }
            }
            if k == 0 || cross < smallest_cross {
                smallest_cross = cross;
            }
        }
        let tol = Tolerances {
            volume: full * volume_tolerance,
            surface: smallest_cross * relative_tolerance::<R>(),
        };

        match primitive {
            Primitive::Halfspace { normal, offset } => {
                Ok(Self::from_halfspace(&l, normal, *offset, lo, full, tol))
            }
            Primitive::Cylinder {
                axis,
                center,
                radius,
            } => {
                if D != 3 || *axis >= D {
                    return Err(TopologyError::InvalidInput(format!(
                        "Cylinder cut requires D = 3 and axis < D (got D = {D}, axis = {axis})"
                    )));
                }
                Ok(Self::from_cylinder(
                    &l, *axis, center, *radius, lo, full, tol,
                ))
            }
            Primitive::Ball { center, radius } => {
                if D != 2 {
                    return Err(TopologyError::InvalidInput(format!(
                        "Ball cut is supported for D = 2 only in Group A (got D = {D}); the 3D ball closed form is deferred"
                    )));
                }
                Ok(Self::from_disk(&l, center, *radius, lo, full, tol))
            }
        }
    }

    fn from_halfspace(
        l: &[R; D],
        normal: &[R; D],
        offset: R,
        lo: [R; D],
        full: R,
        tol: Tolerances<R>,
    ) -> Self {
        // The unit-cube form `Σ bⱼ uⱼ ≤ c` of `{ n·x ≤ offset }` with every `bⱼ ≥ 0`: `uⱼ` runs
        // from the cell's lower bound to its upper bound where `nⱼ ≥ 0`, and the other way where
        // `nⱼ < 0`. An axis the normal has no component along does not constrain the solid.
        let mut b = [R::zero(); D];
        let mut c = offset;
        let mut axes = 0u32;
        for a in 0..D {
            b[a] = normal[a].abs() * l[a];
            if normal[a] < R::zero() {
                c -= normal[a] * (lo[a] + l[a]);
            } else {
                c -= normal[a] * lo[a];
            }
            if b[a] > R::zero() {
                axes |= 1 << a;
            }
        }

        let solid = full * cube_solid_fraction(&b, axes, c);
        let fluid = full - solid;
        if solid <= tol.volume {
            return Self::fluid(full);
        }
        if fluid <= tol.volume {
            return Self::solid(full);
        }

        // Per-face apertures: fluid fraction of each (D−1)-face.
        let mut apertures = [[R::zero(); 2]; D];
        for a in 0..D {
            let rest = axes & !(1 << a);
            let at_zero = R::one() - cube_solid_fraction(&b, rest, c);
            let at_one = R::one() - cube_solid_fraction(&b, rest, c - b[a]);
            apertures[a] = if normal[a] < R::zero() {
                [at_one, at_zero]
            } else {
                [at_zero, at_one]
            };
        }

        // Cut-face fragment: the planar cross-section and its centroid. Outward normal = +normal
        // (points to the n·x ≥ offset fluid side).
        let (density, moment) = cube_section(&b, axes, c);
        let area = full * density;
        let mut fragments = Vec::new();
        if area > tol.surface {
            let mut centroid = [R::zero(); D];
            for a in 0..D {
                let u = if axes & (1 << a) == 0 {
                    R::one() / (R::one() + R::one())
                } else if normal[a] < R::zero() {
                    R::one() - moment[a] / density
                } else {
                    moment[a] / density
                };
                centroid[a] = lo[a] + l[a] * u;
            }
            fragments.push(CutFaceFragment::new(
                area,
                *normal,
                centroid,
                super::source_geometry::SourceGeometry::Plane,
            ));
        }
        Self::cut(full, fluid, apertures, fragments)
    }

    fn from_cylinder(
        l: &[R; D],
        axis: usize,
        center: &[R; D],
        radius: R,
        lo: [R; D],
        full: R,
        tol: Tolerances<R>,
    ) -> Self {
        // The two perpendicular axes form the disk cross-section.
        let perp: Vec<usize> = (0..D).filter(|&a| a != axis).collect();
        let (p, q) = (perp[0], perp[1]);
        let lo2 = [lo[p], lo[q]];
        let hi2 = [lo[p] + l[p], lo[q] + l[q]];
        let c2 = [center[p], center[q]];

        let solid_cross = rect_disk_solid_area(lo2, hi2, c2, radius);
        let solid = solid_cross * l[axis];
        let fluid = full - solid;
        if solid <= tol.volume {
            return Self::fluid(full);
        }
        if fluid <= tol.volume {
            return Self::solid(full);
        }

        let mut apertures = [[R::zero(); 2]; D];
        let rect_area = l[p] * l[q];
        // Faces perpendicular to the cylinder axis: the full disk cross-section, identical on
        // both sides (the cylinder is uniform along its axis).
        let ax_fluid_frac = wetted_fraction(rect_area, solid_cross);
        apertures[axis][0] = ax_fluid_frac;
        apertures[axis][1] = ax_fluid_frac;
        // Faces perpendicular to a cross-section axis: a chord of the disk extruded along the
        // cylinder axis.
        for (&face_axis, &other_axis) in [(p, q), (q, p)].iter().map(|(a, b)| (a, b)) {
            let face_area = l[other_axis] * l[axis];
            for (side, &face_coord) in [lo[face_axis], lo[face_axis] + l[face_axis]]
                .iter()
                .enumerate()
            {
                let chord = disk_chord_overlap(
                    face_coord,
                    center[face_axis],
                    lo[other_axis],
                    lo[other_axis] + l[other_axis],
                    center[other_axis],
                    radius,
                );
                let solid_face = chord * l[axis];
                apertures[face_axis][side] = wetted_fraction(face_area, solid_face);
            }
        }

        // Fragments: the curved cylinder surface inside the cell, one per arc of the cross-section,
        // anchored at the cell centre along the cylinder axis.
        let mut fragments = Vec::new();
        for (arc, n) in circle_in_rect_arcs(lo2, hi2, c2, radius) {
            let area = arc * l[axis];
            if area > tol.surface {
                let mut normal = [R::zero(); D];
                normal[p] = n[0];
                normal[q] = n[1];
                let mut centroid = [R::zero(); D];
                centroid[p] = c2[0] + radius * n[0];
                centroid[q] = c2[1] + radius * n[1];
                centroid[axis] = lo[axis] + l[axis] / (R::one() + R::one());
                fragments.push(CutFaceFragment::new(
                    area,
                    normal,
                    centroid,
                    super::source_geometry::SourceGeometry::Cylinder,
                ));
            }
        }
        Self::cut(full, fluid, apertures, fragments)
    }

    fn from_disk(
        l: &[R; D],
        center: &[R; D],
        radius: R,
        lo: [R; D],
        full: R,
        tol: Tolerances<R>,
    ) -> Self {
        // D == 2 guaranteed by the caller.
        let lo2 = [lo[0], lo[1]];
        let hi2 = [lo[0] + l[0], lo[1] + l[1]];
        let c2 = [center[0], center[1]];

        let solid = rect_disk_solid_area(lo2, hi2, c2, radius);
        let fluid = full - solid;
        if solid <= tol.volume {
            return Self::fluid(full);
        }
        if fluid <= tol.volume {
            return Self::solid(full);
        }

        let mut apertures = [[R::zero(); 2]; D];
        for (&face_axis, &other_axis) in [(0usize, 1usize), (1, 0)].iter().map(|(a, b)| (a, b)) {
            let face_len = l[other_axis];
            for (side, &face_coord) in [lo[face_axis], lo[face_axis] + l[face_axis]]
                .iter()
                .enumerate()
            {
                let chord = disk_chord_overlap(
                    face_coord,
                    center[face_axis],
                    lo[other_axis],
                    lo[other_axis] + l[other_axis],
                    center[other_axis],
                    radius,
                );
                apertures[face_axis][side] = wetted_fraction(face_len, chord);
            }
        }

        let mut fragments = Vec::new();
        for (arc, n) in circle_in_rect_arcs(lo2, hi2, c2, radius) {
            if arc > tol.surface {
                let mut normal = [R::zero(); D];
                let mut centroid = [R::zero(); D];
                for a in 0..2 {
                    normal[a] = n[a];
                    centroid[a] = c2[a] + radius * n[a];
                }
                fragments.push(CutFaceFragment::new(
                    arc,
                    normal,
                    centroid,
                    super::source_geometry::SourceGeometry::Sphere,
                ));
            }
        }
        Self::cut(full, fluid, apertures, fragments)
    }
}

/// The measure below which a cut is rounding, relative to the cell: `ε^(3/4)`, three quarters of
/// the scalar's digits, scaled to be `1e-12` at `f64`.
fn relative_tolerance<R: RealField + FromPrimitive>() -> R {
    let quarter_digits = R::epsilon().sqrt().sqrt();
    // `f64::EPSILON^(3/4)` is `2^-39`.
    let scale = R::from_f64(1e-12 * (1u64 << 39) as f64).expect("a value near one half lifts");
    quarter_digits * quarter_digits * quarter_digits * scale
}

/// The wetted fraction of a face of measure `full` of which `solid` is dry. `solid` can exceed
/// `full` by rounding, never by more.
fn wetted_fraction<R: RealField>(full: R, solid: R) -> R {
    rmax((full - solid) / full, R::zero())
}

impl<const D: usize, R: RealField + FromPrimitive> CutCellRegistry<D, R> {
    /// Build a registry by intersecting every top `D`-cell of `complex` with `primitive`,
    /// using the physical node coordinates implied by `geom` (the separable / tensor-product
    /// grid the unit, uniform, per-axis and graded `PerEdge` tiers all produce — design D7).
    /// Only cut and solid cells are recorded; fluid cells stay on the fast path.
    ///
    /// A ball or cylinder that reaches past the end of a periodic axis continues at its other
    /// end, and its centre may lie in any period. A half-space is not periodic: it fills the
    /// domain up to its plane, whatever the axes.
    ///
    /// # Errors
    /// `TopologyError::InvalidInput` for a primitive the clip does not support, for a body wider
    /// than a periodic axis it crosses, which would overlap itself, and for a per-edge `geom`
    /// without a length for every edge of `complex` it reads.
    pub fn from_primitive<S: SignatureMarker>(
        complex: &LatticeComplex<D, R>,
        geom: &CubicalReggeGeometry<D, R, S>,
        primitive: &Primitive<D, R>,
    ) -> Result<Self, TopologyError> {
        let nodes = separable_node_coords(complex, geom)?;
        let periods = core::array::from_fn(|a| {
            let length = nodes[a][nodes[a].len() - 1];
            (complex.periodic()[a] && length > R::zero()).then_some(length)
        });
        let images = primitive.periodic_images(&periods)?;
        let mut registry = Self::new();

        for cell in complex.iter_cells(D) {
            let base = *cell.position();
            let mut lo = [R::zero(); D];
            let mut hi = [R::zero(); D];
            for a in 0..D {
                lo[a] = nodes[a][base[a]];
                hi[a] = nodes[a][base[a] + 1];
            }
            let cut = CutCell::from_disjoint_bodies(&images, lo, hi)?;
            if !cut.class().is_fluid()
                && let Some(idx) = complex.cell_index(&cell)
            {
                registry.insert(idx, cut);
            }
        }
        Ok(registry)
    }
}

/// Physical vertex coordinates per axis for a separable (tensor-product) grid: `nodes[a][i]`
/// is the coordinate of the `i`-th grid line along axis `a`. Built from the geometry's
/// per-axis lengths (unit / uniform / per-axis) or its per-edge graded lengths.
pub(super) fn separable_node_coords<const D: usize, R: RealField, S: SignatureMarker>(
    complex: &LatticeComplex<D, R>,
    geom: &CubicalReggeGeometry<D, R, S>,
) -> Result<Vec<Vec<R>>, TopologyError> {
    let shape = *complex.shape();
    let mut nodes: Vec<Vec<R>> = Vec::with_capacity(D);
    for a in 0..D {
        let mut col: Vec<R> = Vec::with_capacity(shape[a] + 1);
        col.push(R::zero());
        if let Some(axis_lengths) = geom.axis_lengths() {
            // Uniform per-axis spacing.
            let la = axis_lengths[a];
            let mut acc = R::zero();
            for _ in 0..shape[a] {
                acc += la;
                col.push(acc);
            }
        } else {
            // Per-edge graded lengths: sample the edge length at each position along axis `a`
            // (separable, so the perpendicular coordinates do not matter).
            for i in 0..shape[a] {
                let mut probe = [0usize; D];
                probe[a] = i;
                let edge_id = complex.edge_index(probe, a);
                let len = match geom.edge_length_at(edge_id) {
                    Some(len) => len,
                    None if edge_id < complex.num_cells(1) => {
                        return Err(TopologyError::InvalidInput(format!(
                            "the per-edge metric has no length for edge {edge_id}"
                        )));
                    }
                    // Past the end of an open axis, where no cell reads the coordinate.
                    None => R::one(),
                };
                let prev = col[i];
                col.push(prev + len);
            }
        }
        nodes.push(col);
    }
    Ok(nodes)
}
