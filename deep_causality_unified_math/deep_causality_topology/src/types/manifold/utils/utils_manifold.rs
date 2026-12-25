/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Utility functions for Manifold validation and analysis.

use super::link_shape::{link_shape, vertex_links};
use crate::traits::cell::Cell;
use crate::traits::chain_complex::ChainComplex;
use crate::{Simplex, SimplicialComplex};
use std::collections::HashMap;

/// Checks if the simplicial complex is orientable.
///
/// Every codimension-1 face lies in at most two top simplices, and the top simplices can be
/// oriented so that the two that share a face induce opposite signs on it. The orientation is
/// propagated from one top simplex of each component to its neighbours; the order of the vertices
/// in the simplices and the signs of the stored boundary operators play no part.
pub(crate) fn is_oriented<T: deep_causality_algebra::RealField>(
    complex: &SimplicialComplex<T>,
) -> bool {
    let max_dim = complex.max_simplex_dimension();
    let tops = match complex.skeletons.last() {
        Some(skeleton) if max_dim > 0 => skeleton.simplices.as_slice(),
        _ => return true, // Points are oriented
    };

    let mut cofaces: HashMap<Simplex, Vec<(usize, i8)>> = HashMap::new();
    for (top, simplex) in tops.iter().enumerate() {
        for (face, sign) in simplex.boundary() {
            cofaces.entry(face).or_default().push((top, sign));
        }
    }

    // `(b, relation)` in `neighbours[a]`: the orientation of `b` is `relation` times that of `a`.
    let mut neighbours: Vec<Vec<(usize, i8)>> = vec![Vec::new(); tops.len()];
    for shared in cofaces.values() {
        match shared.as_slice() {
            [_] => {}
            [(a, sign_a), (b, sign_b)] => {
                let relation = -sign_a * sign_b;
                neighbours[*a].push((*b, relation));
                neighbours[*b].push((*a, relation));
            }
            _ => return false,
        }
    }

    let mut orientation: Vec<Option<i8>> = vec![None; tops.len()];
    for start in 0..tops.len() {
        if orientation[start].is_some() {
            continue;
        }
        orientation[start] = Some(1);
        let mut stack = vec![(start, 1)];
        while let Some((top, sign)) = stack.pop() {
            for &(next, relation) in &neighbours[top] {
                match orientation[next] {
                    Some(known) if known != sign * relation => return false,
                    Some(_) => {}
                    None => {
                        orientation[next] = Some(sign * relation);
                        stack.push((next, sign * relation));
                    }
                }
            }
        }
    }
    true
}

/// Checks if the simplicial complex satisfies the link condition for manifolds.
///
/// The link of every vertex must be a sphere or a ball one dimension below the complex. The
/// answer is exact up to dimension 3. From dimension 4 on, a link is compared with the sphere and
/// the ball by its homology, which a homology sphere passes as well; see [`link_shape`].
pub(crate) fn satisfies_link_condition<T: deep_causality_algebra::RealField>(
    complex: &SimplicialComplex<T>,
) -> bool {
    let max_dim = complex.max_simplex_dimension();
    if max_dim == 0 {
        return true; // 0-manifold (points) satisfies link condition trivially
    }
    vertex_links(complex.skeletons.iter().flat_map(|s| &s.simplices))
        .values()
        .all(|link| link_shape(link, max_dim - 1).is_some())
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
