/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Structure constants against explicit generator matrices.
//!
//! For matrices `T_a` that span a faithful representation, `[T_a, T_b] = κ Σ_c f^{abc} T_c` fixes
//! every structure constant, with `κ = i` for the Hermitian generators of the compact groups and
//! `κ = 1` for the real generators of SO(3,1) and SE(3). Antisymmetry and the Jacobi identity are
//! checked on the constants alone.

use deep_causality_num_complex::Complex;
use deep_causality_topology::{GaugeGroup, SE3, SO3_1, SU2, SU2_U1, SU3, SU3_SU2_U1, U1};

type C = Complex<f64>;

/// A square matrix, row-major.
#[derive(Clone)]
struct Matrix {
    n: usize,
    data: Vec<C>,
}

impl Matrix {
    /// The `n x n` matrix with the given `(row, column, value)` entries and zero elsewhere.
    fn sparse(n: usize, entries: &[(usize, usize, C)]) -> Self {
        let mut data = vec![Complex::new(0.0, 0.0); n * n];
        for &(r, c, v) in entries {
            data[r * n + c] = v;
        }
        Self { n, data }
    }

    /// `[self, other]`, entry by entry.
    fn commutator(&self, other: &Self) -> Vec<C> {
        let n = self.n;
        (0..n * n)
            .map(|rc| {
                let (r, c) = (rc / n, rc % n);
                (0..n).fold(Complex::new(0.0, 0.0), |acc, k| {
                    acc + self.data[r * n + k] * other.data[k * n + c]
                        - other.data[r * n + k] * self.data[k * n + c]
                })
            })
            .collect()
    }
}

fn re(x: f64) -> C {
    Complex::new(x, 0.0)
}

fn im(x: f64) -> C {
    Complex::new(0.0, x)
}

/// Pauli matrices over two, placed at `offset` in an `n x n` matrix.
fn su2_generators(n: usize, offset: usize) -> Vec<Matrix> {
    let (p, q) = (offset, offset + 1);
    vec![
        Matrix::sparse(n, &[(p, q, re(0.5)), (q, p, re(0.5))]),
        Matrix::sparse(n, &[(p, q, im(-0.5)), (q, p, im(0.5))]),
        Matrix::sparse(n, &[(p, p, re(0.5)), (q, q, re(-0.5))]),
    ]
}

/// Gell-Mann matrices over two (M. Gell-Mann, Phys. Rev. 125 (1962) 1067), in the leading 3x3
/// block of an `n x n` matrix.
fn su3_generators(n: usize) -> Vec<Matrix> {
    let s = 1.0 / (2.0 * 3.0_f64.sqrt());
    vec![
        Matrix::sparse(n, &[(0, 1, re(0.5)), (1, 0, re(0.5))]),
        Matrix::sparse(n, &[(0, 1, im(-0.5)), (1, 0, im(0.5))]),
        Matrix::sparse(n, &[(0, 0, re(0.5)), (1, 1, re(-0.5))]),
        Matrix::sparse(n, &[(0, 2, re(0.5)), (2, 0, re(0.5))]),
        Matrix::sparse(n, &[(0, 2, im(-0.5)), (2, 0, im(0.5))]),
        Matrix::sparse(n, &[(1, 2, re(0.5)), (2, 1, re(0.5))]),
        Matrix::sparse(n, &[(1, 2, im(-0.5)), (2, 1, im(0.5))]),
        Matrix::sparse(n, &[(0, 0, re(s)), (1, 1, re(s)), (2, 2, re(-2.0 * s))]),
    ]
}

/// Rotation generators `(J_i)_{jk} = -ε_{ijk}` on the axes starting at `offset`.
fn rotations(offset: usize) -> Vec<Matrix> {
    (0..3)
        .map(|i| {
            let (j, k) = (offset + (i + 1) % 3, offset + (i + 2) % 3);
            Matrix::sparse(4, &[(j, k, re(-1.0)), (k, j, re(1.0))])
        })
        .collect()
}

/// `[T_a, T_b] = κ Σ_c f^{abc} T_c` for every pair of generators.
fn assert_represents<G: GaugeGroup>(generators: &[Matrix], kappa: C) {
    let dim = G::LIE_ALGEBRA_DIM;
    assert_eq!(generators.len(), dim, "{}", G::name());
    for a in 0..dim {
        for b in 0..dim {
            let bracket = generators[a].commutator(&generators[b]);
            for (rc, got) in bracket.iter().enumerate() {
                let want = (0..dim).fold(re(0.0), |acc, c| {
                    acc + kappa * re(G::structure_constant(a, b, c)) * generators[c].data[rc]
                });
                assert!(
                    (*got - want).norm() < 1e-14,
                    "{}: [T_{a}, T_{b}] entry {rc} is {got}, the constants give {want}",
                    G::name()
                );
            }
        }
    }
}

/// `f^{abc} = -f^{bac}` and `Σ_e (f^{abe} f^{ecd} + f^{bce} f^{ead} + f^{cae} f^{ebd}) = 0`.
fn assert_lie_algebra<G: GaugeGroup>() {
    let dim = G::LIE_ALGEBRA_DIM;
    let f = G::structure_constant;
    for a in 0..dim {
        for b in 0..dim {
            for c in 0..dim {
                assert_eq!(f(a, b, c), -f(b, a, c), "{}: f({a},{b},{c})", G::name());
                for d in 0..dim {
                    let jacobi: f64 = (0..dim)
                        .map(|e| {
                            f(a, b, e) * f(e, c, d)
                                + f(b, c, e) * f(e, a, d)
                                + f(c, a, e) * f(e, b, d)
                        })
                        .sum();
                    assert!(
                        jacobi.abs() < 1e-14,
                        "{}: Jacobi ({a},{b},{c},{d}) = {jacobi}",
                        G::name()
                    );
                }
            }
        }
    }
}

#[test]
fn test_structure_constants_satisfy_the_lie_algebra_axioms() {
    assert_lie_algebra::<U1>();
    assert_lie_algebra::<SU2>();
    assert_lie_algebra::<SU3>();
    assert_lie_algebra::<SU2_U1>();
    assert_lie_algebra::<SU3_SU2_U1>();
    assert_lie_algebra::<SO3_1>();
    assert_lie_algebra::<SE3>();
}

#[test]
fn test_su2_constants_match_the_pauli_matrices() {
    assert_represents::<SU2>(&su2_generators(2, 0), im(1.0));
}

#[test]
fn test_su3_constants_match_the_gell_mann_matrices() {
    assert_represents::<SU3>(&su3_generators(3), im(1.0));
}

#[test]
fn test_product_group_constants_match_block_diagonal_generators() {
    let mut electroweak = su2_generators(3, 0);
    electroweak.push(Matrix::sparse(3, &[(2, 2, re(1.0))]));
    assert_represents::<SU2_U1>(&electroweak, im(1.0));

    let mut standard_model = su3_generators(6);
    standard_model.extend(su2_generators(6, 3));
    standard_model.push(Matrix::sparse(6, &[(5, 5, re(1.0))]));
    assert_represents::<SU3_SU2_U1>(&standard_model, im(1.0));
}

#[test]
fn test_lorentz_constants_match_rotation_and_boost_matrices() {
    // Time is axis 0. The boost along spatial axis i mixes axes 0 and i.
    let mut generators = rotations(1);
    generators.extend((1..4).map(|i| Matrix::sparse(4, &[(0, i, re(1.0)), (i, 0, re(1.0))])));
    assert_represents::<SO3_1>(&generators, re(1.0));
}

#[test]
fn test_se3_constants_match_homogeneous_matrices() {
    // A rotation block with a translation column.
    let mut generators = rotations(0);
    generators.extend((0..3).map(|i| Matrix::sparse(4, &[(i, 3, re(1.0))])));
    assert_represents::<SE3>(&generators, re(1.0));
}

/// The quadratic Casimir of the adjoint representation of SU(N) is `N`:
/// `Σ_{cd} f^{acd} f^{bcd} = N δ^{ab}`.
#[test]
fn test_adjoint_casimir_of_su_n() {
    fn assert_casimir<G: GaugeGroup>(n: f64) {
        let dim = G::LIE_ALGEBRA_DIM;
        for a in 0..dim {
            for b in 0..dim {
                let sum: f64 = (0..dim * dim)
                    .map(|cd| {
                        G::structure_constant(a, cd / dim, cd % dim)
                            * G::structure_constant(b, cd / dim, cd % dim)
                    })
                    .sum();
                let want = if a == b { n } else { 0.0 };
                assert!((sum - want).abs() < 1e-14, "{}: ({a},{b}) {sum}", G::name());
            }
        }
    }
    assert_casimir::<SU2>(2.0);
    assert_casimir::<SU3>(3.0);
}
