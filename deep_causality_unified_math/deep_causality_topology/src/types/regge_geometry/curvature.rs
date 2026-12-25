/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use std::collections::BTreeSet;

use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensor;

use crate::TopologyError;
use crate::types::regge_geometry::ReggeGeometry;
use crate::{Simplex, SimplicialComplex};

impl<R> ReggeGeometry<R>
where
    R: RealField + FromPrimitive,
{
    /// Calculates the Ricci Curvature (Deficit Angles) for all bones in the complex.
    ///
    /// The resulting tensor contains the deficit angle `δ` for each `(n-2)`-simplex: `2π` minus
    /// the dihedral angles meeting there, and zero on the boundary of the complex. Dihedral angles
    /// are computed for triangles and tetrahedra; a top cell of dimension four or more contributes
    /// none.
    ///
    /// # Errors
    /// A `ManifoldError` when the edge lengths belong to no Euclidean triangle or tetrahedron, or
    /// when a face at the bone is collinear and so has no direction to measure the angle from. A
    /// flat tetrahedron is accepted; the lengths count as those of a tetrahedron as long as
    /// changes the size of their rounding make them so.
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

            let l_pq = self.get_edge_length(complex, p, q)?;
            let l_pr = self.get_edge_length(complex, p, r)?;
            let l_qr = self.get_edge_length(complex, q, r)?;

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

            let bone_length = self.get_edge_length(complex, b_u, b_v)?;
            let faces = [
                [
                    self.get_edge_length(complex, b_u, o1)?,
                    self.get_edge_length(complex, b_v, o1)?,
                ],
                [
                    self.get_edge_length(complex, b_u, o2)?,
                    self.get_edge_length(complex, b_v, o2)?,
                ],
            ];
            for [from_u, from_v] in faces {
                check_face(bone_length, from_u, from_v)?;
            }
            let opposite = self.get_edge_length(complex, o1, o2)?;

            return tetrahedron_angle(bone_length, faces, opposite).ok_or_else(|| {
                TopologyError::ManifoldError(
                    "Tetrahedron inequality violated (Vol^2 < 0)".to_string(),
                )
            });
        }

        // 4D not implemented
        Ok(R::zero())
    }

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
            Ok(self.edge_lengths.as_slice()[idx])
        } else {
            Err(TopologyError::SimplexNotFound())
        }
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

/// Dihedral angle of a tetrahedron at the edge of length `bone`, or `None` when no tetrahedron has
/// these edge lengths. `faces` holds, for each of the two faces at the bone, the distances of its
/// third vertex from the two ends of the bone; `opposite` joins the two third vertices.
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

    // A power of two brings the longest edge into [1, 2), so fourth powers stay in range and the
    // angle does not depend on the unit of length.
    let longest = [faces[0][0], faces[0][1], faces[1][0], faces[1][1], opposite]
        .into_iter()
        .fold(bone, |x, y| if y > x { y } else { x });
    let mut scale = one;
    while longest * scale < one {
        scale *= two;
    }
    while longest * scale >= two {
        scale /= two;
    }
    let bone = bone * scale;
    let opposite = opposite * scale;
    let [[u1, v1], [u2, v2]] = faces.map(|face| face.map(|length| length * scale));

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
