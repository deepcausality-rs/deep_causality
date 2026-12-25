/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! 2D Delaunay triangulation via the Bowyer-Watson algorithm.
//!
//! Sibling to [`super::op_triangulate`] (Vietoris-Rips). Both methods coexist;
//! callers pick by use case:
//!
//! - **`PointCloud::triangulate(radius)`** — Vietoris-Rips clique complex.
//!   Right for TDA (persistent homology, Euler characteristic). Produces
//!   non-manifold complexes on dense planar inputs (e.g. all four corners of
//!   a unit square at radius √2 yield four overlapping triangles).
//!
//! - **`PointCloud::triangulate_delaunay()`** — 2D Delaunay triangulation
//!   (this module). Right for DEC (Hodge ⋆, codifferential, Laplacian,
//!   `Manifold::hodge_decompose`). The returned `SimplicialComplex<T>`
//!   satisfies the manifold-property check for any non-degenerate planar
//!   input.
//!
//! The Hodge ⋆ operators on the returned complex are populated lazily on
//! first access via [`crate::SimplicialComplex::hodge_star_operators`], the
//! same path used by Vietoris-Rips post-`harden-simplicial-hodge-degeneracy-
//! detection`.

use super::op_triangulate::{ambient_dim, find_duplicate_points, largest_extent};
use super::planar_predicates::{in_circumcircle, side_of_line};
use crate::utils::unit_scale::normalize_points;
use crate::{PointCloud, Simplex, SimplicialComplex, Skeleton, TopologyError};
use deep_causality_linear::CsrMatrix;
use deep_causality_num::{Float, FromPrimitive, Zero, lift};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::iter::Sum;

/// Twice the signed area of the triangle `(a, b, c)`.
fn twice_area<T: Float>(a: [T; 2], b: [T; 2], c: [T; 2]) -> T {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Whether twice the area of the triangle `(a, b, c)` is at most `tol` times its longest edge times
/// the larger of that edge and `extent`, the size of the cloud.
///
/// Rounding moves the points by a multiple of ε times the size of the cloud, so three points of a
/// line span a height of that order whatever their distances are. The bound is also at least
/// `tol` times the square of the longest edge, so a triangle above it with `tol = 200·ε` has a
/// Hodge star.
fn is_flat<T: Float>(points: [[T; 2]; 3], extent: T, tol: T) -> bool {
    let [a, b, c] = points;
    let length = |p: [T; 2], q: [T; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
    let longest = length(a, b).max(length(b, c)).max(length(c, a));
    twice_area(a, b, c).abs() <= tol * longest * longest.max(extent)
}

/// A planar triangulation under construction, closed by ghost triangles.
///
/// `apex[(u, v)] = w` for each directed edge of each counter-clockwise triangle `(u, v, w)`, so
/// the triangle across the edge is found at `(v, u)`. A ghost triangle joins a hull edge to the
/// vertex at infinity, `ghost`, and has the exterior on the left of its finite edge. Every edge
/// therefore has a triangle on both sides.
struct GhostTriangulation<'a, T> {
    coords: &'a [T],
    ghost: usize,
    apex: BTreeMap<(usize, usize), usize>,
}

impl<T> GhostTriangulation<'_, T>
where
    T: Float + FromPrimitive + Copy,
{
    fn point(&self, i: usize) -> [T; 2] {
        [self.coords[i * 2], self.coords[i * 2 + 1]]
    }

    fn add(&mut self, [u, v, w]: [usize; 3]) {
        self.apex.insert((u, v), w);
        self.apex.insert((v, w), u);
        self.apex.insert((w, u), v);
    }

    fn remove(&mut self, [u, v, w]: [usize; 3]) {
        self.apex.remove(&(u, v));
        self.apex.remove(&(v, w));
        self.apex.remove(&(w, u));
    }

    /// Whether the circumcircle of `t` strictly contains the point `i`.
    ///
    /// The circle of a ghost triangle is the open half-plane outside its hull edge.
    fn circle_contains(&self, t: [usize; 3], i: usize) -> bool {
        let p = self.point(i);
        match t.iter().position(|&v| v == self.ghost) {
            Some(g) => {
                let (a, b) = (self.point(t[(g + 1) % 3]), self.point(t[(g + 2) % 3]));
                side_of_line(a, b, p) == Ordering::Greater
            }
            None => in_circumcircle(self.point(t[0]), self.point(t[1]), self.point(t[2]), p),
        }
    }

    /// Inserts the point `i` (Bowyer-Watson). Returns `false` when no circumcircle contains it,
    /// which happens only for a point with a coordinate that is not a number.
    ///
    /// The triangles whose circumcircle strictly contains `i` form a connected cavity without a
    /// vertex inside, and no edge of its rim has `i` on its outer side. The cavity is collected
    /// outwards from one of its triangles and replaced by the fan from `i` to the rim. A point on a
    /// hull edge leaves a triangle of area zero on that edge, which `peel_hull` removes.
    fn insert(&mut self, i: usize) -> bool {
        let first = self
            .apex
            .iter()
            .map(|(&(u, v), &w)| [u, v, w])
            .find(|&t| self.circle_contains(t, i));
        let Some(t) = first else {
            return false;
        };
        self.remove(t);
        let mut open = vec![(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
        let mut rim = Vec::new();
        while let Some((u, v)) = open.pop() {
            match self.apex.get(&(v, u)) {
                Some(&x) if self.circle_contains([v, u, x], i) => {
                    self.remove([v, u, x]);
                    open.push((u, x));
                    open.push((x, v));
                }
                _ => rim.push([u, v, i]),
            }
        }
        rim.into_iter().for_each(|t| self.add(t));
        true
    }

    /// Removes the triangles on the hull that are flat to within `tol` for a cloud of size
    /// `extent`.
    ///
    /// Collinear points on the hull carry rounding errors, and the exact hull then spans slivers
    /// between them. Removing one from its hull edge exposes its third vertex, which stays a
    /// vertex of the triangles further in.
    fn peel_hull(&mut self, extent: T, tol: T) {
        let ghost = self.ghost;
        let mut hull: Vec<(usize, usize)> = self
            .apex
            .iter()
            .filter(|&(_, &w)| w == ghost)
            .map(|(&(v, u), _)| (u, v))
            .collect();
        while let Some((u, v)) = hull.pop() {
            let w = self.apex[&(u, v)];
            let points = [u, v, w].map(|i| self.point(i));
            let on_hull = self.apex.contains_key(&(w, ghost));
            if !on_hull && is_flat(points, extent, tol) {
                self.remove([u, v, w]);
                self.remove([v, u, ghost]);
                self.add([w, u, ghost]);
                self.add([v, w, ghost]);
                hull.push((u, w));
                hull.push((w, v));
            }
        }
    }

    /// The finite triangles, each once with its vertices in ascending order, sorted.
    fn finite_triangles(&self) -> Vec<[usize; 3]> {
        self.apex
            .iter()
            .filter(|&(&(u, v), &w)| u < v.min(w) && v.max(w) < self.ghost)
            .map(|(&(u, v), &w)| [u, v.min(w), v.max(w)])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

/// The first point off the line through points 0 and 1, with the side of `0 → 1` it lies on, or
/// `None` when the input is collinear.
///
/// A point counts as on the line when the triangle it spans with points 0 and 1 is flat to within
/// `tol` for a cloud of size `extent`.
///
/// Assumes `n >= 3` and that the first two points are distinct (the
/// duplicate-point check at the top of `triangulate_delaunay` enforces this).
fn first_off_line<T>(coords: &[T], n: usize, extent: T, tol: T) -> Option<(usize, Ordering)>
where
    T: Float + FromPrimitive + Copy,
{
    let point = |k: usize| [coords[k * 2], coords[k * 2 + 1]];
    let (a, b) = (point(0), point(1));
    (2..n).find_map(|k| {
        let side = side_of_line(a, b, point(k));
        let off = !is_flat([a, b, point(k)], extent, tol) && side != Ordering::Equal;
        off.then_some((k, side))
    })
}

impl<T, D> PointCloud<T, D>
where
    T: Float + Sum + FromPrimitive + Zero + PartialOrd + Copy,
{
    /// Builds a 2D Delaunay triangulation of the point cloud via the Bowyer-
    /// Watson algorithm. The returned `SimplicialComplex<T>` is manifold-
    /// respecting: oriented, satisfying the link condition, with no
    /// overlapping interior simplices. It is drop-in compatible with
    /// [`crate::Manifold::with_metric`] and every downstream DEC operator
    /// (`hodge_star`, `codifferential`, `laplacian`, `hodge_decompose`).
    ///
    /// The Hodge ⋆ operators are populated lazily on first access via
    /// [`crate::SimplicialComplex::hodge_star_operators`], the same path
    /// Vietoris-Rips uses post-`harden-simplicial-hodge-degeneracy-detection`.
    ///
    /// # Preconditions
    ///
    /// 1. The `points` tensor must be rank 2 with ambient dimension 2
    ///    (`self.points.shape() == [n, 2]`). `PointCloud::new` accepts any
    ///    rank, so both halves are checked here.
    /// 2. At least 3 input points.
    /// 3. No duplicate input points (within `T::epsilon() * max_extent`).
    /// 4. Input points must not all be collinear: some point must lie farther
    ///    from the line through the first two than `T::epsilon() * 100` times
    ///    the size of the cloud. For `BFloat16` the factor is `√ε`, and this
    ///    holds for the multiples of `ε` below as well.
    ///
    /// Cocircular inputs (e.g. the four corners of the unit square on the
    /// unit circle) are accepted with a deterministic tiebreak: the
    /// cocircular sub-quadrilateral receives whichever diagonal the
    /// Bowyer-Watson insertion order produces first.
    ///
    /// # Errors
    ///
    /// Returns `Err(TopologyError::PointCloudError(_))` for any precondition
    /// violation. Discriminating messages cover each rejection class.
    ///
    /// # Robustness
    ///
    /// The in-circle and orientation predicates return exact signs (Shewchuk
    /// 1997), so nearly cocircular and nearly collinear points are resolved
    /// consistently. Hull triangles whose height over their longest edge is at
    /// most `T::epsilon() * 200` times the size of the cloud are removed: they
    /// are the slivers that rounding leaves between collinear hull points. The
    /// size of the cloud is its largest axis-aligned extent, so the result does
    /// not depend on the unit of length.
    ///
    /// Every other triangle of the Delaunay triangulation is kept. The Hodge ⋆
    /// rejects one that is flat relative to its own longest edge when it is
    /// first accessed. Such a triangle has two vertices closer together than
    /// `T::epsilon() * 800` times its circumradius: they are close to being
    /// duplicates, or the triangle lies along the hull.
    pub fn triangulate_delaunay(&self) -> Result<SimplicialComplex<T>, TopologyError> {
        // 1. Degeneracy guards
        let n = self.len();
        if n == 0 {
            return Err(TopologyError::PointCloudError(
                "triangulate_delaunay: empty point cloud".to_string(),
            ));
        }
        let dim = ambient_dim(self.points.shape(), "triangulate_delaunay")?;
        if dim != 2 {
            return Err(TopologyError::PointCloudError(format!(
                "triangulate_delaunay requires 2D ambient (D == 2), got D == {}",
                dim
            )));
        }
        if n < 3 {
            return Err(TopologyError::PointCloudError(format!(
                "triangulate_delaunay requires at least 3 points, got {}",
                n
            )));
        }
        // The predicates see the points from nearby and in a unit of length that keeps their
        // products in range.
        let mut coords = self.points.as_slice().to_vec();
        normalize_points(&mut coords, 2);
        let coords = coords.as_slice();
        if let Some((i, j)) = find_duplicate_points(coords, n, 2) {
            return Err(TopologyError::PointCloudError(format!(
                "triangulate_delaunay: duplicate point at index {} matches index {}",
                i, j
            )));
        }
        // √ε is the smaller one for a scalar of few digits, where 100·ε is close to one.
        let tol = (T::epsilon() * lift::<T>(100.0)).min(T::epsilon().sqrt());
        let extent = largest_extent(coords, n, 2);
        let Some((third, side)) = first_off_line(coords, n, extent, tol) else {
            return Err(TopologyError::PointCloudError(
                "triangulate_delaunay requires non-collinear input".to_string(),
            ));
        };

        // 2. Seed with one triangle and the three ghost triangles outside it.
        let (s0, s1) = match side {
            Ordering::Less => (1, 0),
            _ => (0, 1),
        };
        let mut triangulation = GhostTriangulation {
            coords,
            ghost: n,
            apex: BTreeMap::new(),
        };
        for t in [[s0, s1, third], [s1, s0, n], [third, s1, n], [s0, third, n]] {
            triangulation.add(t);
        }

        // 3. Insert the remaining points in input order.
        for i in (2..n).filter(|&i| i != third) {
            if !triangulation.insert(i) {
                return Err(TopologyError::PointCloudError(format!(
                    "triangulate_delaunay: point at index {i} has a coordinate that is not a number"
                )));
            }
        }

        // 4. Drop the ghost triangles and the slivers along the hull.
        triangulation.peel_hull(extent, tol + tol);
        let triangles = triangulation.finite_triangles();

        // 5. Build the 0-, 1-, and 2-skeletons.
        let zero_simplices: Vec<Simplex> = (0..n).map(|i| Simplex::new(vec![i])).collect();
        let zero_skeleton = Skeleton::new(0, zero_simplices);

        let mut edge_set: BTreeSet<(usize, usize)> = BTreeSet::new();
        for &[a, b, c] in &triangles {
            edge_set.extend([(a, b), (a, c), (b, c)]);
        }
        let one_simplices: Vec<Simplex> = edge_set
            .iter()
            .map(|&(a, b)| Simplex::new(vec![a, b]))
            .collect();
        let one_skeleton = Skeleton::new(1, one_simplices);

        let two_simplices: Vec<Simplex> =
            triangles.iter().map(|t| Simplex::new(t.to_vec())).collect();
        let two_skeleton = Skeleton::new(2, two_simplices);

        let skeletons = vec![zero_skeleton, one_skeleton, two_skeleton];

        // 6. Build boundary operators (same convention as
        //    `op_triangulate.rs`).
        let max_dim = skeletons.len() - 1;
        let mut boundary_ops = Vec::new();
        for k in 0..max_dim {
            let rows = skeletons[k].simplices.len();
            let cols = skeletons[k + 1].simplices.len();
            let mut triplets = Vec::new();
            for (col, simplex) in skeletons[k + 1].simplices.iter().enumerate() {
                for i in 0..=(k + 1) {
                    let mut face_verts = simplex.vertices.clone();
                    face_verts.remove(i);
                    let face = Simplex::new(face_verts);
                    if let Some(row) = skeletons[k].get_index(&face) {
                        let sign = if i % 2 == 0 { 1 } else { -1 };
                        triplets.push((row, col, sign));
                    }
                }
            }
            boundary_ops.push(CsrMatrix::from_triplets(rows, cols, &triplets).unwrap());
        }

        // 7. Coboundary operators (transpose of boundary).
        let coboundary_ops: Vec<_> = boundary_ops.iter().map(|b| b.transpose()).collect();

        // 8. Construct via `with_geometry`. The Hodge ⋆ operators populate
        //    lazily on first access via
        //    `SimplicialComplex::hodge_star_operators()`.
        Ok(SimplicialComplex::with_geometry(
            skeletons,
            boundary_ops,
            coboundary_ops,
            self.points.as_slice().to_vec(),
            2,
        ))
    }
}
