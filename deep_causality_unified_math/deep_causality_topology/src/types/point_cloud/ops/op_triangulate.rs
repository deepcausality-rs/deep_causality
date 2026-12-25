/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::utils::unit_scale::{normalize_points, scale};
use crate::{PointCloud, Simplex, SimplicialComplex, Skeleton, TopologyError};
use deep_causality_linear::CsrMatrix;
use std::collections::BTreeSet;

use deep_causality_num::{Float, Zero};
use std::iter::Sum;

fn euclidean_distance<T>(p1: &[T], p2: &[T]) -> T
where
    T: Float + Sum,
{
    p1.iter()
        .zip(p2.iter())
        .map(|(&a, &b)| (a - b).powi(2))
        .sum::<T>()
        .sqrt()
}

/// The largest axis-aligned bounding-box extent of the points, for at least one point.
pub(super) fn largest_extent<T>(coords: &[T], num_points: usize, dim: usize) -> T
where
    T: Float,
{
    let mut max_extent = T::zero();
    for axis in 0..dim {
        let mut lo = coords[axis];
        let mut hi = coords[axis];
        for i in 1..num_points {
            let v = coords[i * dim + axis];
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
        }
        let span = hi - lo;
        if span > max_extent {
            max_extent = span;
        }
    }
    max_extent
}

/// Returns the first duplicate-input-point pair, or `None` if every pair of
/// distinct indices has Euclidean distance at least `T::epsilon() * max_extent`,
/// where `max_extent` is the largest axis-aligned bounding-box extent of the
/// input coordinates. When `max_extent` is itself zero (all input points
/// coincide), the threshold falls back to `T::epsilon()` so that any zero-
/// distance pair is still detected.
pub(super) fn find_duplicate_points<T>(
    coords: &[T],
    num_points: usize,
    dim: usize,
) -> Option<(usize, usize)>
where
    T: Float + Sum + PartialOrd + Copy,
{
    if num_points < 2 {
        return None;
    }

    let max_extent = largest_extent(coords, num_points, dim);
    let threshold = if max_extent > T::zero() {
        T::epsilon() * max_extent
    } else {
        T::epsilon()
    };

    for i in 0..num_points {
        for j in (i + 1)..num_points {
            let p1 = &coords[i * dim..(i + 1) * dim];
            let p2 = &coords[j * dim..(j + 1) * dim];
            if euclidean_distance(p1, p2) < threshold {
                return Some((i, j));
            }
        }
    }
    None
}

/// Returns the ambient dimension `M` of an `N x M` `points` tensor, or an
/// error naming the rank actually supplied.
///
/// `PointCloud::new` validates emptiness, matching row counts and cursor
/// range; it does not constrain the rank of the `points` tensor, and the
/// `Display` impl deliberately renders a rank-1 cloud. The `N x M` shape
/// contract is therefore established by the triangulation entry points, each
/// of which documents a `TopologyError::PointCloudError` for a precondition
/// violation. `caller` names the entry point in the message.
pub(super) fn ambient_dim(shape: &[usize], caller: &str) -> Result<usize, TopologyError> {
    if shape.len() != 2 {
        return Err(TopologyError::PointCloudError(format!(
            "{}: `points` must be a rank-2 N x M tensor, got rank {} with shape {:?}",
            caller,
            shape.len(),
            shape
        )));
    }
    Ok(shape[1])
}

impl<T, D> PointCloud<T, D>
where
    T: Float + Sum + Zero + PartialOrd + Copy,
{
    /// Builds a Vietoris-Rips simplicial complex from the point cloud at the
    /// given connectivity radius. Two vertices form an edge iff their Euclidean
    /// distance is at most `radius`; higher simplices are built by clique
    /// expansion, capped at the ambient dimension `M`.
    ///
    /// The cap keeps every top cell of a dimension that can carry a volume, which the
    /// geometric operators need. It cuts the clique complex off at grade `M`: Betti
    /// numbers below `M` are those of the clique complex, while the `M`-th one also
    /// counts the cycles that larger cliques would fill, and the Euler characteristic
    /// changes with it. [`Self::triangulate_up_to`] takes the largest dimension as an
    /// argument.
    ///
    /// The returned `SimplicialComplex<T>` carries the input coordinates as
    /// geometric data for lazy Hodge ⋆ population. The Hodge ⋆ vector is not
    /// built here; the first call to
    /// [`SimplicialComplex::hodge_star_operators`] performs the
    /// build. Topological consumers (clique-complex, Euler characteristic,
    /// persistent homology) that never access the Hodge ⋆ surface succeed on
    /// any input geometry, including geometrically-degenerate clique complexes
    /// where the top-dimensional simplices have zero volume. The H1 top-volume
    /// degeneracy rejection surfaces only at the Hodge ⋆ access point.
    ///
    /// # Errors
    ///
    /// Returns `Err(TopologyError::PointCloudError(_))` in three cases:
    ///
    /// 1. **Empty input.** The point cloud contains no points.
    /// 2. **Coordinates that are not `N x M`.** The `points` tensor has a rank
    ///    other than 2, so it carries no ambient dimension to triangulate in.
    ///    `PointCloud::new` accepts any rank, so this entry point establishes
    ///    the shape contract; the message reports the rank it received.
    /// 3. **Duplicate input points.** A pair of input points has Euclidean
    ///    distance below `T::epsilon() * max_extent`, where `max_extent` is the
    ///    largest axis-aligned bounding-box extent. The error message contains
    ///    the substring `"duplicate point"` and references both offending
    ///    indices. Callers must deduplicate input geometry upstream.
    ///
    /// **Degenerate top simplices** (zero-volume k-cliques) are rejected by
    /// [`SimplicialComplex::hodge_star_operators`], not here. Consumers that
    /// require a non-degenerate Hodge ⋆ surface call that accessor and handle
    /// its `Result`; consumers that need only V/E/F-style topological counts
    /// never trigger the rejection.
    ///
    /// All numerical tolerance comparisons scale with `T::epsilon()`. No hard-
    /// coded `f64` literal appears in the rejection logic.
    ///
    /// Every tolerance is relative to the size of the input, so neither the unit of length
    /// nor the distance of the cloud from the origin matters.
    pub fn triangulate(&self, radius: T) -> Result<SimplicialComplex<T>, TopologyError> {
        let dim = ambient_dim(self.points.shape(), "triangulate")?;
        self.triangulate_up_to(radius, dim)
    }

    /// Builds the Vietoris-Rips complex at the given connectivity radius with all
    /// simplices of dimension up to `max_dimension`, which may exceed the ambient
    /// dimension: every set of `k + 1 ≤ max_dimension + 1` points whose pairwise
    /// distances are at most `radius` is a `k`-simplex. Vertices and edges are always
    /// present.
    ///
    /// Betti numbers up to `p` need `max_dimension ≥ p + 1`. The Euler characteristic is
    /// that of the clique complex once `max_dimension` reaches the largest clique, which
    /// `num_points − 1` always does. A clique of `m` points has `2^m − 1` faces, so the
    /// bound also limits the size of the result.
    ///
    /// Simplices above the ambient dimension are combinatorial: they have volume zero, so
    /// [`SimplicialComplex::hodge_star_operators`] rejects a complex that contains one.
    ///
    /// # Errors
    ///
    /// The same as [`Self::triangulate`].
    pub fn triangulate_up_to(
        &self,
        radius: T,
        max_dimension: usize,
    ) -> Result<SimplicialComplex<T>, TopologyError> {
        if self.is_empty() {
            return Err(TopologyError::PointCloudError("Empty Cloud".to_string()));
        }

        let num_points = self.len();
        let dim = ambient_dim(self.points.shape(), "triangulate")?;

        // Distances are compared in a unit of length that keeps their squares in range.
        let mut coords = self.points.as_slice().to_vec();
        let radius = scale(radius, normalize_points(&mut coords, dim));

        if let Some((i, j)) = find_duplicate_points(&coords, num_points, dim) {
            return Err(TopologyError::PointCloudError(format!(
                "triangulate: duplicate point at index {} matches index {} (distance below T::epsilon() * max_extent)",
                i, j
            )));
        }

        // 1. Build 0-Skeleton
        let mut zero_simplices = Vec::with_capacity(num_points);
        for i in 0..num_points {
            zero_simplices.push(Simplex::new(vec![i]));
        }
        let zero_skeleton = Skeleton::new(0, zero_simplices);

        // 2. Build 1-Skeleton (Edges)
        let mut one_simplices = BTreeSet::new();
        let mut adj = vec![vec![false; num_points]; num_points];

        for i in 0..num_points {
            for j in (i + 1)..num_points {
                let p1 = &coords[i * dim..(i + 1) * dim];
                let p2 = &coords[j * dim..(j + 1) * dim];
                if euclidean_distance(p1, p2) <= radius {
                    adj[i][j] = true;
                    adj[j][i] = true;
                    one_simplices.insert(Simplex::new(vec![i, j]));
                }
            }
        }
        let one_skeleton = Skeleton::new(1, one_simplices.into_iter().collect());

        let mut skeletons = vec![zero_skeleton, one_skeleton];

        // 3. Build Higher Skeletons (Clique Expansion) up to the requested dimension.
        let mut k = 2;
        while k <= max_dimension {
            let prev_skel = &skeletons[k - 1];
            if prev_skel.simplices.is_empty() {
                break;
            }

            let mut next_simplices = BTreeSet::new();

            for simplex in &prev_skel.simplices {
                #[allow(clippy::needless_range_loop)]
                for v in 0..num_points {
                    if simplex.contains_vertex(&v) {
                        continue;
                    }
                    if simplex.vertices().iter().all(|&u| adj[u][v]) {
                        let mut new_verts = simplex.vertices().clone();
                        new_verts.push(v);
                        new_verts.sort_unstable();
                        next_simplices.insert(Simplex::new(new_verts));
                    }
                }
            }

            if next_simplices.is_empty() {
                break;
            }
            skeletons.push(Skeleton::new(k, next_simplices.into_iter().collect()));
            k += 1;
        }

        let max_dim = skeletons.len() - 1;

        // 4. Build Boundary Operators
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

        // 5. Build Coboundary Operators (Transpose)
        let coboundary_ops: Vec<_> = boundary_ops.iter().map(|b| b.transpose()).collect();

        // 6. Construct the complex with geometric data; Hodge ⋆ is populated
        // lazily on first access via `SimplicialComplex::hodge_star_operators`.
        Ok(SimplicialComplex::with_geometry(
            skeletons,
            boundary_ops,
            coboundary_ops,
            self.points.as_slice().to_vec(),
            dim,
        ))
    }
}
