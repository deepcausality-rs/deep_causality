/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Recognition of the vertex links that a simplicial manifold may have.

use crate::{CellComplex, ChainComplex, HomologyField, Simplex};
use std::collections::HashMap;

/// The two shapes a vertex link of a manifold takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LinkShape {
    /// The link of an interior vertex.
    Sphere,
    /// The link of a boundary vertex.
    Ball,
}

/// The link of every vertex: the simplices that, joined with the vertex, belong to `simplices`.
///
/// Every vertex that occurs has an entry; the link of an isolated vertex is empty.
pub(super) fn vertex_links<'a>(
    simplices: impl IntoIterator<Item = &'a Simplex>,
) -> HashMap<usize, Vec<Simplex>> {
    let mut links: HashMap<usize, Vec<Simplex>> = HashMap::new();
    for simplex in simplices {
        for &vertex in simplex.vertices() {
            let link = links.entry(vertex).or_default();
            let rest: Vec<usize> = simplex
                .vertices()
                .iter()
                .copied()
                .filter(|&v| v != vertex)
                .collect();
            if !rest.is_empty() {
                link.push(Simplex::new(rest));
            }
        }
    }
    links
}

/// Decides whether the complex `simplices`, listed with all its faces, is a `dim`-sphere or a
/// `dim`-ball, and returns `None` when it is neither.
///
/// A complex whose vertex links are spheres and balls of dimension `dim − 1` is a manifold, and it
/// is closed exactly when all of them are spheres. What remains is to tell the sphere and the
/// ball from the other connected manifolds of the dimension:
///
/// * `dim = 0`: two points and one point.
/// * `dim = 1`: a circle and an arc are the only ones.
/// * `dim = 2`: the Euler characteristic is 2 for the sphere and 1 for the disk alone, by the
///   classification of surfaces.
/// * `dim ≥ 3`: the Betti numbers over ℚ and over 𝔽₂ must be those of a sphere or a point. This is
///   necessary and not sufficient: a homology sphere passes as a sphere.
pub(super) fn link_shape(simplices: &[Simplex], dim: usize) -> Option<LinkShape> {
    if dim == 0 {
        let points = simplices.iter().all(|s| s.vertices().len() == 1);
        return match simplices.len() {
            1 if points => Some(LinkShape::Ball),
            2 if points => Some(LinkShape::Sphere),
            _ => None,
        };
    }

    let links = vertex_links(simplices);
    let shapes: Vec<LinkShape> = links
        .values()
        .map(|link| link_shape(link, dim - 1))
        .collect::<Option<_>>()?;
    if !is_connected(&links) {
        return None;
    }
    let shape = if shapes.iter().all(|&s| s == LinkShape::Sphere) {
        LinkShape::Sphere
    } else {
        LinkShape::Ball
    };

    let recognised = match dim {
        1 => true,
        2 => {
            let chi: isize = simplices
                .iter()
                .map(|s| if s.vertices().len() % 2 == 1 { 1 } else { -1 })
                .sum();
            chi == if shape == LinkShape::Sphere { 2 } else { 1 }
        }
        _ => has_homology_of(simplices, dim, shape),
    };
    recognised.then_some(shape)
}

/// Whether the edges connect all vertices. An empty complex is not connected.
fn is_connected(links: &HashMap<usize, Vec<Simplex>>) -> bool {
    let Some(&start) = links.keys().next() else {
        return false;
    };
    let mut reached = std::collections::HashSet::from([start]);
    let mut stack = vec![start];
    while let Some(vertex) = stack.pop() {
        for neighbour in links[&vertex].iter().flat_map(|s| s.vertices()) {
            if reached.insert(*neighbour) {
                stack.push(*neighbour);
            }
        }
    }
    reached.len() == links.len()
}

/// Whether the Betti numbers over ℚ and over 𝔽₂ are those of the `dim`-sphere or of a point.
fn has_homology_of(simplices: &[Simplex], dim: usize, shape: LinkShape) -> bool {
    let Ok(complex) = CellComplex::from_cells(simplices.to_vec()) else {
        return false;
    };
    [HomologyField::Rational, HomologyField::Gf2]
        .into_iter()
        .all(|field| {
            (0..=dim).all(|k| {
                let expected =
                    usize::from(k == 0) + usize::from(k == dim && shape == LinkShape::Sphere);
                complex.betti_number_over(k, field) == Ok(expected)
            })
        })
}
