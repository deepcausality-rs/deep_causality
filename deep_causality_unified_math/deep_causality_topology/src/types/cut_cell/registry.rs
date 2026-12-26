/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Sparse registry of cut cells over a lattice, plus the cut-aware volume / dual-clip
//! accessors that ride the existing `CubicalReggeGeometry` dispatch.

use super::carrier::CutCell;
use super::cut_face_constraint::{CutConstraintKind, CutFaceConstraint};
use super::cut_face_fragment::CutFaceFragment;
use super::intersection::separable_node_coords;
use crate::errors::topology_error::TopologyError;
use crate::traits::neighborhood::CellId;
use crate::types::cubical_regge_geometry::CubicalReggeGeometry;
use crate::types::cubical_regge_geometry::SignatureMarker;
use crate::types::cubical_regge_geometry::has_hodge_star::per_edge_corner_product;
use crate::types::lattice_complex::{LatticeCell, LatticeComplex};
use deep_causality_algebra::RealField;
use std::collections::HashMap;

/// A sparse map from a top `D`-cell's index (in the lattice's `iter_cells(D)` ordering) to
/// its [`CutCell`] overlay.
///
/// Only cells the immersed surface intersects (cut) or that fall inside the body (solid)
/// are stored; every top cell absent from the registry is a full fluid cell on the existing
/// uniform fast path. The registry is therefore sized to the boundary, not the volume
/// (design D1). It carries no metric of its own — the accessors take the geometry and
/// lattice so a single registry composes with any `CubicalReggeGeometry` tier (unit,
/// uniform, per-axis, graded `PerEdge`).
#[derive(Debug, Clone, PartialEq)]
pub struct CutCellRegistry<const D: usize, R: RealField> {
    cells: HashMap<CellId, CutCell<D, R>>,
    /// Small-cut-cell stabilization floor (cell-merging): the minimum fluid fraction a free
    /// cell or edge dual is allowed before it is inflated to this value. `None` = unstabilized.
    /// See [`Self::with_cell_merging`].
    min_fluid_fraction: Option<R>,
    /// Opt-in: visit cut cells in ascending `CellId` order (rather than `HashMap` order) in
    /// [`Self::iter`] and [`Self::cut_face_constraints`]. The default `HashMap` hasher
    /// (`RandomState`/SipHash) reseeds per process, so its iteration — hence the cut-face
    /// constraint row order, hence the constrained projection's floating-point summation order —
    /// varies run to run (a ~1e-11 roundoff drift). Enabling this makes the cut-cell solver
    /// bit-reproducible. `false` = unchanged `HashMap` order. See [`Self::with_deterministic_order`].
    deterministic_order: bool,
}

impl<const D: usize, R: RealField> Default for CutCellRegistry<D, R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const D: usize, R: RealField> CutCellRegistry<D, R> {
    /// An empty registry — every cell is full fluid.
    pub fn new() -> Self {
        Self {
            cells: HashMap::new(),
            min_fluid_fraction: None,
            deterministic_order: false,
        }
    }

    /// Build a registry from a precomputed `top-cell-index -> CutCell` map.
    pub fn from_map(cells: HashMap<CellId, CutCell<D, R>>) -> Self {
        Self {
            cells,
            min_fluid_fraction: None,
            deterministic_order: false,
        }
    }

    /// Enable **cell-merging small-cut-cell stabilization** with floor `min_fraction ∈ (0, 1]`
    /// (the CFD Stage-4 B1/B2 stabilizer).
    ///
    /// Arbitrarily small cut cells give arbitrarily small Hodge-star masses, and the viscous
    /// stencil's `1/mass` factor then makes the explicit operator stiff enough to violate the
    /// CFL bound for any usable time step — the canonical cut-cell hazard. This floors every
    /// *free* (non-zero) clipped volume and dual fraction at `min_fraction`, i.e. a vanishing
    /// cut cell borrows enough volume from the body to reach the floor — the volume-fraction
    /// realisation of Berger–Helzel cell-merging. It is the star-native stabilizer for this DEC
    /// solver: the exterior derivative is combinatorial and untouched, so discrete conservation
    /// and the Leray projection's exact divergence-freeness are preserved; only an `O(min_fraction)`
    /// geometric error is introduced, localised to the floored cells (the accepted
    /// accuracy-for-stability trade). Fully-dry (`0`) interior-solid cells are left at `0` —
    /// they are pinned by the immersed no-slip set and dropped from the dynamics.
    ///
    /// Flux-redistribution (Colella–Graves–Modiano) is the other classic option but needs a
    /// per-cell *conservative update* to redistribute, which this projected-rate RK4 formulation
    /// does not expose; cell-merging is selected on that architectural fit (design D4).
    pub fn with_cell_merging(mut self, min_fraction: R) -> Self {
        self.min_fluid_fraction = Some(min_fraction);
        self
    }

    /// The active cell-merging floor, if stabilization is enabled.
    pub fn cell_merging_floor(&self) -> Option<R> {
        self.min_fluid_fraction
    }

    /// Opt into **deterministic iteration order**: cut cells are visited in ascending `CellId`
    /// order by [`Self::iter`] and [`Self::cut_face_constraints`], rather than the per-process
    /// randomised `HashMap` order. This makes the cut-cell constrained projection bit-reproducible
    /// run to run; the difference it removes is otherwise pure floating-point reduction-order
    /// roundoff (the divergence residual is unaffected). Default off, so existing behaviour is
    /// unchanged unless explicitly enabled. The flag rides through `clone`/`with_cell_merging`.
    pub fn with_deterministic_order(mut self) -> Self {
        self.deterministic_order = true;
        self
    }

    /// `(CellId, &CutCell)` pairs in iteration order: ascending `CellId` when
    /// [`Self::with_deterministic_order`] is set, otherwise raw `HashMap` order (unchanged default).
    fn ordered_pairs(&self) -> Vec<(&CellId, &CutCell<D, R>)> {
        let mut pairs: Vec<(&CellId, &CutCell<D, R>)> = self.cells.iter().collect();
        if self.deterministic_order {
            pairs.sort_unstable_by_key(|(id, _)| **id);
        }
        pairs
    }

    /// Record `cut` for the top cell at index `cell_id` (in `iter_cells(D)` ordering),
    /// returning any previous entry.
    pub fn insert(&mut self, cell_id: CellId, cut: CutCell<D, R>) -> Option<CutCell<D, R>> {
        self.cells.insert(cell_id, cut)
    }

    /// Number of recorded (cut + solid) cells. Bounded by the immersed-boundary size.
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// `true` iff no cells are recorded (the whole domain is fluid).
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// `true` iff some recorded cell is not fully wetted, so that the registry changes the star.
    pub(crate) fn has_body(&self) -> bool {
        self.cells.values().any(|c| c.volume_fraction() != R::one())
    }

    /// The recorded [`CutCell`] for the top cell at index `cell_id`, or `None` (full fluid).
    pub fn get(&self, cell_id: CellId) -> Option<&CutCell<D, R>> {
        self.cells.get(&cell_id)
    }

    /// Iterate over `(top-cell-index, &CutCell)` pairs. Order is ascending `CellId` when
    /// [`Self::with_deterministic_order`] is set, otherwise unspecified `HashMap` order.
    pub fn iter(&self) -> impl Iterator<Item = (&CellId, &CutCell<D, R>)> {
        self.ordered_pairs().into_iter()
    }
}

impl<const D: usize, R: RealField> CutCellRegistry<D, R> {
    /// Cut-aware `k`-cell volume (A3). For a registered top `D`-cell this returns the
    /// clipped fluid volume; for every other cell it falls through to the geometry's
    /// existing `cell_volume` fast path. This is the volume override the Hodge-star
    /// dispatch consumes — the fractional-aperture generalisation of the Stage-3 wall clip.
    pub fn clipped_cell_volume<S: SignatureMarker>(
        &self,
        geom: &CubicalReggeGeometry<D, R, S>,
        complex: &LatticeComplex<D, R>,
        cell: &LatticeCell<D>,
    ) -> R {
        if cell.cell_dim() == D
            && let Some(idx) = complex.cell_index(cell)
            && let Some(cut) = self.cells.get(&idx)
        {
            let v = cut.fluid_volume();
            // Cell-merging floor: a free (non-zero) clipped volume is inflated to
            // `min_fraction · full`, so a vanishing cut cell cannot collapse the time step.
            if let Some(a) = self.min_fluid_fraction {
                let floor = a * cut.full_volume();
                if v > R::zero() && v < floor {
                    return floor;
                }
            }
            return v;
        }
        geom.cell_volume(complex, cell)
    }

    /// The fluid fraction of a top cell's volume in `[0, 1]`: the registered cut/solid
    /// fraction, or `1` for an unregistered fluid cell. The continuous generalisation of
    /// "is this cell inside the domain" that the dual clip averages over.
    pub fn top_cell_fluid_fraction(
        &self,
        complex: &LatticeComplex<D, R>,
        top_base: [usize; D],
    ) -> R {
        let all_axes_mask: u32 = if D >= 32 { u32::MAX } else { (1u32 << D) - 1 };
        let cell = LatticeCell::new(top_base, all_axes_mask);
        match complex
            .cell_index(&cell)
            .and_then(|idx| self.cells.get(&idx))
        {
            Some(cut) => cut.volume_fraction(),
            None => R::one(),
        }
    }

    /// The edge indices (in `iter_cells(1)` order) that an **immersed no-slip / no-penetration**
    /// wall constrains to zero: every edge incident to at least one `Solid` top cell (B4).
    ///
    /// This pins the body interior (no flow inside the solid) and the fluid↔solid interface
    /// (zero tangential velocity = no-slip, and zero normal flux = no-penetration), the
    /// staircase immersed boundary. `Cut` cells are left carrying flow — their partial blockage
    /// is already represented by the cut Hodge star ([`Self::dual_fluid_fraction`]); resolving
    /// no-slip on the cut face itself is the task of [`Self::cut_face_constraints`]. With
    /// the immersed surface modelled as solid cells coincident with a wall, this reproduces the
    /// Stage-3 wall-tangential set, so it composes with the existing no-slip machinery. The
    /// result is sorted and deduplicated.
    pub fn solid_incident_edges(&self, complex: &LatticeComplex<D, R>) -> Vec<usize> {
        let shape = complex.shape();
        let periodic = complex.periodic();
        let mut out: Vec<usize> = Vec::new();

        for (idx, cell) in complex.iter_cells(1).enumerate() {
            let a = cell.orientation().trailing_zeros() as usize;
            let p = *cell.position();
            // Perpendicular axes select the 2^{D-1} top cubes sharing this edge; the edge's own
            // axis fixes base[a] = p[a] (the cube spans p[a]..p[a]+1 along a).
            let perp: Vec<usize> = (0..D).filter(|&c| c != a).collect();
            let num_masks = 1u32 << perp.len();

            let mut pinned = false;
            'masks: for mask_bits in 0..num_masks {
                let mut base = p;
                for (bit_idx, &c) in perp.iter().enumerate() {
                    let dim_len = shape[c];
                    if dim_len == 0 {
                        continue 'masks;
                    }
                    let m_c = (mask_bits >> bit_idx) & 1;
                    base[c] = if m_c == 0 {
                        // Cube on the + side of the edge along axis c.
                        if periodic[c] {
                            p[c] % dim_len
                        } else if p[c] >= dim_len - 1 {
                            continue 'masks;
                        } else {
                            p[c]
                        }
                    } else if p[c] == 0 {
                        // Cube on the − side.
                        if periodic[c] {
                            dim_len - 1
                        } else {
                            continue 'masks;
                        }
                    } else {
                        p[c] - 1
                    };
                }
                if self.top_cell_is_solid(complex, base) {
                    pinned = true;
                    break;
                }
            }
            if pinned {
                out.push(idx);
            }
        }
        out
    }

    /// The rows that hold the fluid at rest at the wetted surface of every `Cut` cell, on the edge
    /// 1-cochain of the velocity, whose coefficients are line integrals over the edges.
    ///
    /// A cell gives one row `dir · u(x) = 0` for each direction of its wall frame: the unit normal
    /// `n` as [`CutConstraintKind::NoPenetration`] and `D − 1` tangents as
    /// [`CutConstraintKind::Tangential`]. The normal is the mean of the fragments' normals and `x`
    /// the mean of their centroids, each fragment counted by its area. A row reads the edges of its
    /// own cell only. It is scaled by the shortest side of the cell, so that on equal sides the
    /// weights along each axis sum to the component of `dir`; its `row_weight` is the wetted area
    /// and its `target` is `0`.
    ///
    /// The velocity at `x` is the multilinear interpolation of the edges parallel to each axis
    /// across the other axes, with a term that carries it from the middle of the edges to `x`. The
    /// term takes the derivative from the circulation of the cell and from the wall condition: a
    /// velocity at rest on the wall varies only along `n`. The rows therefore vanish on every shear
    /// `u = (n·x − d) a`, `a ⊥ n`, along a planar wall `n·x = d`, and are off by a slip of second
    /// order in the cell size at a curved one. On a cell with very unequal sides, the term can
    /// exceed the interpolation by the ratio of the sides. The profile is linear, so the first
    /// cells have to lie in the viscous part of a boundary layer.
    ///
    /// Where a cell holds several fragments whose normals cancel at least half of the wetted area
    /// (the two sides of a thin body, or a body enclosed by the cell), the mean normal does not
    /// describe the wall. The tangential rows then span the tangents of all fragments, and a
    /// `NoPenetration` row is added only for a direction normal to every one of them; the velocity
    /// at `x` is the interpolation alone. A body enclosed by the cell has tangents in every
    /// direction, so its `D` rows are all tangential.
    ///
    /// Cells without fragments, and those whose fragments have no area or no normal, give no row.
    /// The edges of `Solid` cells are those of [`Self::solid_incident_edges`].
    ///
    /// The wall condition enters through an interpolation between grid values at a point of the
    /// surface, as in the ghost-cell methods of R. Mittal & G. Iaccarino, "Immersed Boundary
    /// Methods", Annu. Rev. Fluid Mech. 37:239–261 (2005), section 4.2.1
    /// (`deep_causality_cfd/papers/mittal2005.pdf`). They solve the interpolant for the value at a
    /// node in the solid; here it is a linear constraint on the edges.
    ///
    /// # Errors
    /// `TopologyError::InvalidInput` when a fragment has its centroid outside its cell, in the
    /// coordinates of the grid lines of `geom`, when a `Cut` cell is not on `complex`, and when a
    /// per-edge `geom` has no length for an edge the grid lines are built from.
    pub fn cut_face_constraints<S: SignatureMarker>(
        &self,
        geom: &CubicalReggeGeometry<D, R, S>,
        complex: &LatticeComplex<D, R>,
    ) -> Result<Vec<CutFaceConstraint<R>>, TopologyError> {
        if self.cells.values().all(|cut| cut.fragments().is_empty()) {
            return Ok(Vec::new());
        }
        let nodes = separable_node_coords(complex, geom)?;
        let mut rows: Vec<CutFaceConstraint<R>> = Vec::new();
        // Resolve a `CellId` to its base position once (the registry stores no position).
        let cells: Vec<LatticeCell<D>> = complex.iter_cells(D).collect();

        for (&cell_id, cut) in self.ordered_pairs() {
            if !cut.class().is_cut() {
                continue;
            }
            let fragments = cut.fragments();
            if fragments.is_empty() {
                continue;
            }
            let area_total = fragments.iter().fold(R::zero(), |s, f| s + f.area());
            if area_total <= R::zero() {
                continue;
            }
            let base = *cells
                .get(cell_id)
                .ok_or_else(|| {
                    TopologyError::InvalidInput(
                        "the cut-cell registry holds a cell that is not on the lattice",
                    )
                })?
                .position();
            // The mean outward normal and the mean centroid, in unit coordinates of the cell. Each
            // fragment counts by its share of the area.
            let mut oriented_area = R::zero();
            let mut normal_acc = [R::zero(); D];
            let mut local = [R::zero(); D];
            for f in fragments.iter().filter(|f| f.area() != R::zero()) {
                let a = f.area() / area_total;
                let n = f.outward_normal();
                oriented_area += a * n.iter().fold(R::zero(), |s, &c| s + c * c).sqrt();
                for (d, acc) in normal_acc.iter_mut().enumerate() {
                    *acc += a * n[d];
                }
                for (d, x) in local.iter_mut().enumerate() {
                    *x += a * unit_coordinate(f.centroid()[d], &nodes[d], base[d])?;
                }
            }
            let mut norm_sq = R::zero();
            for &c in normal_acc.iter() {
                norm_sq += c * c;
            }
            if oriented_area <= R::zero() {
                continue;
            }
            let mean = norm_sq.sqrt();
            // Walls that face each other have no common normal derivative: `wall_normal` is zero.
            let mut wall_normal = [R::zero(); D];
            let (normals, tangents) = if mean + mean > oriented_area {
                let inv_norm = R::one() / mean;
                for (d, nh) in wall_normal.iter_mut().enumerate() {
                    *nh = normal_acc[d] * inv_norm;
                }
                (vec![wall_normal], wall_tangents(&wall_normal))
            } else {
                opposed_wall_frame(fragments)
            };

            let point = WallPoint {
                base,
                local,
                normal: wall_normal,
                sides: relative_sides(geom, complex, &base),
            };

            for (directions, kind) in [
                (normals, CutConstraintKind::NoPenetration),
                (tangents, CutConstraintKind::Tangential),
            ] {
                for direction in directions {
                    rows.push(constraint_row(
                        complex, &point, &direction, area_total, kind,
                    ));
                }
            }
        }
        Ok(rows)
    }

    /// `true` iff the top cell with base `top_base` is recorded `Solid` in this registry.
    fn top_cell_is_solid(&self, complex: &LatticeComplex<D, R>, top_base: [usize; D]) -> bool {
        let all_axes_mask: u32 = if D >= 32 { u32::MAX } else { (1u32 << D) - 1 };
        let cell = LatticeCell::new(top_base, all_axes_mask);
        complex
            .cell_index(&cell)
            .and_then(|idx| self.cells.get(&idx))
            .is_some_and(|cut| cut.class().is_solid())
    }

    /// Cut-aware dual clip factor for a `k`-cell (A3, A6): the fraction of the cell's dual
    /// `(D−k)`-cell that lies in the fluid, in `[0, 1]`.
    ///
    /// The dual of a primal `k`-cell is assembled from the `2^{D−k}` top cubes incident to
    /// it (one per choice of `±` side along each complement axis), exactly as in the
    /// per-edge Hodge-star dual construction. This averages those incident cubes' fluid
    /// fractions, each weighted by the part of the dual cell its cube holds. The parts are equal
    /// on uniform and per-axis spacings; on a graded metric they are the products of the
    /// complement-axis edge lengths. It **generalises the Stage-3 integer boundary
    /// clip**: when the immersed surface is an axis-aligned plane coincident with a wall,
    /// the outside cubes are solid (fraction `0`) and the inside cubes fluid (fraction `1`),
    /// so a `b`-fold wall incidence yields exactly `2^{-b}` — the `boundary_clip` value. On
    /// an empty registry every cube is fluid and the factor is `1` (no clip).
    ///
    /// # Panics
    /// If a per-edge `geom` holds no length for an edge of `complex` that spans the dual cell.
    pub fn dual_fluid_fraction<S: SignatureMarker>(
        &self,
        geom: &CubicalReggeGeometry<D, R, S>,
        complex: &LatticeComplex<D, R>,
        cell: &LatticeCell<D>,
    ) -> R {
        let shape = complex.shape();
        let periodic = complex.periodic();
        let orientation = cell.orientation();
        let position: [usize; D] = core::array::from_fn(|a| {
            let p = cell.position()[a];
            if periodic[a] && shape[a] > 0 {
                p % shape[a]
            } else {
                p
            }
        });
        let complement_axes: Vec<usize> = (0..D)
            .filter(|&a| (orientation & (1u32 << a)) == 0)
            .collect();
        let num_complement = complement_axes.len();
        let num_masks = 1u32 << num_complement;

        // Sum the fluid fraction over ALL 2^{D−k} dual corners; an out-of-bounds corner on
        // an open axis is outside the domain (a wall incidence) and contributes 0. Dividing
        // by the full corner count — not the survivor count — is what reproduces the integer
        // 2^{-b} boundary clip: b walls drop 2^{D−k}·(1 − 2^{-b}) corners to zero.
        let mut sum = R::zero();
        // The graded counterparts: the wetted and the full volume of the in-bounds corners, and
        // their number.
        let mut wet_volume = R::zero();
        let mut full_volume = R::zero();
        let mut corners = R::zero();
        // Whether this edge's dual touches the immersed body (a registered cut/solid corner).
        // The cell-merging floor applies only to body-adjacent edges, so the legitimate
        // out-of-bounds wall clip (e.g. a 2^{-b} corner on a real wall) is never inflated.
        let mut touches_body = false;
        for mask_bits in 0..num_masks {
            // Resolve the base position of the incident top cube for this corner.
            let mut base = position;
            let mut in_bounds = true;
            for (bit_idx, &axis) in complement_axes.iter().enumerate() {
                let dim_len = shape[axis];
                if dim_len == 0 {
                    in_bounds = false;
                    break;
                }
                // Top cubes have every axis active: valid base range is 0..dim_len-1 on an
                // open axis, 0..dim_len (with wrap) on a periodic axis.
                let m_c = (mask_bits >> bit_idx) & 1;
                let b = if m_c == 0 {
                    // Cube on the + side: base = position[axis].
                    if !periodic[axis] && position[axis] >= dim_len - 1 {
                        in_bounds = false;
                        break;
                    } else {
                        position[axis]
                    }
                } else if position[axis] == 0 {
                    // Cube on the − side: base = position[axis] − 1.
                    if periodic[axis] {
                        dim_len - 1
                    } else {
                        in_bounds = false;
                        break;
                    }
                } else {
                    position[axis] - 1
                };
                base[axis] = b;
            }
            if in_bounds {
                let frac = self.top_cell_fluid_fraction(complex, base);
                // An unregistered fluid corner reports exactly 1; anything less is a registered
                // cut/solid corner, i.e. the body.
                if frac < R::one() {
                    touches_body = true;
                }
                sum += frac;
                if let Some(lengths) = geom.edge_lengths() {
                    let volume = per_edge_corner_product(
                        complex,
                        lengths,
                        &position,
                        &complement_axes,
                        mask_bits,
                    )
                    .expect("a per-edge metric holds one length per lattice edge");
                    wet_volume += frac * volume;
                    full_volume += volume;
                    corners += R::one();
                }
            }
        }

        let mut divisor = R::zero();
        for _ in 0..num_masks {
            divisor += R::one();
        }
        let fraction = if full_volume > R::zero() {
            wet_volume / full_volume * (corners / divisor)
        } else {
            sum / divisor
        };

        // Cell-merging floor: a free (non-zero) body-adjacent dual fraction is inflated to
        // `min_fraction`, so a sliver edge dual cannot collapse the time step. A fully-dry (`0`)
        // edge stays `0` — it is interior-solid, pinned by the no-slip set and dropped from the
        // dynamics. Pure wall edges (`touches_body == false`) keep their exact `2^{-b}` clip.
        if let Some(a) = self.min_fluid_fraction
            && touches_body
            && fraction > R::zero()
            && fraction < a
        {
            return a;
        }
        fraction
    }
}

/// The point of a cut cell at which its wall condition holds.
struct WallPoint<const D: usize, R: RealField> {
    /// The base position of the cell.
    base: [usize; D],
    /// The point in unit coordinates of the cell.
    local: [R; D],
    /// The unit normal of the wall, or zero when the cell holds walls that face each other.
    normal: [R; D],
    /// The sides of the cell, relative to the shortest.
    sides: [R; D],
}

/// The position of `x` between the grid lines `i` and `i + 1` of one axis, as a fraction of their
/// distance.
///
/// # Errors
/// `TopologyError::InvalidInput` when `x` lies outside that side by more than rounding.
fn unit_coordinate<R: RealField>(x: R, nodes: &[R], i: usize) -> Result<R, TopologyError> {
    let (lo, hi) = (nodes[i], nodes[i + 1]);
    let t = (x - lo) / (hi - lo);
    // A coordinate is rounded relative to the extent of the grid, not to the side.
    let slack = R::epsilon().sqrt() + R::epsilon() * nodes[nodes.len() - 1] / (hi - lo);
    if t >= R::zero() - slack && t <= R::one() + slack {
        Ok(t.clamp(R::zero(), R::one()))
    } else {
        Err(TopologyError::InvalidInput(
            "a cut-face fragment has its centroid outside its cell",
        ))
    }
}

/// The side lengths of the cell at `base`, relative to the shortest. A graded side is read on the
/// axis, where the grid lines take it from.
fn relative_sides<const D: usize, R: RealField, S: SignatureMarker>(
    geom: &CubicalReggeGeometry<D, R, S>,
    complex: &LatticeComplex<D, R>,
    base: &[usize; D],
) -> [R; D] {
    let sides: [R; D] = core::array::from_fn(|a| {
        let mut on_axis = [0; D];
        on_axis[a] = base[a];
        geom.axis_length_at_position(complex, on_axis, a)
    });
    let shortest = sides
        .iter()
        .fold(sides[0], |m, &h| if h < m { h } else { m });
    sides.map(|h| h / shortest)
}

/// The row `dir · u(x) = 0` at the point `x` of a cut cell, on the edge integrals of the cell,
/// scaled by its shortest side.
///
/// The component `uᵢ` is known at the midpoints of the edges along axis `i`. It is interpolated
/// multilinearly across the other axes, and carried from the midpoint to `x` along axis `i` with
/// `∂ᵢuᵢ = nᵢ aᵢ`. Here `a = ∂u/∂n`: a velocity that vanishes on the wall varies along the normal
/// alone, `∂ⱼuᵢ = nⱼ aᵢ`, and as `a` is normal to `n`, `aᵢ = Σⱼ nⱼ (∂ⱼuᵢ − ∂ᵢuⱼ)`, which the
/// circulation of the cell determines.
fn constraint_row<const D: usize, R: RealField>(
    complex: &LatticeComplex<D, R>,
    point: &WallPoint<D, R>,
    dir: &[R; D],
    row_weight: R,
    kind: CutConstraintKind,
) -> CutFaceConstraint<R> {
    let WallPoint {
        base,
        local,
        normal,
        sides,
    } = point;
    let shape = complex.shape();
    let periodic = complex.periodic();
    let half = R::one() / (R::one() + R::one());
    // The factor of `aᵢ` in the row.
    let shift: [R; D] = core::array::from_fn(|i| dir[i] * normal[i] * (local[i] - half) * sides[i]);

    let mut entries: Vec<(usize, R)> = Vec::new();
    for i in 0..D {
        let perp: Vec<usize> = (0..D).filter(|&c| c != i).collect();
        for corner in 0..1usize << perp.len() {
            let upper = |bit: usize| (corner >> bit) & 1 == 1;
            let factor = |bit: usize| {
                let x = local[perp[bit]];
                if upper(bit) { x } else { R::one() - x }
            };
            let mut q = *base;
            let mut value = dir[i];
            for (bit, &c) in perp.iter().enumerate() {
                value *= factor(bit);
                if upper(bit) {
                    q[c] += 1;
                    if periodic[c] && q[c] == shape[c] {
                        q[c] = 0;
                    }
                }
            }
            for (bit, &j) in perp.iter().enumerate() {
                let slope = (0..perp.len())
                    .filter(|&other| other != bit)
                    .fold(R::one(), |w, other| w * factor(other));
                let term = (shift[i] * normal[j] - shift[j] * normal[i]) * slope / sides[j];
                if upper(bit) {
                    value += term;
                } else {
                    value -= term;
                }
            }
            if value != R::zero() {
                entries.push((complex.edge_index(q, i), value / sides[i]));
            }
        }
    }
    CutFaceConstraint::new(entries, R::zero(), row_weight, kind)
}

/// The `D − 1` orthonormal wall tangents complementing a unit normal `n̂`: Gram–Schmidt over the
/// standard basis, skipping directions that collapse against the normal or earlier tangents. For
/// `D = 2` this is the single in-plane perpendicular; for `D = 3`, two tangents spanning the wall.
fn wall_tangents<const D: usize, R: RealField>(n_hat: &[R; D]) -> Vec<[R; D]> {
    let mut frame: Vec<[R; D]> = vec![*n_hat];
    for axis in 0..D {
        if frame.len() == D {
            break;
        }
        let mut v = [R::zero(); D];
        v[axis] = R::one();
        // The first pass leaves an error of `ε / |residual|` along the frame; the second removes
        // it.
        if orthonormalize(&mut v, &frame) {
            orthonormalize(&mut v, &frame);
            frame.push(v);
        }
    }
    frame.split_off(1)
}

/// The normal and tangential directions of a cell whose fragments face each other: an orthonormal
/// basis of the span of the fragments' tangents, and the normal they share when that span is not
/// the whole space.
fn opposed_wall_frame<const D: usize, R: RealField>(
    fragments: &[CutFaceFragment<D, R>],
) -> (Vec<[R; D]>, Vec<[R; D]>) {
    let mut normals: Vec<[R; D]> = Vec::new();
    let mut tangents: Vec<[R; D]> = Vec::new();
    for f in fragments.iter().filter(|f| f.area() > R::zero()) {
        let mut n = *f.outward_normal();
        if !orthonormalize(&mut n, &[]) {
            continue;
        }
        for mut t in wall_tangents(&n) {
            if tangents.len() < D && orthonormalize(&mut t, &tangents) {
                orthonormalize(&mut t, &tangents);
                tangents.push(t);
            }
        }
        if normals.is_empty() {
            normals.push(n);
        }
    }
    if tangents.len() == D {
        normals.clear();
    }
    (normals, tangents)
}

/// Remove from `v` its components along the orthonormal `frame` and scale the residual to unit
/// length. Returns `false`, leaving the residual unscaled, when cancellation leaves too little of
/// it to carry a direction.
fn orthonormalize<const D: usize, R: RealField>(v: &mut [R; D], frame: &[[R; D]]) -> bool {
    for f in frame {
        let mut dot = R::zero();
        for d in 0..D {
            dot += v[d] * f[d];
        }
        for d in 0..D {
            v[d] -= dot * f[d];
        }
    }
    let mut norm_sq = R::zero();
    for &c in v.iter() {
        norm_sq += c * c;
    }
    if norm_sq <= R::epsilon() {
        return false;
    }
    let inv = R::one() / norm_sq.sqrt();
    for c in v.iter_mut() {
        *c *= inv;
    }
    true
}
