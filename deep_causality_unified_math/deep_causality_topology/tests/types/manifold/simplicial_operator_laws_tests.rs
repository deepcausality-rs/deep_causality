/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the discrete exterior calculus on irregular simplicial meshes: nilpotency and
//! adjointness of `d` and `δ`, the scaling of `δ` with the mesh size, and the Hodge decomposition
//! on a contractible domain.

use deep_causality_linear::CsrMatrix;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    HodgeDecomposeOptions, Manifold, ReggeGeometry, Simplex, SimplicialComplex, SimplicialManifold,
    Skeleton,
};

/// Whether the top simplex is positively oriented in the coordinates.
fn is_positive(top: &[usize], coords: &[f64], dim: usize) -> bool {
    let e = |i: usize, a: usize| coords[top[i] * dim + a] - coords[top[0] * dim + a];
    let minor = |a: usize, b: usize| e(1, a) * e(2, b) - e(1, b) * e(2, a);
    let volume = if dim == 2 {
        minor(0, 1)
    } else {
        e(3, 0) * minor(1, 2) - e(3, 1) * minor(0, 2) + e(3, 2) * minor(0, 1)
    };
    volume > 0.0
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
                    let flip = k == dim && !is_positive(cell, coords, dim);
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

/// A fan of six unequal triangles around an interior vertex.
fn fan(scale: f64) -> SimplicialManifold<f64, f64> {
    let coords = [
        0.1, -0.05, 1.0, 0.1, 0.6, 0.9, -0.4, 1.1, -1.2, 0.0, -0.5, -0.8, 0.7, -1.0,
    ];
    let tops = [
        vec![0, 1, 2],
        vec![0, 2, 3],
        vec![0, 3, 4],
        vec![0, 4, 5],
        vec![0, 5, 6],
        vec![0, 1, 6],
    ];
    mesh(&tops, &coords.map(|x| x * scale), 2)
}

/// A distorted cube cut into six unequal tetrahedra around its diagonal.
fn cube(scale: f64) -> SimplicialManifold<f64, f64> {
    let coords = [
        0.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.0, 1.2, 0.1, 1.1, 1.0, 0.0, 0.1, 0.0, 0.9, 1.0, 0.0, 1.0,
        0.0, 1.0, 1.1, 1.2, 1.3, 1.0,
    ];
    let tops = [
        vec![0, 1, 3, 7],
        vec![0, 1, 5, 7],
        vec![0, 2, 3, 7],
        vec![0, 2, 6, 7],
        vec![0, 4, 5, 7],
        vec![0, 4, 6, 7],
    ];
    mesh(&tops, &coords.map(|x| x * scale), 3)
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
