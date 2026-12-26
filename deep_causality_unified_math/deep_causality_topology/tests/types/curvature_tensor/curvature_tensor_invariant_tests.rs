/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Contractions and invariants of `CurvatureTensor` against spaces with known curvature.
//!
//! Every fixture stores `R^ρ_σμν` at `get(ρ, σ, μ, ν)`, the index order for which
//! `R_μν = R^ρ_μρν` is the Ricci tensor and a sphere has positive scalar curvature
//! (Misner, Thorne & Wheeler, *Gravitation*, 1973, eq. 8.47).

use deep_causality_algebra::Field;
use deep_causality_metric::Metric;
use deep_causality_num::{BFloat16, Float, Float106, FromPrimitive, lift};
use deep_causality_tensor::{CausalTensor, Tensor};
use deep_causality_topology::{CurvatureSymmetry, CurvatureTensor};

const TOL: f64 = 1e-12;

fn sign(metric: Metric, i: usize) -> f64 {
    metric.sign_of_sq(i) as f64
}

/// The tensor whose lowered components are `lower(ρ, σ, μ, ν)` in an orthonormal frame.
fn from_lowered(
    dim: usize,
    metric: Metric,
    lower: impl Fn(usize, usize, usize, usize) -> f64,
) -> CurvatureTensor<f64> {
    CurvatureTensor::from_generator(dim, metric, CurvatureSymmetry::Riemann, |r, s, m, n| {
        sign(metric, r) * lower(r, s, m, n)
    })
}

/// `R_ρσμν` of a space whose sectional structure is diagonal in the orthonormal planes:
/// `R_abab = plane(a, b)`, with the remaining components fixed by the pair antisymmetries.
fn from_planes(
    dim: usize,
    metric: Metric,
    plane: impl Fn(usize, usize) -> f64,
) -> CurvatureTensor<f64> {
    from_lowered(dim, metric, |r, s, m, n| {
        if r == s {
            0.0
        } else if (r, s) == (m, n) {
            plane(r.min(s), r.max(s))
        } else if (r, s) == (n, m) {
            -plane(r.min(s), r.max(s))
        } else {
            0.0
        }
    })
}

/// Constant sectional curvature `k`: `R_ρσμν = k (g_ρμ g_σν − g_ρν g_σμ)`.
fn constant_curvature(dim: usize, metric: Metric, k: f64) -> CurvatureTensor<f64> {
    from_planes(dim, metric, |a, b| k * sign(metric, a) * sign(metric, b))
}

const MASS: f64 = 1.5;
const RADIUS: f64 = 2.0;

/// Orthonormal-frame components `R_abab` of the Schwarzschild exterior in the signature
/// `(−, +, +, +)`, with the frame ordered `(t, r, θ, φ)` (MTW eq. 31.4).
fn schwarzschild_plane(a: usize, b: usize) -> f64 {
    let tidal = MASS / RADIUS.powi(3);
    match (a, b) {
        (0, 1) => -2.0 * tidal,
        (0, 2) | (0, 3) => tidal,
        (1, 2) | (1, 3) => -tidal,
        (2, 3) => 2.0 * tidal,
        other => panic!("not an ordered plane: {other:?}"),
    }
}

fn schwarzschild() -> CurvatureTensor<f64> {
    from_planes(4, Metric::Lorentzian(4), schwarzschild_plane)
}

/// `48 M² / r⁶` (MTW eq. 31.7).
fn schwarzschild_kretschmann() -> f64 {
    48.0 * MASS * MASS / RADIUS.powi(6)
}

fn signatures(dim: usize) -> [Metric; 3] {
    [
        Metric::Euclidean(dim),
        Metric::Minkowski(dim),
        Metric::Lorentzian(dim),
    ]
}

fn assert_close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= TOL * want.abs().max(1.0),
        "{what}: got {got}, want {want}"
    );
}

fn assert_matrix_is_multiple_of_metric(matrix: &[f64], dim: usize, metric: Metric, factor: f64) {
    assert_eq!(matrix.len(), dim * dim);
    for mu in 0..dim {
        for nu in 0..dim {
            let want = if mu == nu {
                factor * sign(metric, mu)
            } else {
                0.0
            };
            assert_close(matrix[mu * dim + nu], want, &format!("({mu}, {nu})"));
        }
    }
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

/// `from_generator`, `get`, `components` and `contract` agree on the slot order `(d, c, a, b)`:
/// `R(u,v)w` reads the transported vector `w` in the second slot and the loop in the last two.
#[test]
fn every_component_sits_in_its_own_slot() {
    let dim = 3;
    let label = |d: usize, c: usize, a: usize, b: usize| (1000 * d + 100 * c + 10 * a + b) as f64;
    let t = CurvatureTensor::from_generator(
        dim,
        Metric::Euclidean(dim),
        CurvatureSymmetry::None,
        label,
    );
    let basis = |i: usize| {
        let mut e = vec![0.0; dim];
        e[i] = 1.0;
        e
    };

    for a in 0..dim {
        for b in 0..dim {
            for c in 0..dim {
                let column = t.contract(&basis(a), &basis(b), &basis(c));
                for (d, &got) in column.iter().enumerate() {
                    assert_eq!(got, label(d, c, a, b));
                    assert_eq!(t.get(d, c, a, b), label(d, c, a, b));
                    assert_eq!(
                        t.components().get(&[d, c, a, b]).copied(),
                        Some(label(d, c, a, b))
                    );
                }
            }
        }
    }
}

/// `permute_axes` renames the slots, so a tensor written with its first two axes exchanged is read
/// back through the permuted shape.
#[test]
fn permuted_components_are_read_through_their_axes() {
    let dim = 3;
    let source = CausalTensor::from_vec((0..81).map(f64::from).collect(), &[dim, dim, dim, dim]);
    let t = CurvatureTensor::new(
        source.permute_axes(&[1, 0, 2, 3]).unwrap(),
        Metric::Euclidean(dim),
        CurvatureSymmetry::None,
        dim,
    );
    for (d, a, b, c) in [(0, 1, 2, 0), (2, 1, 0, 1), (1, 2, 2, 2)] {
        assert_eq!(Some(t.get(d, a, b, c)), source.get(&[a, d, b, c]).copied());
    }
}

/// The Ricci contraction pairs the first index with the third for every free pair, so an
/// asymmetric tensor gives an asymmetric matrix.
#[test]
fn ricci_contracts_the_first_and_third_index() {
    // T^ρ_σμν = a_ρ b_σ c_μ d_ν contracts to (Σ_ρ a_ρ c_ρ) b_σ d_ν.
    let (a, b, c, d) = (
        [2.0, 3.0, 5.0],
        [7.0, 11.0, 13.0],
        [17.0, 19.0, 23.0],
        [29.0, 31.0, 37.0],
    );
    let t = CurvatureTensor::from_generator(
        3,
        Metric::Euclidean(3),
        CurvatureSymmetry::None,
        |r, s, m, n| a[r] * b[s] * c[m] * d[n],
    );
    // 2*17 + 3*19 + 5*23 = 206.
    let ricci = t.ricci_tensor();
    for s in 0..3 {
        for n in 0..3 {
            assert_eq!(ricci[s * 3 + n], 206.0 * b[s] * d[n]);
        }
    }
}

// ---------------------------------------------------------------------------
// Constant curvature
// ---------------------------------------------------------------------------

/// In `n` dimensions with sectional curvature `k`: `Ric = (n−1) k g`, `R = n(n−1) k`,
/// `G = −(n−1)(n−2)/2 k g`, `K = 2n(n−1) k²`, and the Weyl tensor vanishes.
#[test]
fn constant_curvature_contractions_match_the_closed_forms() {
    let k = 0.75;
    for dim in [2usize, 3, 4, 5] {
        let n = dim as f64;
        for metric in signatures(dim) {
            let t = constant_curvature(dim, metric, k);
            assert!(!t.is_flat());
            assert_matrix_is_multiple_of_metric(&t.ricci_tensor(), dim, metric, (n - 1.0) * k);
            assert_close(t.ricci_scalar(), n * (n - 1.0) * k, "Ricci scalar");
            assert_matrix_is_multiple_of_metric(
                &t.einstein_tensor(),
                dim,
                metric,
                -(n - 1.0) * (n - 2.0) / 2.0 * k,
            );
            let kretschmann = 2.0 * n * (n - 1.0) * k * k;
            assert_close(t.kretschmann_scalar(), kretschmann, "Kretschmann");
            let inverse: Vec<f64> = (0..dim * dim)
                .map(|i| {
                    if i / dim == i % dim {
                        sign(metric, i % dim)
                    } else {
                        0.0
                    }
                })
                .collect();
            assert_close(
                t.kretschmann_scalar_with_metric(&inverse),
                kretschmann,
                "Kretschmann with metric",
            );
            assert!(t.check_bianchi_identity() <= TOL);
            for w in t.weyl_tensor() {
                assert!(w.abs() <= TOL, "{metric:?}: Weyl component {w}");
            }
        }
    }
}

/// `contract` and `ricci_tensor` read one convention: the Ricci tensor is the trace of the
/// curvature operator, `Ric(w, v) = Σ_d (R(e_d, v)w)^d`, and on a space of constant curvature
/// `R(u,v)w = k (g(v,w) u − g(u,w) v)`.
#[test]
fn the_ricci_tensor_is_the_trace_of_the_curvature_operator() {
    let basis = |dim: usize, i: usize| {
        let mut e = vec![0.0; dim];
        e[i] = 1.0;
        e
    };
    let trace = |t: &CurvatureTensor<f64>, w: usize, v: usize| -> f64 {
        let n = t.dim();
        (0..n)
            .map(|d| t.contract(&basis(n, d), &basis(n, v), &basis(n, w))[d])
            .sum()
    };
    let asymmetric = CurvatureTensor::from_generator(
        3,
        Metric::Euclidean(3),
        CurvatureSymmetry::None,
        |d, c, a, b| ((d * 7 + c * 5 + a * 3 + b) % 11) as f64,
    );
    for t in [
        &asymmetric,
        &constant_curvature(4, Metric::Lorentzian(4), 0.75),
        &schwarzschild(),
    ] {
        let n = t.dim();
        let ricci = t.ricci_tensor();
        for w in 0..n {
            for v in 0..n {
                assert_close(trace(t, w, v), ricci[w * n + v], &format!("({w}, {v})"));
            }
        }
    }

    let k = 0.75;
    let metric = Metric::Lorentzian(4);
    let t = constant_curvature(4, metric, k);
    let (u, v, w) = (
        [1.0, 2.0, -1.0, 0.5],
        [0.5, -3.0, 2.0, 1.0],
        [4.0, 0.0, 1.0, -2.0],
    );
    let g =
        |x: &[f64; 4], y: &[f64; 4]| -> f64 { (0..4).map(|i| sign(metric, i) * x[i] * y[i]).sum() };
    for (d, got) in t.contract(&u, &v, &w).into_iter().enumerate() {
        assert_close(got, k * (g(&v, &w) * u[d] - g(&u, &w) * v[d]), "R(u,v)w");
    }
}

// ---------------------------------------------------------------------------
// Vacuum and the Weyl tensor
// ---------------------------------------------------------------------------

#[test]
fn schwarzschild_is_ricci_flat_with_the_published_kretschmann_scalar() {
    let t = schwarzschild();
    assert!(t.ricci_tensor().iter().all(|r| r.abs() <= TOL));
    assert!(t.einstein_tensor().iter().all(|g| g.abs() <= TOL));
    assert!(t.check_bianchi_identity() <= TOL);
    assert_close(
        t.kretschmann_scalar(),
        schwarzschild_kretschmann(),
        "Kretschmann",
    );
}

/// The Weyl tensor of a vacuum field is the Riemann tensor, and adding a constant-curvature part
/// leaves it unchanged: the Weyl map is linear and vanishes on constant curvature.
#[test]
fn weyl_extracts_the_vacuum_part_of_a_field_with_a_cosmological_term() {
    let metric = Metric::Lorentzian(4);
    let vacuum = schwarzschild();
    let k = 0.3;
    let sum = from_planes(4, metric, |a, b| {
        schwarzschild_plane(a, b) + k * sign(metric, a) * sign(metric, b)
    });

    for (label, t) in [("vacuum", &vacuum), ("with cosmological term", &sum)] {
        let weyl = t.weyl_tensor();
        assert_eq!(weyl.len(), 256);
        for (got, want) in weyl.iter().zip(vacuum.components().as_slice()) {
            assert_close(*got, *want, label);
        }
    }
}

/// The Weyl tensor of a product of two surfaces is trace-free over the first and third index and
/// carries the squared norm `4 (k₁ + k₂)² / 3`, which follows from
/// `|C|² = |Riem|² − 2 |Ric|² + R² / 3` in four dimensions.
#[test]
fn weyl_of_a_product_of_surfaces_is_trace_free() {
    let (k1, k2) = (2.0, 0.5);
    for metric in signatures(4) {
        let t = from_planes(4, metric, |a, b| {
            let k = match (a, b) {
                (0, 1) => k1,
                (2, 3) => k2,
                _ => 0.0,
            };
            k * sign(metric, a) * sign(metric, b)
        });
        let weyl = CurvatureTensor::new(
            CausalTensor::from_vec(t.weyl_tensor(), &[4, 4, 4, 4]),
            metric,
            CurvatureSymmetry::Weyl,
            4,
        );
        for trace in weyl.ricci_tensor() {
            assert!(trace.abs() <= TOL, "{metric:?}: Weyl trace {trace}");
        }
        assert!(weyl.check_bianchi_identity() <= TOL);
        assert_close(
            weyl.kretschmann_scalar(),
            4.0 * (k1 + k2).powi(2) / 3.0,
            "|C|²",
        );
    }
}

// ---------------------------------------------------------------------------
// Kretschmann scalar
// ---------------------------------------------------------------------------

/// A purely magnetic vacuum field `R_0ijk = ε_jkl B_il` has `K = −8 B_ij B^ij`, the magnetic half
/// of `K = 8 (E² − B²)`: every component carries one time index, so every square enters negated.
#[test]
fn a_magnetic_vacuum_field_has_a_negative_kretschmann_scalar() {
    let b = [-2.0, 0.5, 1.5];
    let epsilon = |j: usize, k: usize, l: usize| match (j, k, l) {
        (1, 2, 3) | (2, 3, 1) | (3, 1, 2) => 1.0,
        (1, 3, 2) | (3, 2, 1) | (2, 1, 3) => -1.0,
        _ => 0.0,
    };
    let half = |i: usize, j: usize, k: usize| epsilon(j, k, i) * b[i - 1];
    for metric in [Metric::Lorentzian(4), Metric::Minkowski(4)] {
        let t = from_lowered(4, metric, |r, s, m, n| match (r, s, m, n) {
            (0, s, m, n) if s > 0 && m > 0 && n > 0 => half(s, m, n),
            (r, 0, m, n) if r > 0 && m > 0 && n > 0 => -half(r, m, n),
            (r, s, 0, n) if r > 0 && s > 0 && n > 0 => half(n, r, s),
            (r, s, m, 0) if r > 0 && s > 0 && m > 0 => -half(m, r, s),
            _ => 0.0,
        });
        assert!(t.check_bianchi_identity() <= TOL);
        assert!(t.ricci_tensor().iter().all(|r| r.abs() <= TOL));
        // B² = 4 + 0.25 + 2.25 = 6.5.
        assert_close(t.kretschmann_scalar(), -52.0, "magnetic Kretschmann");
    }
}

/// A two-sphere of radius `a` in the coordinates `(θ, φ)` has `K = 4 / a⁴` at every latitude.
#[test]
fn kretschmann_of_a_sphere_in_coordinates_does_not_depend_on_latitude() {
    let a: f64 = 2.0;
    for theta in [0.3_f64, 0.9, 1.4] {
        let sin_sq = theta.sin().powi(2);
        // R^θ_φθφ = sin²θ and R^φ_θφθ = 1.
        let t = CurvatureTensor::from_generator(
            2,
            Metric::Euclidean(2),
            CurvatureSymmetry::Riemann,
            |r, s, m, n| match (r, s, m, n) {
                (0, 1, 0, 1) => sin_sq,
                (0, 1, 1, 0) => -sin_sq,
                (1, 0, 1, 0) => 1.0,
                (1, 0, 0, 1) => -1.0,
                _ => 0.0,
            },
        );
        let inverse = [1.0 / (a * a), 0.0, 0.0, 1.0 / (a * a * sin_sq)];
        assert_close(
            t.kretschmann_scalar_with_metric(&inverse),
            0.25,
            &format!("K at θ = {theta}"),
        );
    }
}

type Matrix = [[f64; 4]; 4];

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}

/// Changing the basis transforms the components and the metric together and leaves `K` alone. The
/// new basis has two null vectors, so the diagonal of the inverse metric starts with zeros, and
/// it mixes the remaining axes, so the metric is not diagonal.
#[test]
fn kretschmann_with_metric_is_invariant_under_a_change_of_basis() {
    // Columns are the new basis vectors: e₀ + e₁, (e₀ − e₁)/2, e₂, e₃.
    let null: Matrix = [
        [1.0, 0.5, 0.0, 0.0],
        [1.0, -0.5, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let null_inverse: Matrix = [
        [0.5, 0.5, 0.0, 0.0],
        [1.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    // Shears e₃ ← e₃ + 2 e₂ and rescales e₂ by 4.
    let shear: Matrix = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 4.0, 2.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let shear_inverse: Matrix = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 0.25, -0.5],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let a = product(&null, &shear);
    let a_inverse = product(&shear_inverse, &null_inverse);

    let metric = Metric::Lorentzian(4);
    let frame = schwarzschild();
    let transformed =
        CurvatureTensor::from_generator(4, metric, CurvatureSymmetry::Riemann, |d, i, j, k| {
            (0..256)
                .map(|slot| {
                    let (e, m, n, p) = (slot / 64, slot / 16 % 4, slot / 4 % 4, slot % 4);
                    a_inverse[d][e] * frame.get(e, m, n, p) * a[m][i] * a[n][j] * a[p][k]
                })
                .sum()
        });
    let inverse: Vec<f64> = (0..16)
        .map(|ij| {
            (0..4)
                .map(|m| a_inverse[ij / 4][m] * sign(metric, m) * a_inverse[ij % 4][m])
                .sum()
        })
        .collect();
    assert_eq!(inverse[0], 0.0, "the first basis covector is null");

    assert_close(
        transformed.kretschmann_scalar_with_metric(&inverse),
        schwarzschild_kretschmann(),
        "K in the new basis",
    );
}

#[test]
fn kretschmann_with_a_singular_inverse_metric_is_nan() {
    let t = constant_curvature(2, Metric::Euclidean(2), 1.0);
    let k = t.kretschmann_scalar_with_metric(&[1.0, 2.0, 2.0, 4.0]);
    assert!(k.is_nan(), "got {k}");
}

#[test]
fn kretschmann_with_a_wrongly_sized_inverse_metric_is_zero() {
    let t = constant_curvature(2, Metric::Euclidean(2), 1.0);
    for wrong in [&[1.0, 0.0, 0.0][..], &[1.0, 0.0, 0.0, 1.0, 0.0]] {
        assert_eq!(t.kretschmann_scalar_with_metric(wrong), 0.0);
    }
}

// ---------------------------------------------------------------------------
// Predicates
// ---------------------------------------------------------------------------

/// Flat means every component is zero, whatever the unit of length; the tolerance of
/// `is_flat_within` bounds the magnitude of every component.
#[test]
fn is_flat_reads_every_component_by_magnitude() {
    let with_last = |value: f64| {
        CurvatureTensor::from_generator(
            2,
            Metric::Euclidean(2),
            CurvatureSymmetry::None,
            |d, a, b, c| if d + a + b + c == 4 { value } else { 0.0 },
        )
    };
    assert!(with_last(0.0).is_flat());
    assert!(with_last(-0.0).is_flat());
    for curved in [1e-300, f64::EPSILON / 2.0, -1.0, f64::NAN] {
        assert!(!with_last(curved).is_flat(), "{curved}");
    }

    assert!(with_last(1e-9).is_flat_within(1e-9));
    assert!(with_last(-1e-9).is_flat_within(1e-9));
    assert!(!with_last(-1.1e-9).is_flat_within(1e-9));
    assert!(!with_last(f64::NAN).is_flat_within(1.0));
}

/// The curvature of the Earth's field at its surface, `R_abab ≈ G M / (c² r³)` in inverse square
/// metres, is a curved field, and stays one in kilometres.
#[test]
fn a_weak_field_is_curved_in_every_unit_of_length() {
    let tidal = 1.71e-23;
    for unit in [1.0, 1e6] {
        let t = from_planes(4, Metric::Lorentzian(4), |a, b| {
            tidal * unit * schwarzschild_plane(a, b)
        });
        assert!(!t.is_flat());
    }
}

/// The reported violation is the largest cyclic sum in magnitude. `R^0_012 = −3` alone leaves the
/// cyclic sum `−3`, and `R^1_012 = 2` a smaller one.
#[test]
fn bianchi_violation_is_the_largest_cyclic_sum() {
    let t = CurvatureTensor::from_generator(
        3,
        Metric::Euclidean(3),
        CurvatureSymmetry::None,
        |d, a, b, c| match (d, a, b, c) {
            (0, 0, 1, 2) => -3.0,
            (1, 0, 1, 2) => 2.0,
            _ => 0.0,
        },
    );
    assert_eq!(t.check_bianchi_identity(), 3.0);
}

/// A tensor with an undefined component does not pass as one that satisfies the identity.
#[test]
fn bianchi_violation_of_an_undefined_component_is_nan() {
    let t = CurvatureTensor::from_generator(
        3,
        Metric::Euclidean(3),
        CurvatureSymmetry::None,
        |d, a, b, c| {
            if (d, a, b, c) == (1, 0, 1, 2) {
                f64::NAN
            } else {
                0.0
            }
        },
    );
    assert!(t.check_bianchi_identity().is_nan());
}

/// The three cyclic terms enter with equal weight: `1 + 2 − 3 = 0`.
#[test]
fn bianchi_terms_cancel_when_they_sum_to_zero() {
    let t = CurvatureTensor::from_generator(
        3,
        Metric::Euclidean(3),
        CurvatureSymmetry::None,
        |d, a, b, c| match (d, a, b, c) {
            (2, 0, 1, 2) => 1.0,
            (2, 1, 2, 0) => 2.0,
            (2, 2, 0, 1) => -3.0,
            _ => 0.0,
        },
    );
    assert_eq!(t.check_bianchi_identity(), 0.0);
}

/// `R^ρ_σμν = δ^ρ_μ g_σν − δ^ρ_ν g_σμ` has `K = 2n(n − 1) = 24` in four dimensions for every
/// metric, whatever its signature. The stored signature takes no part.
fn assert_unit_curvature_has_kretschmann_24(metric: &[[f64; 4]; 4], inverse: &[[f64; 4]; 4]) {
    let delta = |i: usize, j: usize| f64::from(u8::from(i == j));
    let t = CurvatureTensor::from_generator(
        4,
        Metric::Euclidean(4),
        CurvatureSymmetry::Riemann,
        |r, s, m, n| delta(r, m) * metric[s][n] - delta(r, n) * metric[s][m],
    );
    let k = t.kretschmann_scalar_with_metric(&inverse.concat());
    assert!((k - 24.0).abs() < 1e-9, "metric {metric:?}: got {k}");
}

/// A symmetric permutation matrix is its own inverse, and off its fixed points every pivot has to
/// be fetched from another row. There are ten of them on four axes.
#[test]
fn kretschmann_inverts_metrics_that_need_row_exchanges() {
    let mut involutions = 0;
    for code in 0..256usize {
        let image = [code / 64, code / 16 % 4, code / 4 % 4, code % 4];
        if (0..4).all(|i| image[image[i]] == i) {
            involutions += 1;
            let swap: [[f64; 4]; 4] = std::array::from_fn(|i| {
                std::array::from_fn(|j| f64::from(u8::from(image[i] == j)))
            });
            assert_unit_curvature_has_kretschmann_24(&swap, &swap);
        }
    }
    assert_eq!(involutions, 10);

    // The axes 1 and 2 are exchanged and the axes 0 and 3 coupled, so the row above the missing
    // pivot is not zero.
    let inverse = [
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 2.0],
    ];
    let metric = [
        [2.0, 0.0, 0.0, -1.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0, 1.0],
    ];
    assert_unit_curvature_has_kretschmann_24(&metric, &inverse);
}

/// The entry `1e-20` is below the resolution of the others, so the inverse is that of the integer
/// matrix with a zero there. Taken as a pivot it would swamp the rest of its column.
#[test]
fn kretschmann_does_not_pivot_on_a_negligible_entry() {
    let tiny = 1e-20;
    let inverse = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, tiny],
        [0.0, 1.0, 3.0, 1.0],
        [0.0, tiny, 1.0, 1.0],
    ];
    let metric = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 2.0, -1.0, 1.0],
        [0.0, -1.0, 1.0, -1.0],
        [0.0, 1.0, -1.0, 2.0],
    ];
    assert_unit_curvature_has_kretschmann_24(&metric, &inverse);
}

/// The product of a unit sphere and a plane has `K = 4`, in every basis. For constant curvature
/// and for a vacuum, `R_eabc R^dabc` is proportional to the identity, so K sees only the trace of
/// `g g⁻¹`; here it is the projector on the sphere, and every entry of the inverted metric counts.
///
/// The rows of `coframe` are the orthonormal covectors `θⁱ` in the skewed basis: `g = Σ θⁱθⁱ`, and
/// the sphere's part `h` sums the first two.
#[test]
fn kretschmann_of_sphere_times_plane_in_a_skewed_basis() {
    let coframe = [
        [1.0, 0.0, 0.0, 0.0],
        [1.0, 1.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, 0.0],
        [1.0, 0.0, 1.0, 1.0],
    ];
    let frame = [
        [1.0, 0.0, 0.0, 0.0],
        [-1.0, 1.0, 0.0, 0.0],
        [1.0, -1.0, 1.0, 0.0],
        [-2.0, 1.0, -1.0, 1.0],
    ];
    let inverse: Vec<f64> = (0..16)
        .map(|ij| (0..4).map(|m| frame[ij / 4][m] * frame[ij % 4][m]).sum())
        .collect();
    let sphere =
        |i: usize, j: usize| -> f64 { (0..2).map(|m| coframe[m][i] * coframe[m][j]).sum() };
    let projector =
        |i: usize, j: usize| -> f64 { (0..2).map(|m| frame[i][m] * coframe[m][j]).sum() };

    let t = CurvatureTensor::from_generator(
        4,
        Metric::Euclidean(4),
        CurvatureSymmetry::Riemann,
        |r, s, m, n| projector(r, m) * sphere(s, n) - projector(r, n) * sphere(s, m),
    );
    let k = t.kretschmann_scalar_with_metric(&inverse);
    assert!((k - 4.0).abs() < 1e-9, "got {k}");
}

/// `K` of the constant curvature 0.25 on spherical axes at the distance `r`, where the angular
/// entries of the metric are of order `r²`. The value is `2n(n − 1) / 16 = 1.5` at every distance.
fn kretschmann_on_spherical_axes<T>(r: f64) -> f64
where
    T: Field + Copy + Default + PartialOrd + Float + FromPrimitive + Into<f64>,
{
    kretschmann_of_constant_curvature::<T>(0.25, [-1.0, 1.0, r * r, 0.5 * r * r])
}

/// `K` of the constant curvature `k` for a diagonal metric. The value is `2n(n − 1) k² = 24 k²`.
fn kretschmann_of_constant_curvature<T>(k: f64, metric: [f64; 4]) -> f64
where
    T: Field + Copy + Default + PartialOrd + Float + FromPrimitive + Into<f64>,
{
    let g = |i: usize, j: usize| if i == j { metric[i] } else { 0.0 };
    let delta = |i: usize, j: usize| f64::from(u8::from(i == j));
    let t = CurvatureTensor::<T>::from_generator(
        4,
        Metric::Euclidean(4),
        CurvatureSymmetry::Riemann,
        |a, b, m, n| lift(k * (delta(a, m) * g(b, n) - delta(a, n) * g(b, m))),
    );
    let inverse: Vec<T> = (0..16)
        .map(|i| lift(if i % 5 == 0 { 1.0 / metric[i / 5] } else { 0.0 }))
        .collect();
    t.kretschmann_scalar_with_metric(&inverse).into()
}

#[test]
fn kretschmann_on_spherical_axes_does_not_depend_on_distance() {
    // 1.5e11 m is the distance from the Earth to the Sun.
    for r in [1e-8, 1.0, 1e8, 1.5e11] {
        let k = kretschmann_on_spherical_axes::<f32>(r);
        assert!((k - 1.5).abs() < 1e-6, "f32, r = {r}: {k}");
    }
    for r in [1e-60, 1.0, 1e8, 1e60] {
        let k = kretschmann_on_spherical_axes::<f64>(r);
        assert!((k - 1.5).abs() < 1e-14, "f64, r = {r}: {k}");
    }
}

#[test]
fn kretschmann_in_f32_on_axes_of_very_different_scale() {
    // The scales of two axes differ by a factor of about 1e28. A component of order 1e-36 times the
    // smaller scale is zero in f32, although the rescaled component is of order 1e-17.
    for metric in [
        [5e37, 1e-19, 1.0, 1.0],
        [1e-19, 5e37, 1.0, 1.0],
        [1.0, 5e37, 1.0, 1e-19],
    ] {
        let k = kretschmann_of_constant_curvature::<f32>(1e-17, metric);
        assert!((k / 24e-34 - 1.0).abs() < 1e-5, "{metric:?}: {k}");
    }
}

#[test]
fn kretschmann_with_metric_of_an_empty_tensor_is_zero() {
    let t = CurvatureTensor::<f64>::flat(0);
    assert_eq!(t.kretschmann_scalar_with_metric(&[]), 0.0);
}

/// `K` of a curvature that is exact in seven bits, at distances where a product of three entries
/// `1/r²` is far below the range of the scalar.
#[test]
fn kretschmann_on_spherical_axes_in_the_other_scalars() {
    for k in [-30, 0, 26, 37] {
        let r = 2f64.powi(k);
        let near = |got: f64, tol: f64| assert!((got - 1.5).abs() <= tol, "r = 2^{k}: {got}");
        near(kretschmann_on_spherical_axes::<BFloat16>(r), 1.0 / 32.0);
        near(kretschmann_on_spherical_axes::<Float106>(r), 1e-28);
    }
}

/// `(R(u,v)w)^0 = R^0_101 u^0 v^1 w^1` where `R·u` is below or above the range and the result is not.
#[test]
fn contraction_keeps_a_component_whose_partial_product_leaves_the_range() {
    // 3.75·2^-(top + under) is subnormal and loses digits.
    fn check<T>(top: i32, under: i32)
    where
        T: Field + Copy + Default + PartialOrd + Float + FromPrimitive + std::fmt::Debug,
    {
        let p = |m: f64, k: i32| lift::<T>(m * 2f64.powi(k));
        for (r, u, v, w) in [
            (-top, -top, top, top),
            (top, top, -top, -top),
            (-top / 2, -top / 4, -top, top),
            (-top, top, top, -top),
            (-top, -under, top, 0),
        ] {
            let t = CurvatureTensor::<T>::from_generator(
                2,
                Metric::Euclidean(2),
                CurvatureSymmetry::None,
                |d, c, a, b| {
                    lift(if (d, c, a, b) == (0, 1, 0, 1) {
                        3.0 * 2f64.powi(r)
                    } else {
                        0.0
                    })
                },
            );
            let zero = lift::<T>(0.0);
            for sign in [1.0, -1.0] {
                let got = t.contract(
                    &[p(5.0, u - 2), zero],
                    &[zero, p(-1.0, v)],
                    &[zero, p(sign, w)],
                );
                assert_eq!(
                    got,
                    vec![p(-3.75 * sign, r + u + v + w), zero],
                    "{r}, {u}, {v}, {w}"
                );
            }
        }
    }
    check::<f32>(120, 28);
    check::<BFloat16>(120, 12);
    check::<f64>(1000, 73);
}

/// An index of `dim` or more names no component, also where the flat index stays inside the tensor.
#[test]
#[should_panic(expected = "index out of range")]
fn get_refuses_an_index_beyond_the_dimension() {
    let t = CurvatureTensor::<f64>::flat(4);
    let _ = t.get(0, 0, 0, 4);
}

/// A factor of zero gives zero, also where the product of the others leaves the range.
#[test]
fn contraction_with_a_zero_factor_is_zero() {
    let t = CurvatureTensor::<f64>::from_generator(
        2,
        Metric::Euclidean(2),
        CurvatureSymmetry::None,
        |_, _, _, _| f64::MAX,
    );
    let large = [f64::MAX; 2];
    assert_eq!(t.contract(&large, &large, &[0.0; 2]), vec![0.0; 2]);
    assert_eq!(t.contract(&[0.0; 2], &large, &large), vec![0.0; 2]);
    let undefined = t.contract(&[f64::INFINITY; 2], &large, &[0.0; 2]);
    assert!(undefined.iter().all(|x| x.is_nan()));
}
