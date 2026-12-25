/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Lazy Hodge ⋆ population for `SimplicialComplex<T>`.
//!
//! The operators are the mass matrices of the Whitney forms. At the grades `1 ≤ k < n` they are
//! the full Galerkin matrices `M[σ,τ] = ∫ W_σ · W_τ dV`, which couple the simplices that share a
//! top cell. With this `M₁` the Laplacian `M₀⁻¹ d₀ᵀ M₁ d₀` of a 0-form is the cotangent
//! (linear finite element) Laplacian, which is exact on quadratic functions at the vertices of a
//! regular mesh; the diagonal of `M₁` alone is not. The vertex grade is lumped to `∫ λ_i dV`, and
//! at the top grade the matrix is the diagonal `1/|T|`.
//!
//! The build is a single `pub(crate)` function the lazy accessor invokes on first read, so a
//! triangulated complex pays for the Hodge ⋆ surface only when a caller consumes it.
//!
//! That separates the two kinds of consumer. Topological ones — TDA, clique complexes, Euler
//! characteristics — never reach this path and need satisfy no geometric precondition. Geometric
//! ones — DEC, Hodge ⋆, the Laplacian — see the `"top-dimensional simplex below tolerance"` error
//! at the point of access, since the degeneracy rejection lives here rather than in
//! `PointCloud::triangulate`.

use crate::utils::unit_scale::{normalize_points, scale};
use crate::{Simplex, Skeleton, TopologyError};
use deep_causality_algebra::RealField;
use deep_causality_linear::{CsrMatrix, DenseMatrix, determinant};
use deep_causality_num::FromPrimitive;
use std::collections::{BTreeMap, HashMap};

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
/// top-volume threshold compare in [`build_whitney_hodge_star`].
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

/// A top cell in a unit of length of its own, in which products of its lengths stay in range.
struct TopCell<T> {
    /// The cell on the vertices `0..=n` of `points`.
    simplex: Simplex,
    points: Vec<T>,
    /// The new unit is `2^-exponent` of the caller's.
    exponent: i32,
    volume: T,
    /// The gradient Gram, computed at the first intermediate grade.
    gram: Option<Vec<T>>,
}

impl<T> TopCell<T>
where
    T: RealField + FromPrimitive,
{
    fn new(cell: &Simplex, coords: &[T], dim: usize) -> Self {
        let mut points: Vec<T> = cell
            .vertices
            .iter()
            .flat_map(|&v| &coords[v * dim..(v + 1) * dim])
            .copied()
            .collect();
        let exponent = normalize_points(&mut points, dim);
        let simplex = Simplex::new((0..cell.vertices.len()).collect());
        let volume = simplex_volume(&simplex, &points, dim);
        Self {
            simplex,
            points,
            exponent,
            volume,
            gram: None,
        }
    }

    /// A mass of this cell, computed in its own unit, in the caller's unit. `power` is the power
    /// of the length in a mass of the grade, `n − 2k`.
    fn in_callers_unit(&self, mass: T, power: i32) -> T {
        scale(mass, -self.exponent * power)
    }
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

/// `∫_T W_σ · W_τ dV`, the mass of a pair of Whitney k-forms on a cell that carries both
/// simplices.
///
/// With `W_σ = k! Σ_l (−1)^l λ_{i_l} dλ_{i_0} ∧ … ∧ ^dλ_{i_l} ∧ … ∧ dλ_{i_k}` and
/// `∫_T λ_a λ_b dV = |T| (1 + δ_ab) / ((n+1)(n+2))`, expanding the product gives
///
/// ```text
/// (k!)^2 Σ_{l,m} (−1)^{l+m} ∫λ_{σ_l}λ_{τ_m} · det[ ∇λ_a · ∇λ_b ]
/// ```
///
/// where the determinant is the Gram of the index lists of σ and τ with positions `l` and `m`
/// removed — the inner product of two decomposable k-covectors. `sigma` and `tau` give the
/// vertices as positions within the cell's own vertex list.
fn whitney_mass<T>(
    sigma: &[usize],
    tau: &[usize],
    grad_gram: &[T],
    m: usize,
    volume: T,
    n: usize,
) -> Option<T>
where
    T: RealField + FromPrimitive,
{
    let k = sigma.len().checked_sub(1)?;
    let denom = <T as FromPrimitive>::from_usize((n + 1) * (n + 2))?;
    let two = <T as FromPrimitive>::from_f64(2.0)?;

    let mut total = T::zero();
    for l in 0..=k {
        for mm in 0..=k {
            let rows: Vec<usize> = (0..=k).filter(|t| *t != l).map(|t| sigma[t]).collect();
            let cols: Vec<usize> = (0..=k).filter(|t| *t != mm).map(|t| tau[t]).collect();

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
            let coincide = if sigma[l] == tau[mm] { two } else { T::one() };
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

/// The entries on and above the diagonal of the full Whitney mass matrix of an intermediate grade,
/// assembled cell by cell. The matrix is symmetric. `power` is that of [`TopCell::in_callers_unit`].
fn whitney_masses<T>(
    simplices: &[Simplex],
    top_cells: &[Simplex],
    cells: &mut [TopCell<T>],
    dim: usize,
    grade: usize,
    power: i32,
) -> Result<BTreeMap<(usize, usize), T>, TopologyError>
where
    T: RealField + FromPrimitive,
{
    let index: HashMap<&[usize], usize> = simplices
        .iter()
        .enumerate()
        .map(|(i, s)| (s.vertices.as_slice(), i))
        .collect();
    let mut entries: BTreeMap<(usize, usize), T> = BTreeMap::new();

    for (cell_idx, (cell, local)) in top_cells.iter().zip(cells).enumerate() {
        // The faces of the cell at this grade, as (index in the skeleton, positions in the cell).
        let mut faces: Vec<(usize, Vec<usize>)> = Vec::new();
        for positions in positions_of_faces(cell.vertices.len(), grade + 1) {
            // A simplex lists its vertices in ascending order, so the ascending positions name it.
            let labels: Vec<usize> = positions.iter().map(|&p| cell.vertices[p]).collect();
            if let Some(&i) = index.get(labels.as_slice()) {
                faces.push((i, positions));
            }
        }
        if faces.is_empty() {
            continue;
        }
        faces.sort_unstable();

        if local.gram.is_none() {
            local.gram = barycentric_gradient_gram(&local.simplex, &local.points, dim);
        }
        let gram = local.gram.as_deref().ok_or_else(|| {
            TopologyError::PointCloudError(format!(
                "hodge_star_operators: top-dimensional simplex at index {cell_idx} is \
                 degenerate, so the barycentric gradients it needs do not exist"
            ))
        })?;
        let m = cell.vertices.len();
        for (a, (i, sigma)) in faces.iter().enumerate() {
            for (j, tau) in &faces[a..] {
                let mass =
                    whitney_mass(sigma, tau, gram, m, local.volume, m - 1).ok_or_else(|| {
                        TopologyError::PointCloudError(format!(
                            "hodge_star_operators: Whitney mass unavailable for the grade {grade} \
                             simplices {i} and {j}"
                        ))
                    })?;
                *entries.entry((*i, *j)).or_insert_with(T::zero) +=
                    local.in_callers_unit(mass, power);
            }
        }
    }

    Ok(entries)
}

/// Every ascending choice of `size` positions out of `0..n`.
fn positions_of_faces(n: usize, size: usize) -> Vec<Vec<usize>> {
    (0..n)
        .fold(vec![Vec::new()], |chosen: Vec<Vec<usize>>, p| {
            chosen
                .into_iter()
                .flat_map(|c| {
                    let with = (c.len() < size).then(|| c.iter().copied().chain([p]).collect());
                    core::iter::once(c).chain(with)
                })
                .collect()
        })
        .into_iter()
        .filter(|c| c.len() == size)
        .collect()
}

/// Builds the Hodge ⋆ operators, the Whitney mass matrices, for a simplicial complex from its
/// skeletons and the originating geometric data (coordinates + ambient
/// dimension).
///
/// Returns `Err(TopologyError::PointCloudError)` when the complex contains a
/// top-dimensional simplex of volume at most `T::epsilon() * 100` times the
/// `n`-th power of its longest edge, with `n` the dimension of the simplex. Where
/// `√ε / n!` is smaller, as for `BFloat16`, it takes the place of the factor. The
/// bound does not depend on the unit of length. The error message contains the
/// substrings `"top-dimensional simplex"` and `"below tolerance"` plus the
/// offending simplex index. A mass that `T` cannot represent is an error too.
///
/// Each top cell is measured in a unit of length of its own, so cells of very different size, and
/// cells far from the origin, keep their shape.
///
/// Empty complexes (no skeletons) return `Ok(Vec::new())`.
pub(crate) fn build_whitney_hodge_star<T>(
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

    let top_cells = &skeletons[max_dim].simplices;
    let mut cells: Vec<TopCell<T>> = top_cells
        .iter()
        .map(|cell| TopCell::new(cell, coords, dim))
        .collect();

    let hundred = <T as FromPrimitive>::from_f64(100.0).expect("100.0 fits in every RealField");
    // `n!` times a volume is at most the `n`-th power of the longest edge, so `√ε / n!` is a small
    // part of it at every precision, also where 100·ε is close to one.
    let n_factorial = (1..=max_dim).fold(T::one(), |product, i| {
        product * <T as FromPrimitive>::from_usize(i).expect("a dimension fits in every RealField")
    });
    let (hundred_eps, root) = (T::epsilon() * hundred, T::epsilon().sqrt() / n_factorial);
    let tolerance = if root < hundred_eps {
        root
    } else {
        hundred_eps
    };
    let max_dim_plus_one =
        <T as FromPrimitive>::from_usize(max_dim + 1).expect("max_dim + 1 fits in every RealField");

    // Every top-dimensional volume is checked before any grade is built. The top grade divides by
    // these volumes and the intermediate grades read the barycentric gradients of these cells,
    // which do not exist for a degenerate one; checking here names the degeneracy as such rather
    // than as a failure to invert an edge-Gram at grade 1.
    // At `max_dim == 0` the top grade is the vertex grade, which the `k == 0` arm builds from dual
    // volumes, so a vertexless cell there is given no mass rather than rejected.
    if max_dim >= 1 {
        for (i, cell) in cells.iter().enumerate() {
            if cell.volume <= tolerance * extent_volume(&cell.simplex, &cell.points, dim) {
                return Err(TopologyError::PointCloudError(format!(
                    "hodge_star_operators: top-dimensional simplex at index {i} has volume below tolerance relative to its longest edge to the power {max_dim}, indicating degenerate input geometry"
                )));
            }
        }
    }

    // The top cells incident on each vertex, in cell order, which the vertex grade sums over.
    // A cell with a repeated vertex is listed twice under it, which changes nothing: such a cell
    // has zero volume, and above `max_dim == 0` the threshold check has already rejected it.
    let mut vertex_star: Vec<Vec<usize>> = Vec::new();
    for (cell_idx, cell) in top_cells.iter().enumerate() {
        for &v in &cell.vertices {
            if v >= vertex_star.len() {
                vertex_star.resize_with(v + 1, Vec::new);
            }
            vertex_star[v].push(cell_idx);
        }
    }

    let mut hodge_ops = Vec::with_capacity(skeletons.len());

    for (k_dim, skeleton) in skeletons.iter().enumerate() {
        let simplices = &skeleton.simplices;
        let power = max_dim as i32 - 2 * k_dim as i32;
        let masses = if k_dim > 0 && k_dim < max_dim {
            whitney_masses(simplices, top_cells, &mut cells, dim, k_dim, power)?
        } else {
            simplices
                .iter()
                .enumerate()
                .map(|(i, simplex)| {
                    if k_dim > 0 {
                        // Positive: every top volume cleared the threshold above.
                        let cell = &cells[i];
                        return ((i, i), cell.in_callers_unit(T::one() / cell.volume, power));
                    }
                    let mut dual_vol = T::zero();
                    // The star is keyed by vertex label, which is the position in the skeleton
                    // only when the labels are contiguous.
                    let star = simplex.vertices.first().and_then(|&v| vertex_star.get(v));
                    for &cell_idx in star.map_or(&[][..], Vec::as_slice) {
                        let cell = &cells[cell_idx];
                        dual_vol += cell.in_callers_unit(cell.volume, power);
                    }
                    ((i, i), dual_vol / max_dim_plus_one)
                })
                .collect()
        };

        let mut triplets = Vec::with_capacity(2 * masses.len());
        for ((i, j), mass) in masses {
            // This also covers a mass too small for `T`. The vertices carry the volumes and the top
            // grade their reciprocals, so one of the two grades overflows with such a cell.
            if !mass.is_finite() {
                return Err(TopologyError::PointCloudError(format!(
                    "hodge_star_operators: the mass of grade {k_dim} simplices {i} and {j} is \
                     outside the range of the scalar type"
                )));
            }
            triplets.push((i, j, mass));
            if i != j {
                triplets.push((j, i, mass));
            }
        }

        let count = simplices.len();
        hodge_ops.push(
            CsrMatrix::from_triplets(count, count, &triplets).map_err(|e| {
                TopologyError::PointCloudError(format!("hodge_star_operators: {e}"))
            })?,
        );
    }

    Ok(hodge_ops)
}
