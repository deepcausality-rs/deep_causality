/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::RealField;
use deep_causality_metric::Metric;
use deep_causality_tensor::CausalTensor;

use crate::utils::unit_scale::normalize;
use crate::{Simplex, SimplicialComplex, TopologyError, TopologyErrorEnum};

mod curvature;
mod gram;
mod has_hodge_star;

use gram::{Gram, shortest_tree};

#[derive(Debug, Clone, PartialEq)]
pub struct ReggeGeometry<R: RealField> {
    // Lengths of the 1-simplices (Edges)
    pub(crate) edge_lengths: CausalTensor<R>,
}

impl<R> ReggeGeometry<R>
where
    R: RealField,
{
    pub fn new(edge_lengths: CausalTensor<R>) -> Self {
        ReggeGeometry { edge_lengths }
    }

    /// The metric signature of a simplex, read from its edge lengths.
    ///
    /// The signature counts the positive, negative and vanishing directions of the Gram matrix of
    /// the edge vectors. The lengths of a Euclidean simplex give positive directions only; lengths
    /// that no Euclidean simplex has give negative ones.
    ///
    /// A direction counts as vanishing when a rounding of the edge lengths can change its sign.
    /// Each direction is held against the rounding of the edges that determine it, so a simplex
    /// much shorter along one axis than along another keeps its full rank, and the unit of length
    /// does not matter.
    ///
    /// # Arguments
    /// * `complex` - The simplicial complex containing the simplex
    /// * `grade` - The dimension of the simplex
    /// * `index` - The index of the simplex within its skeleton
    ///
    /// # Returns
    /// The metric signature derived from edge length geometry.
    ///
    /// # Panics
    /// When the complex has no edge between two vertices of the simplex, and when the length of
    /// one is infinite or not a number.
    pub fn metric_at(&self, complex: &SimplicialComplex<R>, grade: usize, index: usize) -> Metric {
        // 1. Retrieve the simplex
        let simplex = &complex.skeletons[grade].simplices[index];
        let n_vertices = simplex.vertices.len();

        // For 0-simplices (vertices), no meaningful metric
        if n_vertices <= 1 {
            return Metric::Euclidean(0);
        }

        // 2. The lengths between its vertices, in a unit that keeps their squares in range
        let lengths = self
            .normalized_lengths(complex, &simplex.vertices)
            .unwrap_or_else(|e| match e.0 {
                TopologyErrorEnum::SimplexNotFound => panic!("Edge not found in 1-skeleton"),
                _ => panic!("metric_at: {e}"),
            });

        // 3. Compute the signature from the Gram matrix
        let (p, q, r) = signature(&lengths);

        // 4. Return the appropriate metric
        Metric::from_signature(p, q, r)
    }

    /// Returns a Euclidean metric for a specific simplex without computing signature.
    ///
    /// This is a fast fallback for cases where the geometry is known to be Euclidean
    /// (e.g., standard triangulations in Euclidean space).
    ///
    /// # Arguments
    /// * `grade` - The dimension of the simplex (determines metric dimension)
    ///
    /// # Returns
    /// A Euclidean metric of the specified dimension.
    pub fn euclidean_metric_at(&self, grade: usize) -> Metric {
        Metric::Euclidean(grade)
    }

    /// The distances between all pairs of `vertices` as a symmetric matrix, scaled by the power of
    /// two that brings the longest into `[1, 2)`.
    fn normalized_lengths(
        &self,
        complex: &SimplicialComplex<R>,
        vertices: &[usize],
    ) -> Result<Vec<Vec<R>>, TopologyError> {
        let n = vertices.len();
        let mut lengths = vec![R::zero(); n * n];
        for i in 0..n {
            for j in (i + 1)..n {
                let length = self.get_edge_length(complex, vertices[i], vertices[j])?;
                lengths[i * n + j] = length;
                lengths[j * n + i] = length;
            }
        }
        normalize(&mut lengths);
        Ok(lengths.chunks(n).map(<[R]>::to_vec).collect())
    }

    /// The length of the edge between `u` and `v`.
    ///
    /// # Errors
    /// `SimplexNotFound` when the complex has no such edge, and `ManifoldError` when its length is
    /// not finite.
    fn get_edge_length(
        &self,
        complex: &SimplicialComplex<R>,
        u: usize,
        v: usize,
    ) -> Result<R, TopologyError> {
        let edge = Simplex {
            vertices: if u < v { vec![u, v] } else { vec![v, u] },
        };
        if let Some(idx) = complex.skeletons[1].get_index(&edge) {
            let length = self.edge_lengths.as_slice()[idx];
            if length.is_finite() {
                return Ok(length);
            }
            Err(TopologyError::ManifoldError(format!(
                "The edge lengths belong to no Euclidean simplex: the one between the vertices \
                 {u} and {v} is not finite"
            )))
        } else {
            Err(TopologyError::SimplexNotFound())
        }
    }
}

/// The metric signature `(p, q, r)` of the simplex with these distances between its vertices:
/// the numbers of positive, negative and vanishing directions of its Gram matrix.
fn signature<R: RealField>(lengths: &[Vec<R>]) -> (usize, usize, usize) {
    let length = |a: usize, b: usize| lengths[a][b];
    Gram::new(&shortest_tree(lengths.len(), length), length).inertia()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The inertia of a matrix with this diagonal and one value next to it, entered as a Gram
    /// matrix through the distances of the vertices from an origin and from each other.
    fn inertia_of_tridiagonal(diagonal: &[f64], off_diagonal: f64) -> (usize, usize, usize) {
        let entry = |i: usize, j: usize| match i.abs_diff(j) {
            0 => diagonal[i],
            1 => off_diagonal,
            _ => 0.0,
        };
        // Vertex 0 is the origin and vertex i + 1 the head of vector i.
        let length = |a: usize, b: usize| match (a.min(b), a.max(b)) {
            (a, b) if a == b => 0.0,
            (0, b) => entry(b - 1, b - 1).sqrt(),
            (a, b) => {
                (entry(a - 1, a - 1) + entry(b - 1, b - 1) - 2.0 * entry(a - 1, b - 1)).sqrt()
            }
        };
        let edges: Vec<_> = (0..diagonal.len()).map(|i| (0, i + 1)).collect();
        Gram::new(&edges, length).inertia()
    }

    #[test]
    fn test_signature_equilateral_triangle() {
        let lengths = vec![
            vec![0.0, 1.0, 1.0],
            vec![1.0, 0.0, 1.0],
            vec![1.0, 1.0, 0.0],
        ];
        assert_eq!(signature(&lengths), (2, 0, 0));
    }

    #[test]
    fn test_signature_tetrahedron() {
        let lengths: Vec<Vec<f64>> = (0..4)
            .map(|i| (0..4).map(|j| if i == j { 0.0 } else { 1.0 }).collect())
            .collect();
        assert_eq!(signature(&lengths), (3, 0, 0));
    }

    #[test]
    fn test_inertia_of_the_identity() {
        assert_eq!(inertia_of_tridiagonal(&[1.0, 1.0], 0.0), (2, 0, 0));
    }

    /// Tridiagonal matrices whose eigenvalues are known in closed form.
    #[test]
    fn test_inertia_of_known_spectra() {
        // Eigenvalues 1 and 6.
        assert_eq!(inertia_of_tridiagonal(&[5.0, 2.0], 2.0), (2, 0, 0));
        // Eigenvalues 3 − √3, 3 and 3 + √3.
        assert_eq!(inertia_of_tridiagonal(&[2.0, 3.0, 4.0], 1.0), (3, 0, 0));
        // The path graph on four vertices: 2 − 2·cos(kπ/5).
        assert_eq!(inertia_of_tridiagonal(&[2.0; 4], -1.0), (4, 0, 0));
        // Diagonal d and neighbours −1 give d − 2·cos(kπ/5), so 1.618 and 0.618 are crossed.
        assert_eq!(inertia_of_tridiagonal(&[1.7; 4], -1.0), (4, 0, 0));
        assert_eq!(inertia_of_tridiagonal(&[1.0; 4], -1.0), (3, 1, 0));
        assert_eq!(inertia_of_tridiagonal(&[0.5; 4], -1.0), (2, 2, 0));
    }

    /// Entries of very different size: each block keeps its own signature.
    #[test]
    fn test_inertia_of_separated_scales() {
        let small = 1e-20;
        let gram = Gram {
            value: vec![
                vec![1.0, 0.0, 0.0],
                vec![0.0, small, 2.0 * small],
                vec![0.0, 2.0 * small, small],
            ],
            bound: vec![
                vec![1e-16, 0.0, 0.0],
                vec![0.0, 1e-16 * small, 1e-16 * small],
                vec![0.0, 1e-16 * small, 1e-16 * small],
            ],
        };
        // The small block has the eigenvalues 3 and −1 in units of `small`.
        assert_eq!(gram.inertia(), (2, 1, 0));
    }

    /// Two null vectors with a product of one span a plane of signature (1, 1).
    #[test]
    fn test_inertia_without_any_square() {
        for product in [1.0, -1.0] {
            let gram = Gram {
                value: vec![vec![0.0, product], vec![product, 0.0]],
                bound: vec![vec![1e-16; 2]; 2],
            };
            assert_eq!(gram.inertia(), (1, 1, 0));
        }
    }
}
