/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the discrete exterior calculus on irregular simplicial meshes: nilpotency and
//! adjointness of `d` and `δ`, the scaling of `δ` with the mesh size, and the Hodge decomposition
//! on a contractible domain.

use deep_causality_algebra::{Real, RealField};
use deep_causality_linear::CsrMatrix;
use deep_causality_num::{BFloat16, Float, Float106, FromPrimitive};
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, HodgeDecomposeOptions, Manifold, PointCloud, ReggeGeometry, Simplex,
    SimplicialComplex, SimplicialManifold, Skeleton,
};

/// The signed volume of the top simplex in the coordinates.
fn signed_volume(top: &[usize], coords: &[f64], dim: usize) -> f64 {
    let e = |i: usize, a: usize| coords[top[i] * dim + a] - coords[top[0] * dim + a];
    let minor = |a: usize, b: usize| e(1, a) * e(2, b) - e(1, b) * e(2, a);
    if dim == 2 {
        minor(0, 1) / 2.0
    } else {
        (e(3, 0) * minor(1, 2) - e(3, 1) * minor(0, 2) + e(3, 2) * minor(0, 1)) / 6.0
    }
}

/// The complex spanned by `tops` with the boundary `∂[v₀…v_k] = Σ (−1)^i [v₀…v̂_i…v_k]`, where
/// the top simplices carry the orientation of the ambient space.
fn mesh(tops: &[Vec<usize>], coords: &[f64], dim: usize) -> SimplicialManifold<f64, f64> {
    let mut cells: Vec<Vec<Vec<usize>>> = vec![Vec::new(); dim + 1];
    for top in tops {
        for mask in 1u32..(1 << (dim + 1)) {
            let cell: Vec<usize> = (0..=dim)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| top[i])
                .collect();
            cells[cell.len() - 1].push(cell);
        }
    }
    for grade in &mut cells {
        grade.sort();
        grade.dedup();
    }
    let boundaries: Vec<CsrMatrix<i8>> = (1..=dim)
        .map(|k| {
            let mut entries = Vec::new();
            for (column, cell) in cells[k].iter().enumerate() {
                for i in 0..=k {
                    let mut face = cell.clone();
                    face.remove(i);
                    let row = cells[k - 1]
                        .binary_search(&face)
                        .expect("faces are present");
                    let flip = k == dim && signed_volume(cell, coords, dim) < 0.0;
                    let sign = if (i % 2 == 1) != flip { -1i8 } else { 1 };
                    entries.push((row, column, sign));
                }
            }
            CsrMatrix::from_triplets(cells[k - 1].len(), cells[k].len(), &entries)
                .expect("indices are in range")
        })
        .collect();
    let coboundaries = boundaries.iter().map(|b| b.transpose()).collect();
    let skeletons = cells
        .iter()
        .enumerate()
        .map(|(k, c)| Skeleton::new(k, c.iter().cloned().map(Simplex::new).collect()))
        .collect();
    let edges = cells[1].len();
    let total = cells.iter().map(Vec::len).sum();
    let complex =
        SimplicialComplex::with_geometry(skeletons, boundaries, coboundaries, coords.to_vec(), dim);
    let metric = ReggeGeometry::new(
        CausalTensor::new(vec![1.0; edges], vec![edges]).expect("lengths agree"),
    );
    let data = CausalTensor::new(vec![0.0; total], vec![total]).expect("lengths agree");
    Manifold::with_metric(complex, data, Some(metric), 0).expect("the mesh is a manifold")
}

/// The vertices of [`fan`] and [`cube`] at scale one.
const FAN: [f64; 14] = [
    0.1, -0.05, 1.0, 0.1, 0.6, 0.9, -0.4, 1.1, -1.2, 0.0, -0.5, -0.8, 0.7, -1.0,
];
const CUBE: [f64; 24] = [
    0.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.0, 1.2, 0.1, 1.1, 1.0, 0.0, 0.1, 0.0, 0.9, 1.0, 0.0, 1.0, 0.0,
    1.0, 1.1, 1.2, 1.3, 1.0,
];

/// A fan of six unequal triangles around an interior vertex.
fn fan(scale: f64) -> SimplicialManifold<f64, f64> {
    let tops = [
        vec![0, 1, 2],
        vec![0, 2, 3],
        vec![0, 3, 4],
        vec![0, 4, 5],
        vec![0, 5, 6],
        vec![0, 1, 6],
    ];
    mesh(&tops, &FAN.map(|x| x * scale), 2)
}

/// A distorted cube cut into six unequal tetrahedra around its diagonal.
fn cube(scale: f64) -> SimplicialManifold<f64, f64> {
    let tops = [
        vec![0, 1, 3, 7],
        vec![0, 1, 5, 7],
        vec![0, 2, 3, 7],
        vec![0, 2, 6, 7],
        vec![0, 4, 5, 7],
        vec![0, 4, 6, 7],
    ];
    mesh(&tops, &CUBE.map(|x| x * scale), 3)
}

fn count(m: &SimplicialManifold<f64, f64>, k: usize) -> usize {
    m.complex().skeletons()[k].simplices().len()
}

/// Integers in `[-9, 9]`.
fn cochain(len: usize, seed: usize) -> Vec<f64> {
    (0..len)
        .map(|i| ((i * i * 7 + i * 5 + seed) % 19) as f64 - 9.0)
        .collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn sup(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn d_and_delta_are_nilpotent_and_adjoint_on_irregular_meshes() {
    for (dim, m) in [(2, fan(1.0)), (3, cube(1.0))] {
        for k in 0..dim {
            let alpha = cochain(count(&m, k), 3 + k);
            let beta = cochain(count(&m, k + 1), 8 + k);
            let d_alpha = m.exterior_derivative_of(&alpha, k);
            assert!(sup(d_alpha.as_slice()) > 0.0);
            let dd = m.exterior_derivative_of(d_alpha.as_slice(), k + 1);
            assert_eq!(sup(dd.as_slice()), 0.0, "dd at grade {k} in {dim}D");

            let delta = m.codifferential_of(&beta, k + 1);
            let lhs = dot(d_alpha.as_slice(), m.hodge_star_of(&beta, k + 1).as_slice());
            let rhs = dot(&alpha, m.hodge_star_of(delta.as_slice(), k).as_slice());
            assert!(lhs.abs() > 1e-3);
            assert!(
                (lhs - rhs).abs() <= 1e-10,
                "grade {k} in {dim}D: {lhs} vs {rhs}"
            );
            if k > 0 {
                let dd = m.codifferential_of(delta.as_slice(), k);
                assert!(sup(dd.as_slice()) <= 1e-11 * sup(delta.as_slice()));
            }
        }
    }
}

/// Scaling the coordinates by `s` multiplies `δ` by `s⁻²`, down to vertex masses near `1e-13`.
#[test]
fn codifferential_scales_with_the_inverse_square_of_the_mesh_size() {
    let (fine, finer) = (2.0_f64.powi(-13), 2.0_f64.powi(-20));
    for (dim, unit, small, s) in [
        (2, fan(1.0), fan(finer), finer),
        (3, cube(1.0), cube(fine), fine),
    ] {
        for k in 1..=dim {
            let beta = cochain(count(&unit, k), 8 + k);
            let expected = unit.codifferential_of(&beta, k);
            let got = small.codifferential_of(&beta, k);
            let size = sup(expected.as_slice());
            assert!(size > 1e-3);
            for (g, e) in got.as_slice().iter().zip(expected.as_slice()) {
                assert!((g * s * s - e).abs() <= 1e-10 * size, "grade {k} in {dim}D");
            }
        }
    }
}

#[test]
fn decomposition_of_a_contractible_mesh_has_no_harmonic_part_above_grade_zero() {
    let options = HodgeDecomposeOptions {
        tolerance: Some(1e-13),
        max_iterations: Some(2000),
    };
    for (dim, m) in [(2, fan(1.0)), (3, cube(1.0))] {
        for k in 0..=dim {
            let form = cochain(count(&m, k), 3 + k);
            let field = CausalTensor::new(form.clone(), vec![form.len()]).expect("lengths agree");
            let parts = m
                .hodge_decompose_opts(&field, k, &options)
                .expect("the solve converges");
            let (a, b, h) = (
                parts.exact().as_slice(),
                parts.co_exact().as_slice(),
                parts.harmonic().as_slice(),
            );
            for (i, w) in form.iter().enumerate() {
                assert!((a[i] + b[i] + h[i] - w).abs() <= 1e-13);
            }
            assert!(sup(m.exterior_derivative_of(a, k).as_slice()) <= 1e-8);
            assert!(sup(m.codifferential_of(b, k).as_slice()) <= 1e-8);
            if k == 0 {
                // The harmonic functions are the constants, here the mass-weighted mean.
                let mass = m.hodge_star_of(&vec![1.0; form.len()], 0);
                let mean = dot(mass.as_slice(), &form) / mass.as_slice().iter().sum::<f64>();
                assert!(
                    h.iter().all(|x| (x - mean).abs() <= 1e-9),
                    "{h:?} vs {mean}"
                );
            } else {
                assert!(sup(h) <= 1e-8, "grade {k} in {dim}D: {h:?}");
            }
        }
    }
}

/// `x² + y²` has the Laplacian 4, so the positive `δd` is −4. The linear finite-element Laplacian
/// is exact on a quadratic at the interior vertices of a regular mesh: equilateral, right-angled and
/// stretched triangles.
#[test]
fn the_vertex_laplacian_is_exact_on_a_quadratic_over_a_regular_mesh() {
    for (hx, hy, shear) in [(1.0, 0.75f64.sqrt(), 0.5), (0.1, 0.1, 0.0), (0.5, 2.0, 0.0)] {
        let n = 5;
        let coords: Vec<f64> = (0..n * n)
            .flat_map(|i| {
                [
                    (i % n) as f64 * hx + (i / n) as f64 * shear,
                    (i / n) as f64 * hy,
                ]
            })
            .collect();
        let tops: Vec<Vec<usize>> = (0..n * n)
            .filter(|i| i % n < n - 1 && i / n < n - 1)
            .flat_map(|i| [vec![i, i + 1, i + n], vec![i + 1, i + n, i + n + 1]])
            .collect();
        let m = mesh(&tops, &coords, 2);
        let f: Vec<f64> = coords
            .chunks(2)
            .map(|x| x[0] * x[0] + x[1] * x[1])
            .collect();
        let laplacian = m.codifferential_of(m.exterior_derivative_of(&f, 0).as_slice(), 1);
        for i in
            (0..n * n).filter(|i| (1..n - 1).contains(&(i % n)) && (1..n - 1).contains(&(i / n)))
        {
            let value = laplacian.as_slice()[i];
            assert!(
                (value + 4.0).abs() < 1e-9,
                "({hx}, {hy}, {shear}) vertex {i}: {value}"
            );
        }
    }
}

/// Whitney forms contain the constant fields, so the mass matrices integrate the product of two
/// constant fields exactly: `⟨a, b⟩ = (a · b) |Ω|`, at every grade and on every mesh. The lumped
/// vertex mass does so for constant functions.
#[test]
fn the_mass_matrices_integrate_constant_fields_exactly() {
    let a = [0.7, -1.3, 0.4];
    let b = [2.0, 0.6, -1.1];
    for (dim, m, coords) in [(2, fan(1.0), &FAN[..]), (3, cube(1.0), &CUBE[..])] {
        let stars = m.complex().hodge_star_operators().expect("a regular mesh");
        let volumes: Vec<f64> = m.complex().skeletons()[dim]
            .simplices()
            .iter()
            .map(|s| signed_volume(s.vertices(), coords, dim).abs())
            .collect();
        let volume: f64 = volumes.iter().sum();
        let edge = |s: usize, t: usize, x: usize| coords[t * dim + x] - coords[s * dim + x];
        let inner = |k: usize, u: &[f64], v: &[f64]| -> f64 {
            let n = count(&m, k);
            (0..n)
                .flat_map(|i| (0..n).map(move |j| (i, j)))
                .map(|(i, j)| u[i] * stars[k].get_value_at(i, j) * v[j])
                .sum()
        };

        // At the vertices a constant function, at the top grade a constant density.
        let values = |c: f64| vec![c; count(&m, 0)];
        let masses = |c: f64| -> Vec<f64> { volumes.iter().map(|v| c * v).collect() };
        for (k, u, v) in [
            (0, values(a[0]), values(b[0])),
            (dim, masses(a[0]), masses(b[0])),
        ] {
            let found = inner(k, &u, &v);
            assert!(
                (found - a[0] * b[0] * volume).abs() < 1e-12,
                "grade {k} in {dim}D: {found}"
            );
        }

        let line = |w: &[f64; 3]| -> Vec<f64> {
            m.complex().skeletons()[1]
                .simplices()
                .iter()
                .map(|s| {
                    (0..dim)
                        .map(|x| w[x] * edge(s.vertices()[0], s.vertices()[1], x))
                        .sum()
                })
                .collect()
        };
        let product: f64 = (0..dim).map(|x| a[x] * b[x]).sum();
        let found = inner(1, &line(&a), &line(&b));
        assert!((found - product * volume).abs() < 1e-12, "{dim}D: {found}");

        if dim == 3 {
            let flux = |w: &[f64; 3]| -> Vec<f64> {
                m.complex().skeletons()[2]
                    .simplices()
                    .iter()
                    .map(|s| {
                        let e = |t: usize, x: usize| edge(s.vertices()[0], s.vertices()[t], x % 3);
                        (0..3)
                            .map(|x| {
                                let area = e(1, x + 1) * e(2, x + 2) - e(1, x + 2) * e(2, x + 1);
                                w[x] * area / 2.0
                            })
                            .sum()
                    })
                    .collect()
            };
            let found = inner(2, &flux(&a), &flux(&b));
            assert!((found - product * volume).abs() < 1e-12, "fluxes: {found}");
        }
    }
}

/// Fixing an edge leaves the masked gradient M₁-orthogonal only for a diagonal `M₁`, so the
/// constrained projections refuse the coupled mass of a triangulation. The unconstrained one
/// removes the divergence.
#[test]
fn only_the_unconstrained_leray_projection_takes_a_coupled_mass() {
    let m = fan(1.0);
    let n1 = count(&m, 1);
    let field = CausalTensor::new(cochain(n1, 5), vec![n1]).expect("lengths agree");

    let projected = m.leray_project(&field).expect("the solve converges");
    let divergence = m.codifferential_of(projected.projected().as_slice(), 1);
    assert!(sup(divergence.as_slice()) < 1e-8, "{divergence:?}");

    let refused = m.leray_project_constrained_opts(&field, &[0], &HodgeDecomposeOptions::default());
    assert!(
        matches!(&refused, Err(e) if e.to_string().contains("diagonal grade-1 Hodge star")),
        "{refused:?}"
    );
}

/// Triangles `10⁴` times longer than high make the edge mass so stiff that the conjugate gradient
/// takes more than two steps per edge, and `δ` still solves `M₁ δβ = ∂₂ M₂ β`.
#[test]
fn delta_converges_on_a_mesh_of_flat_triangles() {
    let height = 1e-4;
    let points: Vec<f64> = (0..60)
        .flat_map(|v| {
            let (column, row) = (v / 3, v % 3);
            let shift = ((column * 7 + row * 5) % 11) as f64 / 11.0;
            [
                column as f64 + 0.3 * shift,
                (row as f64 + 0.2 * shift) * height,
            ]
        })
        .collect();
    let complex = PointCloud::new(
        CausalTensor::new(points.clone(), vec![60, 2]).expect("60 points"),
        CausalTensor::new(vec![0.0; 60], vec![60]).expect("one item per point"),
        0,
    )
    .and_then(|cloud| cloud.triangulate_delaunay())
    .expect("a strip triangulates");
    let tops: Vec<Vec<usize>> = complex.skeletons()[2]
        .simplices()
        .iter()
        .map(|t| t.vertices().clone())
        .collect();
    let m = mesh(&tops, &points, 2);

    let beta = cochain(tops.len(), 5);
    let delta = m.codifferential_of(&beta, 2);
    let left = m.hodge_star_of(delta.as_slice(), 1);
    let weighted = m.hodge_star_of(&beta, 2);
    let boundary = m.complex().boundary_matrix(2);
    let right: Vec<f64> = (0..count(&m, 1))
        .map(|i| {
            (0..tops.len())
                .map(|j| f64::from(boundary.get_value_at(i, j)) * weighted.as_slice()[j])
                .sum()
        })
        .collect();
    for (l, r) in left.as_slice().iter().zip(&right) {
        assert!((l - r).abs() <= 1e-10 * sup(&right), "{l} vs {r}");
    }
}

/// The division by the diagonal vertex mass keeps a NaN at the vertices it reaches, and the solve
/// with the coupled edge mass returns NaN at every edge.
#[test]
fn a_nan_stays_local_under_a_diagonal_mass_only() {
    let m = fan(1.0);
    let edges = m.complex().skeletons()[1].simplices();
    let mut form = cochain(edges.len(), 5);
    let outer = edges.iter().position(|e| e.vertices() == &[1, 2]);
    form[outer.expect("an edge of the hull")] = f64::NAN;
    // The edge 12 is coupled to the edges of the triangle 012.
    let delta = m.codifferential_of(&form, 1);
    let reached: Vec<bool> = delta.as_slice().iter().map(|x| x.is_nan()).collect();
    assert_eq!(reached, [true, true, true, false, false, false, false]);

    let mut form = cochain(count(&m, 2), 5);
    form[0] = f64::NAN;
    let delta = m.codifferential_of(&form, 2);
    assert!(delta.as_slice().iter().all(|x| x.is_nan()), "{delta:?}");
}

/// `M₁ δβ = ∂₂ M₂ β` on two triangles, to the resolution of the scalar.
fn assert_delta_solves_the_edge_mass_system<R>()
where
    R: RealField
        + Float
        + MaybeParallel
        + FromPrimitive
        + Default
        + std::iter::Sum
        + std::fmt::Debug,
{
    let r = |x: f64| R::from_f64(x).expect("the value lifts");
    let points = [0.0, 0.0, 4.0, 0.0, 3.5, 3.0, 0.5, 3.5].map(r);
    let complex = PointCloud::new(
        CausalTensor::new(points.to_vec(), vec![4, 2]).expect("four points"),
        CausalTensor::new(vec![R::one(); 4], vec![4]).expect("one weight per point"),
        0,
    )
    .and_then(|cloud| cloud.triangulate_delaunay())
    .expect("a convex quadrilateral triangulates");
    let (n1, n2) = (complex.num_cells(1), complex.num_cells(2));
    assert!(n1 == 5 && n2 == 2, "{n1} edges, {n2} triangles");
    let metric = ReggeGeometry::new(
        CausalTensor::new(vec![R::one(); n1], vec![n1]).expect("one length per edge"),
    );
    let total = 4 + n1 + n2;
    let data = CausalTensor::new(vec![R::zero(); total], vec![total]).expect("lengths agree");
    let m = Manifold::with_metric(complex, data, Some(metric), 0).expect("the mesh is a manifold");

    let beta = [r(1.0), r(-0.5)];
    let delta = m.codifferential_of(&beta, 2);
    let stars = m.complex().hodge_star_operators().expect("a regular mesh");
    let boundary = m.complex().boundary_matrix(2);
    let right: Vec<R> = (0..n1)
        .map(|i| {
            (0..n2).fold(R::zero(), |acc, j| {
                let weighted = stars[2].get_value_at(j, j) * beta[j];
                match boundary.get_value_at(i, j) {
                    0 => acc,
                    s if s > 0 => acc + weighted,
                    _ => acc - weighted,
                }
            })
        })
        .collect();
    let magnitude = right.iter().fold(R::zero(), |m, &x| m + Real::abs(x));
    let tolerance = r(8.0) * <R as Real>::epsilon() * magnitude;
    for (i, &b) in right.iter().enumerate() {
        let left = (0..n1).fold(R::zero(), |acc, j| {
            acc + stars[1].get_value_at(i, j) * delta.as_slice()[j]
        });
        assert!(
            Real::abs(left - b) <= tolerance,
            "edge {i}: {left:?} vs {b:?}"
        );
    }
}

#[test]
fn delta_solves_the_edge_mass_system_in_every_precision() {
    assert_delta_solves_the_edge_mass_system::<f32>();
    assert_delta_solves_the_edge_mass_system::<f64>();
    assert_delta_solves_the_edge_mass_system::<Float106>();
    assert_delta_solves_the_edge_mass_system::<BFloat16>();
}
