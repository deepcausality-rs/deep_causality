/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the gamma matrices, their blade products and the dual basis.
//!
//! Every entry is an integer, so all comparisons are exact.

use deep_causality_metric::Metric;
use deep_causality_multivector::{
    CausalMultiVector, get_basis_gammas, get_dual_basis_gammas, get_gammas, matrix_dim, num_blades,
};
use deep_causality_tensor::CausalTensor;

type Matrix = Vec<f64>;

/// Splits a `[count, d, d]` tensor into its row-major matrices.
fn matrices(tensor: CausalTensor<f64>) -> (usize, Vec<Matrix>) {
    let shape = tensor.shape().to_vec();
    assert_eq!(shape.len(), 3);
    assert_eq!(shape[1], shape[2]);
    let d = shape[1];
    let split: Vec<Matrix> = tensor
        .as_slice()
        .chunks(d * d)
        .map(<[f64]>::to_vec)
        .collect();
    assert_eq!(split.len(), shape[0]);
    (d, split)
}

fn mul(d: usize, a: &Matrix, b: &Matrix) -> Matrix {
    (0..d * d)
        .map(|n| (0..d).map(|k| a[n / d * d + k] * b[k * d + n % d]).sum())
        .collect()
}

fn scaled_identity(d: usize, s: f64) -> Matrix {
    (0..d * d)
        .map(|n| if n / d == n % d { s } else { 0.0 })
        .collect()
}

fn anticommutator(d: usize, a: &Matrix, b: &Matrix) -> Matrix {
    mul(d, a, b)
        .iter()
        .zip(mul(d, b, a))
        .map(|(x, y)| x + y)
        .collect()
}

#[test]
fn test_matrix_dim_and_num_blades() {
    // D = 2^ceil(n / 2) and 2^n blades.
    let expected = [(1, 1), (2, 2), (2, 4), (4, 8), (4, 16), (8, 32), (8, 64)];
    for (n, (dim, blades)) in expected.into_iter().enumerate() {
        assert_eq!(matrix_dim(n), dim, "matrix_dim({n})");
        assert_eq!(num_blades(n), blades, "num_blades({n})");
    }
}

#[test]
fn test_tensor_shapes() {
    for n in 0..=5 {
        let metric = Metric::Euclidean(n);
        let (d, b) = (matrix_dim(n), num_blades(n));
        assert_eq!(get_gammas::<f64>(&metric).shape(), &[n, d, d]);
        assert_eq!(get_basis_gammas::<f64>(&metric).shape(), &[b, d, d]);
        assert_eq!(get_dual_basis_gammas::<f64>(&metric).shape(), &[b, d, d]);
    }
}

#[test]
fn test_gammas_satisfy_the_clifford_relation() {
    // {γ_i, γ_j} = 2 g_ij I, for positive and null generators in any order.
    let sign_patterns: [&[i32]; 10] = [
        &[1],
        &[0],
        &[1, 1],
        &[1, 0],
        &[0, 1],
        &[1, 1, 1],
        &[1, 1, 0],
        &[0, 1, 1],
        &[1, 0, 1],
        &[0, 0, 1],
    ];
    for signs in sign_patterns {
        let metric = Metric::from_signs(signs).expect("valid signs");
        let (d, gammas) = matrices(get_gammas::<f64>(&metric));
        for i in 0..signs.len() {
            for j in 0..signs.len() {
                let g_ij = if i == j { f64::from(signs[i]) } else { 0.0 };
                assert_eq!(
                    anticommutator(d, &gammas[i], &gammas[j]),
                    scaled_identity(d, 2.0 * g_ij),
                    "generators {i}, {j} of {signs:?}"
                );
            }
        }
    }
}

#[test]
fn test_every_euclidean_generator_squares_to_the_identity() {
    for n in 1..=7 {
        let (d, gammas) = matrices(get_gammas::<f64>(&Metric::Euclidean(n)));
        for (i, g) in gammas.iter().enumerate() {
            assert_eq!(mul(d, g, g), scaled_identity(d, 1.0), "γ_{i} of Cl({n})");
        }
    }
}

#[test]
fn test_generators_of_one_level_and_even_generators_anticommute() {
    // Generators 2k and 2k + 1 share tensor factor k; even generators sit on distinct factors.
    for n in 2..=7 {
        let (d, gammas) = matrices(get_gammas::<f64>(&Metric::Euclidean(n)));
        for i in (0..n).step_by(2) {
            for j in (i + 1..n).filter(|&j| j == i + 1 || j % 2 == 0) {
                assert_eq!(
                    anticommutator(d, &gammas[i], &gammas[j]),
                    scaled_identity(d, 0.0),
                    "generators {i}, {j} of Cl({n})"
                );
            }
        }
    }
}

#[test]
fn test_basis_gammas_multiply_like_the_blades() {
    // Γ_I Γ_J = ± Γ_{I xor J}, with the sign of the coefficient product e_I e_J.
    for n in 0..=3 {
        let metric = Metric::Euclidean(n);
        let blades = num_blades(n);
        let (d, basis) = matrices(get_basis_gammas::<f64>(&metric));
        let blade = |i: usize| {
            let data = (0..blades).map(|k| if k == i { 1.0 } else { 0.0 });
            CausalMultiVector::new(data.collect(), metric).expect("2^n coefficients")
        };
        assert_eq!(basis[0], scaled_identity(d, 1.0));
        for i in 0..blades {
            for j in 0..blades {
                let product = blade(i) * blade(j);
                let sign: f64 = product.data()[i ^ j];
                assert_eq!(sign.abs(), 1.0);
                let expected: Matrix = basis[i ^ j].iter().map(|x| sign * x).collect();
                assert_eq!(
                    mul(d, &basis[i], &basis[j]),
                    expected,
                    "Γ_{i} Γ_{j}, n = {n}"
                );
            }
        }
    }
}

#[test]
fn test_single_generator_blades_are_the_generators() {
    for n in 1..=5 {
        let metric = Metric::Euclidean(n);
        let (_, gammas) = matrices(get_gammas::<f64>(&metric));
        let (_, basis) = matrices(get_basis_gammas::<f64>(&metric));
        for (i, g) in gammas.iter().enumerate() {
            assert_eq!(&basis[1 << i], g, "blade of generator {i} in Cl({n})");
        }
    }
}

#[test]
fn test_dual_basis_is_the_transposed_inverse() {
    for n in 0..=5 {
        let metric = Metric::Euclidean(n);
        let (d, basis) = matrices(get_basis_gammas::<f64>(&metric));
        let (_, dual) = matrices(get_dual_basis_gammas::<f64>(&metric));
        for (i, (b, dual_b)) in basis.iter().zip(&dual).enumerate() {
            let inverse: Matrix = (0..d * d).map(|n| dual_b[n % d * d + n / d]).collect();
            assert_eq!(
                mul(d, b, &inverse),
                scaled_identity(d, 1.0),
                "blade {i}, n = {n}"
            );
        }
    }
}

#[test]
fn test_dual_basis_is_trace_orthogonal() {
    // Σ_rc Γ_I[r, c] Dual_J[r, c] = Tr(Γ_I Γ_J⁻¹) = D δ_IJ
    for n in 0..=5 {
        let metric = Metric::Euclidean(n);
        let (d, basis) = matrices(get_basis_gammas::<f64>(&metric));
        let (_, dual) = matrices(get_dual_basis_gammas::<f64>(&metric));
        for (i, b) in basis.iter().enumerate() {
            for (j, dual_b) in dual.iter().enumerate() {
                let trace: f64 = b.iter().zip(dual_b).map(|(x, y)| x * y).sum();
                let expected = if i == j { d as f64 } else { 0.0 };
                assert_eq!(trace, expected, "blades {i}, {j}, n = {n}");
            }
        }
    }
}
