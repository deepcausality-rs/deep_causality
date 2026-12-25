/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Lazy lumped-mass Hodge ⋆ population for `SimplicialComplex<T>`.
//!
//! The build is a single `pub(crate)` function the lazy accessor invokes on first read, so a
//! triangulated complex pays for the Hodge ⋆ surface only when a caller consumes it.
//!
//! That separates the two kinds of consumer. Topological ones — TDA, clique complexes, Euler
//! characteristics — never reach this path and need satisfy no geometric precondition. Geometric
//! ones — DEC, Hodge ⋆, the Laplacian — see the `"top-dimensional simplex below tolerance"` error
//! at the point of access, since the degeneracy rejection lives here rather than in
//! `PointCloud::triangulate`.

use crate::utils::unit_scale::{normalize, scale};
use crate::{Simplex, Skeleton, TopologyError};
use deep_causality_algebra::RealField;
use deep_causality_linear::{CsrMatrix, DenseMatrix, determinant};
use deep_causality_num::FromPrimitive;

fn euclidean_distance<T>(p1: &[T], p2: &[T]) -> T
where
    T: RealField,
{
    let mut acc = T::zero();
    for (a, b) in p1.iter().zip(p2.iter()) {
        let diff = *a - *b;
        acc += diff * diff;
    }
    acc.sqrt()
}

/// Cayley-Menger volume of a simplex against the supplied coordinate slab.
/// Returns `T::zero()` for degenerate simplices (singular Gram matrix or
/// non-positive determinant), and for a simplex with more edge directions than
/// the ambient space has; the caller surfaces the degeneracy through the
/// top-volume threshold compare in [`build_lumped_mass_hodge_star`].
fn simplex_volume<T>(simplex: &Simplex, points: &[T], dim: usize) -> T
where
    T: RealField + FromPrimitive,
{
    let k = simplex.vertices.len();
    if k == 0 {
        return T::zero();
    }
    if k == 1 {
        return T::one();
    }

    if k == 2 {
        let p1 = &points[simplex.vertices[0] * dim..(simplex.vertices[0] + 1) * dim];
        let p2 = &points[simplex.vertices[1] * dim..(simplex.vertices[1] + 1) * dim];
        return euclidean_distance(p1, p2);
    }

    let v0 = &points[simplex.vertices[0] * dim..(simplex.vertices[0] + 1) * dim];
    let mut vectors = Vec::new();
    for i in 1..k {
        let vi = &points[simplex.vertices[i] * dim..(simplex.vertices[i] + 1) * dim];
        let vec_i: Vec<T> = vi.iter().zip(v0.iter()).map(|(&a, &b)| a - b).collect();
        vectors.push(vec_i);
    }

    let n_vecs = k - 1;
    if n_vecs > dim {
        return T::zero();
    }

    let mut factorial: usize = 1;
    for i in 1..=n_vecs {
        factorial *= i;
    }
    let factorial_t = <T as FromPrimitive>::from_usize(factorial)
        .expect("factorial of n_vecs fits in every RealField");

    // As many edges as dimensions: the volume is their determinant. The Gram determinant below is
    // its square, whose rounding hides the volume of a thin simplex.
    if n_vecs == dim {
        let edges = DenseMatrix::from_vec(vectors.concat(), dim, dim)
            .expect("the edge matrix is square by construction");
        let det = determinant(&edges).expect("the edge matrix is square by construction");
        return det.abs() / factorial_t;
    }

    let mut matrix_data = Vec::new();
    for i in 0..n_vecs {
        for j in 0..n_vecs {
            let mut dot = T::zero();
            for (a, b) in vectors[i].iter().zip(vectors[j].iter()) {
                dot += *a * *b;
            }
            matrix_data.push(dot);
        }
    }

    // The Gram matrix is square by construction, so the only error `determinant` can raise
    // cannot arise. It applies no rank tolerance: a degenerate simplex gives zero or a
    // rounding-level value of either sign, and the caller's top-volume threshold rejects it.
    let gram = DenseMatrix::from_vec(matrix_data, n_vecs, n_vecs)
        .expect("Gram matrix is square by construction");
    let det = determinant(&gram).expect("Gram matrix is square by construction");

    if det <= T::zero() {
        return T::zero();
    }

    det.sqrt() / factorial_t
}

/// The length of the longest edge of a simplex, to the power of the simplex's dimension. It bounds
/// `n!` times the volume.
fn extent_volume<T>(simplex: &Simplex, points: &[T], dim: usize) -> T
where
    T: RealField,
{
    let coord = |v: usize| &points[v * dim..(v + 1) * dim];
    let vs = &simplex.vertices;
    let longest = vs
        .iter()
        .enumerate()
        .flat_map(|(i, &a)| vs[i + 1..].iter().map(move |&b| (a, b)))
        .map(|(a, b)| euclidean_distance(coord(a), coord(b)))
        .fold(T::zero(), |x, y| if y > x { y } else { x });
    (1..vs.len()).fold(T::one(), |power, _| power * longest)
}

/// `P[a][b] = ∇λ_a · ∇λ_b` for one simplex, row-major over `(n+1)²`.
///
/// Only the inner products are needed. For a cell of lower dimension than the space they are
/// read straight off the inverse edge-Gram: with `e_i = p_i − p_0`, the barycentric coordinates
/// satisfy `λ = (EᵀE)⁻¹ Eᵀ (x − p_0)`, so `∇λ_i · ∇λ_j = (EᵀE)⁻¹[i][j]` for `i, j ≥ 1`. The
/// row and column for `λ_0` follow from `Σ_a ∇λ_a = 0`, since the barycentric coordinates sum
/// to one everywhere.
///
/// A cell of full dimension has a square edge matrix, whose inverse holds `∇λ_1 … ∇λ_n` as its
/// columns. The products are then taken from these, because the edge-Gram squares the condition
/// number and is singular to working precision for a thin cell.
///
/// Returns `None` when the matrix to invert is singular, which is a degenerate cell.
fn barycentric_gradient_gram<T>(simplex: &Simplex, points: &[T], dim: usize) -> Option<Vec<T>>
where
    T: RealField + FromPrimitive,
{
    let vs = &simplex.vertices;
    let n = vs.len().checked_sub(1)?;
    if n == 0 {
        return Some(vec![T::zero()]);
    }

    let coord = |v: usize| &points[v * dim..(v + 1) * dim];
    let p0 = coord(vs[0]);
    let edges: Vec<Vec<T>> = (1..=n)
        .map(|i| {
            let pi = coord(vs[i]);
            (0..dim).map(|d| pi[d] - p0[d]).collect()
        })
        .collect();

    let m = n + 1;
    let mut p = vec![T::zero(); m * m];

    if n == dim {
        let matrix = DenseMatrix::from_vec(edges.concat(), n, n).ok()?;
        let inverse = deep_causality_linear::inverse(&matrix).ok()?;
        let inverse = inverse.as_slice();
        // Row d holds the d-th components of ∇λ_0 … ∇λ_n.
        for d in 0..dim {
            let mut slopes = vec![T::zero(); m];
            for i in 1..m {
                let slope = inverse[d * n + i - 1];
                slopes[i] = slope;
                slopes[0] -= slope;
            }
            for i in 0..m {
                for j in 0..m {
                    p[i * m + j] += slopes[i] * slopes[j];
                }
            }
        }
        return Some(p);
    }

    let mut gram = vec![T::zero(); n * n];
    for i in 0..n {
        for j in 0..n {
            let mut acc = T::zero();
            for (a, b) in edges[i].iter().zip(edges[j].iter()) {
                acc += *a * *b;
            }
            gram[i * n + j] = acc;
        }
    }

    let gm = DenseMatrix::from_vec(gram, n, n).ok()?;
    let ginv = deep_causality_linear::inverse(&gm).ok()?;
    let gi = ginv.as_slice();

    let mut total = T::zero();
    for i in 0..n {
        for j in 0..n {
            p[(i + 1) * m + (j + 1)] = gi[i * n + j];
            total += gi[i * n + j];
        }
    }
    for j in 0..n {
        let mut col = T::zero();
        for i in 0..n {
            col += gi[i * n + j];
        }
        p[j + 1] = T::zero() - col;
        p[(j + 1) * m] = T::zero() - col;
    }
    p[0] = total;
    Some(p)
}

/// `∫_T W_σ · W_σ dV`, the self-mass of the Whitney k-form of a k-simplex on the cell that
/// carries it.
///
/// With `W_σ = k! Σ_l (−1)^l λ_{i_l} dλ_{i_0} ∧ … ∧ ^dλ_{i_l} ∧ … ∧ dλ_{i_k}` and
/// `∫_T λ_a λ_b dV = |T| (1 + δ_ab) / ((n+1)(n+2))`, expanding the product gives
///
/// ```text
/// (k!)^2 Σ_{l,m} (−1)^{l+m} ∫λ_{i_l}λ_{i_m} · det[ ∇λ_a · ∇λ_b ]
/// ```
///
/// where the determinant is the Gram of the two index lists with positions `l` and `m` removed
/// — the inner product of two decomposable k-covectors. `local` gives σ's vertices as positions
/// within the cell's own vertex list.
fn whitney_self_mass<T>(
    local: &[usize],
    grad_gram: &[T],
    m: usize,
    volume: T,
    n: usize,
) -> Option<T>
where
    T: RealField + FromPrimitive,
{
    let k = local.len().checked_sub(1)?;
    let denom = <T as FromPrimitive>::from_usize((n + 1) * (n + 2))?;
    let two = <T as FromPrimitive>::from_f64(2.0)?;

    let mut total = T::zero();
    for l in 0..=k {
        for mm in 0..=k {
            let rows: Vec<usize> = (0..=k).filter(|t| *t != l).map(|t| local[t]).collect();
            let cols: Vec<usize> = (0..=k).filter(|t| *t != mm).map(|t| local[t]).collect();

            let det = if k == 0 {
                T::one()
            } else {
                let mut sub = vec![T::zero(); k * k];
                for (a, &ra) in rows.iter().enumerate() {
                    for (b, &cb) in cols.iter().enumerate() {
                        sub[a * k + b] = grad_gram[ra * m + cb];
                    }
                }
                determinant(&DenseMatrix::from_vec(sub, k, k).ok()?).ok()?
            };

            // ∫ λ_a λ_b carries the extra factor of two on the diagonal.
            let coincide = if local[l] == local[mm] { two } else { T::one() };
            let integral = volume * coincide / denom;
            let term = integral * det;
            if (l + mm) % 2 == 0 {
                total += term;
            } else {
                total -= term;
            }
        }
    }

    let k_fact = <T as FromPrimitive>::from_usize((1..=k).product::<usize>().max(1))?;
    Some(total * k_fact * k_fact)
}

/// Builds the lumped-mass Hodge ⋆ operators for a simplicial complex from its
/// skeletons and the originating geometric data (coordinates + ambient
/// dimension).
///
/// Returns `Err(TopologyError::PointCloudError)` when the complex contains a
/// top-dimensional simplex of volume at most `T::epsilon() * 100` times the
/// `n`-th power of its longest edge, with `n` the dimension of the simplex. The
/// bound does not depend on the unit of length. The error message contains the
/// substrings `"top-dimensional simplex"` and `"below tolerance"` plus the
/// offending simplex index. A mass that `T` cannot represent is an error too.
///
/// Empty complexes (no skeletons) return `Ok(Vec::new())`.
pub(crate) fn build_lumped_mass_hodge_star<T>(
    skeletons: &[Skeleton],
    coords: &[T],
    dim: usize,
) -> Result<Vec<CsrMatrix<T>>, TopologyError>
where
    T: RealField + FromPrimitive,
{
    if skeletons.is_empty() {
        return Ok(Vec::new());
    }

    let max_dim = skeletons.len() - 1;

    // The masses are computed in a unit of length that keeps products of lengths in range. The
    // mass of a k-simplex scales with the unit to the power `max_dim − 2k`.
    let mut coords = coords.to_vec();
    let exponent = normalize(&mut coords);
    let coords = coords.as_slice();

    let mut primal_volumes: Vec<Vec<T>> = Vec::with_capacity(skeletons.len());
    for skel in skeletons {
        let vols: Vec<T> = skel
            .simplices
            .iter()
            .map(|s| simplex_volume(s, coords, dim))
            .collect();
        primal_volumes.push(vols);
    }

    let hundred = <T as FromPrimitive>::from_f64(100.0).expect("100.0 fits in every RealField");
    let tolerance = T::epsilon() * hundred;
    let max_dim_plus_one =
        <T as FromPrimitive>::from_usize(max_dim + 1).expect("max_dim + 1 fits in every RealField");

    // Every top-dimensional volume is checked before any grade is built. The top grade divides by
    // these volumes and the intermediate grades read the barycentric gradients of these cells,
    // which do not exist for a degenerate one; checking here names the degeneracy as such rather
    // than as a failure to invert an edge-Gram at grade 1.
    // At `max_dim == 0` the top grade is the vertex grade, which the `k == 0` arm builds from dual
    // volumes, so a vertexless cell there is given no mass rather than rejected.
    if max_dim >= 1 {
        let cells = skeletons[max_dim].simplices.iter();
        for (i, (v, cell)) in primal_volumes[max_dim].iter().zip(cells).enumerate() {
            if *v <= tolerance * extent_volume(cell, coords, dim) {
                return Err(TopologyError::PointCloudError(format!(
                    "hodge_star_operators: top-dimensional simplex at index {i} has volume below tolerance (T::epsilon() * 100 times its longest edge to the power {max_dim}), indicating degenerate input geometry"
                )));
            }
        }
    }

    // The top cells incident on each vertex, in cell order. The vertex grade
    // sums over them directly; the intermediate grades look up the cells carrying a simplex among
    // those at its first vertex, and compute each cell's gradient Gram on first use and keep it.
    // A cell with a repeated vertex is listed twice under it, which changes nothing: such a cell
    // has zero volume, and above `max_dim == 0` the threshold check has already rejected it.
    let top_cells = &skeletons[max_dim].simplices;
    let mut vertex_star: Vec<Vec<usize>> = Vec::new();
    for (cell_idx, cell) in top_cells.iter().enumerate() {
        for &v in &cell.vertices {
            if v >= vertex_star.len() {
                vertex_star.resize_with(v + 1, Vec::new);
            }
            vertex_star[v].push(cell_idx);
        }
    }
    let all_cells: Vec<usize> = (0..top_cells.len()).collect();
    let mut grams: Vec<Option<Vec<T>>> = (0..top_cells.len()).map(|_| None).collect();

    let mut hodge_ops = Vec::with_capacity(skeletons.len());

    for k_dim in 0..=max_dim {
        let count = skeletons[k_dim].simplices.len();
        let mut triplets = Vec::new();

        for i in 0..count {
            let primal_vol = primal_volumes[k_dim][i];

            let mass_val = if k_dim == 0 {
                let mut dual_vol = T::zero();
                // The star is keyed by vertex label, which is the position in the skeleton only
                // when the labels are contiguous.
                let star = skeletons[0].simplices[i]
                    .vertices
                    .first()
                    .and_then(|&v| vertex_star.get(v));
                for &cell_idx in star.map_or(&[][..], Vec::as_slice) {
                    dual_vol += primal_volumes[max_dim][cell_idx];
                }
                dual_vol / max_dim_plus_one
            } else if k_dim == max_dim {
                // Positive: every top volume cleared the threshold above.
                T::one() / primal_vol
            } else {
                debug_assert!(
                    primal_vol > T::zero(),
                    "intermediate-grade simplex has non-positive primal volume; upstream duplicate-point check and top-volume rejection should have caught this"
                );

                // The lumped Whitney mass, summed over the star of the simplex. This is the
                // same quantity the endpoint grades carry: `∫λ_i` over the vertex star at
                // `k = 0`, `1/|T|` at `k = n`.
                //
                // It scales as `h^(n-2k)`. At `k = 1` in three dimensions that exponent is 1,
                // which a primal volume also has, so a refinement study cannot separate the two
                // at that grade and the tests pin closed forms instead.
                let mut mass = T::zero();
                let sigma = &skeletons[k_dim].simplices[i];
                // A vertexless simplex has no first vertex to look up, so every cell is tried.
                let candidates = sigma.vertices.first().map_or(all_cells.as_slice(), |v| {
                    vertex_star.get(*v).map_or(&[][..], Vec::as_slice)
                });
                for &cell_idx in candidates {
                    let cell = &top_cells[cell_idx];
                    let local: Option<Vec<usize>> = sigma
                        .vertices
                        .iter()
                        .map(|v| cell.vertices.iter().position(|w| w == v))
                        .collect();
                    let Some(local) = local else {
                        continue; // this cell does not carry the simplex
                    };

                    let gram = match &mut grams[cell_idx] {
                        Some(gram) => gram,
                        slot => slot.insert(
                            barycentric_gradient_gram(cell, coords, dim).ok_or_else(|| {
                                TopologyError::PointCloudError(format!(
                                    "hodge_star_operators: top-dimensional simplex at index \
                                     {cell_idx} is degenerate, so the barycentric gradients it \
                                     needs do not exist"
                                ))
                            })?,
                        ),
                    };
                    let m = cell.vertices.len();
                    mass += whitney_self_mass(
                        &local,
                        gram,
                        m,
                        primal_volumes[max_dim][cell_idx],
                        max_dim,
                    )
                    .ok_or_else(|| {
                        TopologyError::PointCloudError(format!(
                            "hodge_star_operators: Whitney mass unavailable for grade {k_dim} \
                             simplex {i}"
                        ))
                    })?;
                }
                mass
            };

            let power = max_dim as i32 - 2 * k_dim as i32;
            let mass = scale(mass_val, -exponent * power);
            if !mass.is_finite() || (mass == T::zero() && mass_val != T::zero()) {
                return Err(TopologyError::PointCloudError(format!(
                    "hodge_star_operators: the mass of grade {k_dim} simplex {i} is outside the \
                     range of the scalar type"
                )));
            }
            triplets.push((i, i, mass));
        }

        hodge_ops.push(CsrMatrix::from_triplets(count, count, &triplets).unwrap());
    }

    Ok(hodge_ops)
}
