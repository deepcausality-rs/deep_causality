/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use std::collections::BTreeSet;

use deep_causality_algebra::RealField;
use deep_causality_tensor::CausalTensor;

use crate::TopologyError;
use crate::types::regge_geometry::ReggeGeometry;
use crate::types::regge_geometry::gram::{Gram, shortest_tree};
use crate::utils::unit_scale::normalize;
use crate::{Simplex, SimplicialComplex};

impl<R> ReggeGeometry<R>
where
    R: RealField,
{
    /// Calculates the Ricci Curvature (Deficit Angles) for all bones in the complex.
    ///
    /// The resulting tensor contains the deficit angle `δ` for each `(n-2)`-simplex: `2π` minus
    /// the dihedral angles meeting there, and zero on the boundary of the complex. Triangles and
    /// tetrahedra use closed forms, top cells of dimension four or more the Gram matrix of their
    /// edge vectors.
    ///
    /// # Errors
    /// A `ManifoldError` when the edge lengths belong to no Euclidean simplex, when one of them is
    /// not finite, or when the bone or a facet at it is degenerate and so has no direction to
    /// measure the angle from. Only the cells at a bone inside the complex are examined.
    ///
    /// A flat cell is accepted, with an angle of `0` or `π`. Rounding moves the lengths of a flat
    /// cell either way, so lengths are refused only when no change within the rounding of the edge
    /// lengths turns them into those of a Euclidean simplex.
    pub fn calculate_ricci_curvature(
        &self,
        complex: &SimplicialComplex<R>,
    ) -> Result<CausalTensor<R>, TopologyError> {
        let dim = complex.max_simplex_dimension();
        if dim < 2 {
            return Err(TopologyError::DimensionMismatch(
                "Curvature is undefined for dimension < 2".to_string(),
            ));
        }

        let bone_grade = dim - 2;
        let num_bones = complex.skeletons[bone_grade].simplices.len();

        let mut deficits = vec![R::zero(); num_bones];

        if complex.boundary_operators.len() < dim {
            return Err(TopologyError::InvalidInput(
                "SimplicialComplex requires boundary operators for curvature calculation"
                    .to_string(),
            ));
        }

        let co_bone_matrix = &complex.boundary_operators[bone_grade];
        let co_face_matrix = &complex.boundary_operators[dim - 1];

        let co_bone_rows = co_bone_matrix.row_indices();
        let co_bone_cols = co_bone_matrix.col_indices();
        let co_face_rows = co_face_matrix.row_indices();
        let co_face_cols = co_face_matrix.col_indices();

        let two_pi = R::pi() + R::pi();

        for bone_idx in 0..num_bones {
            let mut is_boundary_bone = false;

            let start = co_bone_rows[bone_idx];
            let end = co_bone_rows[bone_idx + 1];
            let incident_faces = &co_bone_cols[start..end];

            let mut relevant_simplices = BTreeSet::new();

            for &face_idx in incident_faces {
                let f_start = co_face_rows[face_idx];
                let f_end = co_face_rows[face_idx + 1];
                let count = f_end - f_start;

                if count == 1 {
                    is_boundary_bone = true;
                    break;
                }

                let incident_simplices = &co_face_cols[f_start..f_end];
                for &simplex_idx in incident_simplices {
                    relevant_simplices.insert(simplex_idx);
                }
            }

            if is_boundary_bone {
                deficits[bone_idx] = R::zero();
                continue;
            }

            let mut total_angle = R::zero();
            let bone_simplex = &complex.skeletons[bone_grade].simplices[bone_idx];

            for &simplex_idx in &relevant_simplices {
                let simplex = &complex.skeletons[dim].simplices[simplex_idx];
                let angle = self.compute_dihedral_angle(complex, simplex, bone_simplex)?;
                total_angle += angle;
            }

            deficits[bone_idx] = two_pi - total_angle;
        }

        CausalTensor::new(deficits, vec![num_bones]).map_err(TopologyError::from)
    }

    /// Computes the dihedral angle of an n-simplex at a specific (n-2)-face (bone).
    fn compute_dihedral_angle(
        &self,
        complex: &SimplicialComplex<R>,
        simplex_n: &Simplex,
        bone: &Simplex,
    ) -> Result<R, TopologyError> {
        let n_dim = simplex_n.vertices.len() - 1;
        let zero = R::zero();
        let two = R::one() + R::one();

        if n_dim == 2 {
            // 2D: angle at a vertex in a triangle.
            let p = bone.vertices[0];
            let other_verts: Vec<_> = simplex_n
                .vertices
                .iter()
                .filter(|&&v| v != p)
                .cloned()
                .collect();
            if other_verts.len() != 2 {
                return Err(TopologyError::InvalidInput(
                    "Simplex topology error".to_string(),
                ));
            }
            let q = other_verts[0];
            let r = other_verts[1];

            // The angle does not depend on the unit of length, and in this one the products below
            // stay in range.
            let mut lengths = [
                self.get_edge_length(complex, p, q)?,
                self.get_edge_length(complex, p, r)?,
                self.get_edge_length(complex, q, r)?,
            ];
            normalize(&mut lengths);
            let [l_pq, l_pr, l_qr] = lengths;

            let closed = excess(l_pq, l_pr, l_qr);
            let before_r = excess(l_pq, l_qr, l_pr);
            let before_q = excess(l_pr, l_qr, l_pq);
            if closed <= zero || before_r <= zero || before_q <= zero {
                return Err(TopologyError::ManifoldError(format!(
                    "Triangle inequality violated in simplex {:?}",
                    simplex_n.vertices
                )));
            }

            // Half-angle form: every factor is a difference of lengths, so the angle keeps its
            // relative accuracy down to zero and up to π.
            let half_sin = (before_r * before_q).sqrt();
            let half_cos = ((l_pq + l_pr + l_qr) * closed).sqrt();
            return Ok(two * half_sin.atan2(half_cos));
        }

        if n_dim == 3 {
            // 3D: angle at an edge in a tetrahedron.
            let b_u = bone.vertices[0];
            let b_v = bone.vertices[1];

            let others: Vec<_> = simplex_n
                .vertices
                .iter()
                .filter(|&&v| v != b_u && v != b_v)
                .cloned()
                .collect();
            if others.len() != 2 {
                return Err(TopologyError::InvalidInput(
                    "Bone not in simplex".to_string(),
                ));
            }
            let o1 = others[0];
            let o2 = others[1];

            let mut lengths = [
                self.get_edge_length(complex, b_u, b_v)?,
                self.get_edge_length(complex, b_u, o1)?,
                self.get_edge_length(complex, b_v, o1)?,
                self.get_edge_length(complex, b_u, o2)?,
                self.get_edge_length(complex, b_v, o2)?,
                self.get_edge_length(complex, o1, o2)?,
            ];
            normalize(&mut lengths);
            let [bone_length, u1, v1, u2, v2, opposite] = lengths;
            let faces = [[u1, v1], [u2, v2]];
            for [from_u, from_v] in faces {
                check_face(bone_length, from_u, from_v)?;
            }

            return tetrahedron_angle(bone_length, faces, opposite).ok_or_else(|| {
                TopologyError::ManifoldError(
                    "Tetrahedron inequality violated (Vol^2 < 0)".to_string(),
                )
            });
        }

        // Dimension four and more: the bone's vertices first, then the two others.
        let mut vertices = bone.vertices.clone();
        vertices.extend(
            simplex_n
                .vertices
                .iter()
                .filter(|v| !bone.contains_vertex(v)),
        );
        if vertices.len() != n_dim + 1 || bone.vertices.len() + 2 != vertices.len() {
            return Err(TopologyError::InvalidInput(
                "Bone not in simplex".to_string(),
            ));
        }
        simplex_angle(&self.normalized_lengths(complex, &vertices)?)
    }
}

/// `a + b - c`, subtracting `c` from the longer of `a` and `b` first. That difference is exact
/// whenever the result is small against the lengths, so no digits are lost to cancellation.
fn excess<R: RealField>(a: R, b: R, c: R) -> R {
    let (long, short) = if a > b { (a, b) } else { (b, a) };
    short + (long - c)
}

/// Rejects a face whose sides break the triangle inequality, and one that is collinear to within
/// the rounding of its sides.
fn check_face<R: RealField>(a: R, b: R, c: R) -> Result<(), TopologyError> {
    let smallest = [excess(a, c, b), excess(b, c, a)]
        .into_iter()
        .fold(excess(a, b, c), |x, y| if y < x { y } else { x });
    // Three collinear points give sides that are each off by at most ε/2 of their length.
    let rounding = R::epsilon() * (a + b + c) / (R::one() + R::one());
    if smallest < -rounding {
        return Err(TopologyError::ManifoldError(
            "Triangle inequality failed for face".to_string(),
        ));
    }
    if smallest <= rounding {
        return Err(TopologyError::ManifoldError(
            "Degenerate face in tetrahedron".to_string(),
        ));
    }
    Ok(())
}

/// Dihedral angle of an `n`-simplex, `n ≥ 3`, at the bone spanned by all but its last two vertices.
/// `lengths[a][b]` is the distance between the vertices `a` and `b`.
///
/// Elimination of the bone's edge vectors from the Gram matrix projects the two other vertices onto
/// the plane orthogonal to the bone, where the angle between them is the dihedral angle. In that
/// plane `h1` is the distance of the first vertex from the bone, and the second has the component
/// `along` in the direction of the first and `across` orthogonal to it.
fn simplex_angle<R: RealField>(lengths: &[Vec<R>]) -> Result<R, TopologyError> {
    let zero = R::zero();
    let length = |a: usize, b: usize| lengths[a][b];
    let no_simplex = || {
        TopologyError::ManifoldError("The edge lengths belong to no Euclidean simplex".to_string())
    };
    // A square that must be positive, for the bone and its two facets to have full dimension.
    let check_positive = |(value, bound): (R, R)| {
        if value > bound {
            Ok(())
        } else if value < -bound {
            Err(no_simplex())
        } else {
            Err(TopologyError::ManifoldError(
                "Degenerate bone or facet in simplex".to_string(),
            ))
        }
    };

    let n = lengths.len();
    if (0..n).any(|a| (a + 1..n).any(|b| length(a, b) < zero)) {
        return Err(no_simplex());
    }

    // The first vertex hangs on the bone, the second on whichever vertex is closest. A second
    // vertex close to the first gives a small angle, and its short edge resolves it.
    let (bone, first, second) = (n - 2, n - 2, n - 1);
    let nearest = |v: usize, count: usize| {
        (1..count).fold(0, |a, b| if length(b, v) < length(a, v) { b } else { a })
    };
    let mut edges = shortest_tree(bone, length);
    let tail = nearest(second, n - 1);
    edges.push((nearest(first, bone), first));
    edges.push((tail, second));
    let mut gram = Gram::new(&edges, length);

    while gram.len() > 2 {
        let largest = (1..gram.len() - 2).fold(0, |a, b| {
            if gram.entry(b, b).0 > gram.entry(a, a).0 {
                b
            } else {
                a
            }
        });
        check_positive(gram.entry(largest, largest))?;
        gram.eliminate(largest);
    }

    let two = R::one() + R::one();
    let (h1_square, h1_bound) = gram.entry(0, 0);
    let (mut product, product_bound) = gram.entry(0, 1);
    let (mut h2_square, mut h2_bound) = gram.entry(1, 1);
    if tail == first {
        h2_square += h1_square + two * product;
        h2_bound += h1_bound + two * product_bound;
        product += h1_square;
    }
    check_positive((h1_square, h1_bound))?;
    check_positive((h2_square, h2_bound))?;

    gram.eliminate(0);
    let (across_square, across_bound) = gram.entry(0, 0);
    if across_square < -across_bound {
        return Err(no_simplex());
    }
    let across = if across_square > zero {
        across_square.sqrt()
    } else {
        zero
    };
    let along = product / h1_square.sqrt();
    Ok(across.atan2(along))
}

/// Dihedral angle of a tetrahedron at the edge of length `bone`, or `None` when no tetrahedron has
/// these edge lengths. `faces` holds, for each of the two faces at the bone, the distances of its
/// third vertex from the two ends of the bone; `opposite` joins the two third vertices. The longest
/// length is in `[1, 2)`, so that fourth powers stay in range.
///
/// With `h1`, `h2` the heights of the faces over the bone and `x` the distance between their feet,
/// `opposite² = x² + h1² + h2² - 2·h1·h2·cos θ`. Hence
///
/// ```text
/// opposite² - x² - (h1 - h2)² = 4·h1·h2·sin²(θ/2)
/// (h1 + h2)² + x² - opposite² = 4·h1·h2·cos²(θ/2)
/// ```
///
/// which resolves the whole range `[0, π]`. A tetrahedron exists exactly when neither side is
/// negative, and it is flat when one of them is zero.
fn tetrahedron_angle<R: RealField>(bone: R, faces: [[R; 2]; 2], opposite: R) -> Option<R> {
    let (zero, one) = (R::zero(), R::one());
    let two = one + one;

    let [[u1, v1], [u2, v2]] = faces;

    // Everything below carries the common factor `2·bone`: `h1`, `h2` and `x` are products of two
    // lengths, and `across` is `4·bone²·(opposite² - x²)`.
    let (h1, h1_change) = height(bone, u1, v1);
    let (h2, h2_change) = height(bone, u2, v2);
    let x = (u1 - u2) * (u1 + u2) - (v1 - v2) * (v1 + v2);
    let reach = two * bone * opposite;
    let across = (reach - x) * (reach + x);
    let sin_part = across - (h1 - h2) * (h1 - h2);
    let cos_part = (h1 + h2) * (h1 + h2) - across;

    // Each part may fall below zero by a bound on what a rounding of ε/2 in every edge length does
    // to it, to first order. The bound adds the changes of `across`, `h1` and `h2` without letting
    // them cancel, and half as much again covers the higher orders and the arithmetic here.
    let squares = u1 * u1 + v1 * v1 + u2 * u2 + v2 * v2;
    let across_change = two * (reach * reach + x.abs() * squares);
    let height_change = two * (h1_change + h2_change);
    let margin = R::epsilon() * (one + one / two);
    let sin_slack = margin * (across_change + (h1 - h2).abs() * height_change);
    let cos_slack = margin * (across_change + (h1 + h2) * height_change);
    if sin_part < -sin_slack || cos_part < -cos_slack {
        return None;
    }

    let root = |part: R| if part > zero { part.sqrt() } else { zero };
    Some(two * root(sin_part).atan2(root(cos_part)))
}

/// Four times the area of the triangle with sides `a`, `b`, `c`, which is `2·a` times its height
/// over `a`, and the first-order change of that value, in units of ε, when each side changes by
/// ε/2 of its length.
fn height<R: RealField>(a: R, b: R, c: R) -> (R, R) {
    let value = ((a + b + c) * excess(a, b, c)).sqrt() * (excess(a, c, b) * excess(b, c, a)).sqrt();
    let (aa, bb, cc) = (a * a, b * b, c * c);
    let change = aa * (bb + cc - aa).abs() + bb * (aa + cc - bb).abs() + cc * (aa + bb - cc).abs();
    (value, change / value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The general angle and the closed form for tetrahedra agree on the same lengths.
    #[test]
    fn test_simplex_angle_matches_the_closed_form_for_tetrahedra() {
        let mut state = 17u64;
        let mut uniform = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mut accepted, mut refused) = (0, 0);
        for _ in 0..2000 {
            let mut lengths = vec![vec![0.0; 4]; 4];
            for a in 0..4 {
                for b in a + 1..4 {
                    let length = 1.0 + 0.95 * uniform();
                    (lengths[a][b], lengths[b][a]) = (length, length);
                }
            }
            let faces = [
                [lengths[0][2], lengths[1][2]],
                [lengths[0][3], lengths[1][3]],
            ];
            let closed = tetrahedron_angle(lengths[0][1], faces, lengths[2][3]);
            match (simplex_angle(&lengths), closed) {
                (Ok(got), Some(want)) => {
                    accepted += 1;
                    // The error of an angle grows as the tetrahedron becomes flat.
                    let slack = 64.0 * f64::EPSILON / want.sin().abs();
                    assert!((got - want).abs() < slack, "{lengths:?}: {got} vs {want}");
                }
                (Err(_), None) => refused += 1,
                (got, want) => panic!("{lengths:?}: {got:?} vs {want:?}"),
            }
        }
        assert!(accepted > 1000 && refused > 10, "{accepted}, {refused}");
    }
}
