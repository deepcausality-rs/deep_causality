/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Utility functions for Manifold validation and analysis.

use crate::SimplicialComplex;
use crate::traits::chain_complex::ChainComplex;

/// Checks if the simplicial complex is oriented.
///
/// Every codimension-1 face lies in at most two top simplices, and two top simplices sharing a
/// face induce opposite orientations on it.
pub(crate) fn is_oriented<T: deep_causality_algebra::RealField>(
    complex: &SimplicialComplex<T>,
) -> bool {
    let max_dim = complex.max_simplex_dimension();
    if max_dim == 0 {
        return true; // Points are oriented
    }

    // Route through ChainComplex::boundary_matrix(max_dim) — Cow::Borrowed on SimplicialComplex.
    let boundary_cow = ChainComplex::boundary_matrix(complex, max_dim);
    let boundary_op: &deep_causality_linear::CsrMatrix<i8> = &boundary_cow;
    let rows = boundary_op.shape().0;
    if rows == 0 {
        return true;
    }
    let row_indices = boundary_op.row_indices();
    let values = boundary_op.values();

    for r in 0..rows {
        let start = row_indices[r];
        let end = row_indices[r + 1];
        if end - start > 2 {
            return false;
        }
        let mut sum: i8 = 0;
        for &val in &values[start..end] {
            sum += val;
        }

        if sum.abs() > 1 {
            return false;
        }
    }
    true
}

/// Checks if the simplicial complex satisfies the link condition for manifolds.
pub(crate) fn satisfies_link_condition<T: deep_causality_algebra::RealField>(
    complex: &SimplicialComplex<T>,
) -> bool {
    let max_dim = complex.max_simplex_dimension();
    if max_dim == 0 {
        return true; // 0-manifold (points) satisfies link condition trivially
    }

    let vertices = complex
        .skeletons
        .first()
        .map(|s| s.simplices.as_slice())
        .unwrap_or_default();
    let sphere_chi = 1 + if (max_dim - 1).is_multiple_of(2) {
        1
    } else {
        -1
    };
    let disk_chi = 1;

    // Vertices are named by their label, which need not equal their position in the skeleton.
    for vertex in vertices.iter().flat_map(|s| &s.vertices) {
        let mut link_chi: isize = 0;

        for skeleton in &complex.skeletons {
            let dim = skeleton.dim;
            if dim == 0 {
                continue;
            }

            for simplex in &skeleton.simplices {
                if simplex.vertices.contains(vertex) {
                    let term = if (dim - 1) % 2 == 0 { 1 } else { -1 };
                    link_chi += term;
                }
            }
        }

        if link_chi != sphere_chi && link_chi != disk_chi {
            return false;
        }
    }

    true
}

/// Checks if the simplicial complex has a boundary.
#[allow(dead_code)]
pub(crate) fn has_boundary<T: deep_causality_algebra::RealField>(
    complex: &SimplicialComplex<T>,
) -> bool {
    let max_dim = complex.max_simplex_dimension();
    if max_dim == 0 {
        return false; // Points don't have boundary in this context
    }

    // Route through ChainComplex::boundary_matrix(max_dim) — Cow::Borrowed on SimplicialComplex.
    let boundary_cow = ChainComplex::boundary_matrix(complex, max_dim);
    let boundary_op: &deep_causality_linear::CsrMatrix<i8> = &boundary_cow;
    let rows = boundary_op.shape().0;
    if rows == 0 {
        return false;
    }
    let row_indices = boundary_op.row_indices();

    for r in 0..rows {
        let start = row_indices[r];
        let end = row_indices[r + 1];
        let count = end - start;

        if count == 1 {
            return true;
        }
    }
    false
}
