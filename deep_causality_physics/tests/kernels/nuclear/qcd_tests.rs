/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    PhysicsErrorEnum, all_structure_constants, confinement_potential_kernel,
    covariant_derivative_kernel, gell_mann_matrices, running_coupling_kernel, structure_constant,
    wilson_loop_kernel,
};

// =============================================================================
// Gell-Mann Matrices Tests
// =============================================================================

#[test]
fn test_gell_mann_real_parts_are_traceless_symmetric_and_normalized() {
    // Tr(lambda^a lambda^b) = 2 delta^ab over the five real generators; the other three have no
    // real part.
    let m = gell_mann_matrices::<f64>();
    for a in 0..8 {
        assert!((m[a][0] + m[a][4] + m[a][8]).abs() < 1e-15, "trace of {a}");
        for b in 0..8 {
            let trace: f64 = (0..3)
                .flat_map(|i| (0..3).map(move |j| (i, j)))
                .map(|(i, j)| m[a][i * 3 + j] * m[b][j * 3 + i])
                .sum();
            let real = !matches!(a, 1 | 4 | 6);
            let want = if a == b && real { 2.0 } else { 0.0 };
            assert!((trace - want).abs() < 1e-15, "Tr({a}, {b}) = {trace}");
        }
    }
}

#[test]
fn test_gell_mann_lambda3_diagonal() {
    // λ_3 = diag(1, -1, 0)
    let matrices = gell_mann_matrices::<f64>();
    let l3 = matrices[2]; // Index 2 for λ_3

    assert!((l3[0] - 1.0).abs() < 1e-10, "λ_3[0,0] should be 1");
    assert!((l3[4] - (-1.0)).abs() < 1e-10, "λ_3[1,1] should be -1");
    assert!((l3[8] - 0.0).abs() < 1e-10, "λ_3[2,2] should be 0");
}

#[test]
fn test_gell_mann_lambda8_diagonal() {
    // λ_8 = diag(1, 1, -2) / sqrt(3)
    let matrices = gell_mann_matrices::<f64>();
    let l8 = matrices[7]; // Index 7 for λ_8

    let inv_sqrt3 = 1.0 / 3.0_f64.sqrt();
    assert!((l8[0] - inv_sqrt3).abs() < 1e-10);
    assert!((l8[4] - inv_sqrt3).abs() < 1e-10);
    assert!((l8[8] - (-2.0 * inv_sqrt3)).abs() < 1e-10);
}

// =============================================================================
// Structure Constants Tests
// =============================================================================

#[test]
fn test_structure_constant_f123() {
    // f^123 = 1
    assert!((structure_constant::<f64>(1, 2, 3) - 1.0).abs() < 1e-10);
}

#[test]
fn test_structure_constant_antisymmetry() {
    // f^abc = -f^bac
    let f123 = structure_constant::<f64>(1, 2, 3);
    let f213 = structure_constant::<f64>(2, 1, 3);
    assert!(
        (f123 + f213).abs() < 1e-10,
        "Should be antisymmetric: f123={}, f213={}",
        f123,
        f213
    );
}

#[test]
fn test_structure_constant_cyclic() {
    // f^abc = f^bca for cyclic permutations (accounting for antisymmetry)
    let f123 = structure_constant::<f64>(1, 2, 3);
    let f231 = structure_constant::<f64>(2, 3, 1);
    let f312 = structure_constant::<f64>(3, 1, 2);

    // All cyclic permutations should have same magnitude
    assert!((f123.abs() - f231.abs()).abs() < 1e-10);
    assert!((f231.abs() - f312.abs()).abs() < 1e-10);
}

#[test]
fn test_structure_constant_zero_for_invalid() {
    // Non-existent combinations should be 0
    assert_eq!(structure_constant::<f64>(1, 1, 1), 0.0);
    assert_eq!(structure_constant::<f64>(1, 1, 2), 0.0);
    assert_eq!(structure_constant::<f64>(1, 2, 2), 0.0);
}

#[test]
fn test_structure_constant_f458() {
    // f^458 = √3/2
    let sqrt3_half = 3.0_f64.sqrt() * 0.5;
    assert!((structure_constant::<f64>(4, 5, 8) - sqrt3_half).abs() < 1e-10);
}

#[test]
fn test_structure_constant_all_nonzero_arms() {
    // Directly exercise every non-zero match arm in `structure_constant`
    // (sorted-index canonical form) so each branch is covered.
    let half = 0.5;
    let sqrt3_half = 3.0_f64.sqrt() * 0.5;

    assert!((structure_constant::<f64>(1, 2, 3) - 1.0).abs() < 1e-12);
    assert!((structure_constant::<f64>(1, 4, 7) - half).abs() < 1e-12);
    // (1,5,6) carries an explicit negative sign in the canonical table.
    assert!((structure_constant::<f64>(1, 5, 6) + half).abs() < 1e-12);
    assert!((structure_constant::<f64>(2, 4, 6) - half).abs() < 1e-12);
    assert!((structure_constant::<f64>(2, 5, 7) - half).abs() < 1e-12);
    assert!((structure_constant::<f64>(3, 4, 5) - half).abs() < 1e-12);
    // (3,6,7) carries an explicit negative sign in the canonical table.
    assert!((structure_constant::<f64>(3, 6, 7) + half).abs() < 1e-12);
    assert!((structure_constant::<f64>(4, 5, 8) - sqrt3_half).abs() < 1e-12);
    assert!((structure_constant::<f64>(6, 7, 8) - sqrt3_half).abs() < 1e-12);
}

#[test]
fn test_all_structure_constants_lists_every_nonzero_triple_once() {
    // Each listed value agrees with `structure_constant`, and every non-zero f^abc with a < b < c
    // appears exactly once up to permutation.
    let all = all_structure_constants::<f64>();
    let mut sorted: Vec<[usize; 3]> = all
        .iter()
        .map(|&(a, b, c, f)| {
            assert_eq!(f, structure_constant::<f64>(a, b, c), "f^{a}{b}{c}");
            let mut t = [a, b, c];
            t.sort_unstable();
            t
        })
        .collect();
    sorted.sort_unstable();
    let mut want = Vec::new();
    for a in 1..=8 {
        for b in a + 1..=8 {
            for c in b + 1..=8 {
                if structure_constant::<f64>(a, b, c) != 0.0 {
                    want.push([a, b, c]);
                }
            }
        }
    }
    assert_eq!(sorted, want);
}

// =============================================================================
// Covariant Derivative Tests
// =============================================================================

#[test]
fn test_covariant_derivative_pure_gauge() {
    // With zero gluon field, covariant derivative = ordinary derivative
    let psi = vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0]; // Unit color state
    let psi_gradient = vec![0.1; 24]; // Some gradient
    let gluon_field = vec![0.0; 32]; // Zero gauge field
    let coupling = 1.0;

    let result = covariant_derivative_kernel::<f64>(&psi, &psi_gradient, &gluon_field, coupling);
    assert!(result.is_ok());

    let d_psi = result.unwrap();
    // Should match ordinary derivative since A = 0
    for (i, &val) in d_psi.iter().enumerate() {
        assert!(
            (val - psi_gradient[i]).abs() < 1e-10,
            "Index {}: expected {}, got {}",
            i,
            psi_gradient[i],
            val
        );
    }
}

#[test]
fn test_covariant_derivative_gauge_term_active() {
    // Non-zero gluon field along λ_3 (diagonal: diag(1,-1,0)) acts on a real psi.
    // Verifies the gauge correction branch is exercised and produces finite output.
    let psi = vec![1.0, 0.0, 0.5, 0.0, 0.0, 0.0]; // real color triplet
    let psi_gradient = vec![0.0; 24];
    let mut gluon_field = vec![0.0; 32];
    // A_0^3 = 1.0 (mu=0, a=2 → 0*8+2)
    gluon_field[2] = 1.0;
    let coupling = 1.0;

    let r =
        covariant_derivative_kernel::<f64>(&psi, &psi_gradient, &gluon_field, coupling).unwrap();

    // T^3 = λ_3/2 = diag(0.5, -0.5, 0). i*g*A^3*T^3 * psi gives purely imaginary correction.
    // mu=0, i=0 (color 0): Im += g*A*0.5*psi_re_0 = 0.5
    assert!((r[1] - 0.5).abs() < 1e-12, "result[1]={}", r[1]);
    // mu=0, i=1 (color 1): Im += g*A*(-0.5)*psi_re_1 = -0.25
    assert!((r[3] + 0.25).abs() < 1e-12, "result[3]={}", r[3]);
    // mu=0, i=2: λ_3[2,2]=0, no contribution
    assert!(r[4].abs() < 1e-12 && r[5].abs() < 1e-12);
}

/// The complex matrix of the generator T^a (0-indexed), read off the kernel: with g = A = 1 and
/// no gradient, D psi = i T^a psi on each color basis state.
fn generator<R: RealField + FromPrimitive>(a: usize, mu: usize) -> [[(R, R); 3]; 3] {
    let mut t = [[(R::zero(), R::zero()); 3]; 3];
    let mut gluon = vec![R::zero(); 32];
    gluon[mu * 8 + a] = R::one();
    for j in 0..3 {
        let mut psi = vec![R::zero(); 6];
        psi[2 * j] = R::one();
        let d = covariant_derivative_kernel(&psi, &[R::zero(); 24], &gluon, R::one()).unwrap();
        for (k, v) in d.iter().enumerate() {
            assert!(
                k / 6 == mu || *v == R::zero(),
                "A_{mu} acts on component {k}"
            );
        }
        for (i, row) in t.iter_mut().enumerate() {
            row[j] = (d[mu * 6 + 2 * i + 1], -d[mu * 6 + 2 * i]);
        }
    }
    t
}

fn check_su3_algebra<R: RealField + FromPrimitive + Debug>() {
    let tol = R::epsilon() * R::from_f64(8.0).unwrap();
    let half = R::from_f64(0.5).unwrap();
    let t: Vec<_> = (0..8).map(|a| generator::<R>(a, a % 4)).collect();
    let mul = |x: &[[(R, R); 3]; 3], y: &[[(R, R); 3]; 3], i: usize, j: usize| {
        (0..3).fold((R::zero(), R::zero()), |(re, im), k| {
            let ((a, b), (c, d)) = (x[i][k], y[k][j]);
            (re + a * c - b * d, im + a * d + b * c)
        })
    };
    for a in 0..8 {
        for b in 0..8 {
            // Tr(T^a T^b) = delta^ab / 2.
            let trace = (0..3).fold(R::zero(), |s, i| s + mul(&t[a], &t[b], i, i).0);
            let want = if a == b { half } else { R::zero() };
            assert!((trace - want).abs() <= tol, "Tr(T{a} T{b}) = {trace:?}");

            // [T^a, T^b] = i f^abc T^c.
            for i in 0..3 {
                for j in 0..3 {
                    let (ab, ba) = (mul(&t[a], &t[b], i, j), mul(&t[b], &t[a], i, j));
                    let rhs = (0..8).fold((R::zero(), R::zero()), |(re, im), c| {
                        let f = structure_constant::<R>(a + 1, b + 1, c + 1);
                        (re - f * t[c][i][j].1, im + f * t[c][i][j].0)
                    });
                    assert!(
                        (ab.0 - ba.0 - rhs.0).abs() <= tol && (ab.1 - ba.1 - rhs.1).abs() <= tol,
                        "[T{a}, T{b}]({i}, {j})"
                    );
                }
            }
        }
    }
}

#[test]
fn test_covariant_derivative_acts_with_the_su3_generators() {
    check_su3_algebra::<BFloat16>();
    check_su3_algebra::<f32>();
    check_su3_algebra::<f64>();
    check_su3_algebra::<Float106>();
}

#[test]
fn test_covariant_derivative_gauge_term_preserves_the_norm() {
    // i g A is anti-Hermitian, so Re<psi, D psi> = 0 for a constant psi, whatever A is. The term
    // is linear in g and in A.
    let psi = [0.3, -0.7, 1.1, 0.4, -0.9, 0.2];
    let gluon: Vec<f64> = (0..32).map(|k| 0.25 * (k as f64) - 3.1).collect();
    let d = covariant_derivative_kernel(&psi, &[0.0; 24], &gluon, 1.0).unwrap();
    for mu in 0..4 {
        let flow: f64 = (0..6).map(|c| psi[c] * d[mu * 6 + c]).sum();
        assert!(flow.abs() < 1e-13, "mu = {mu}: {flow}");
    }
    let d3 = covariant_derivative_kernel(&psi, &[0.0; 24], &gluon, 3.0).unwrap();
    for (x, y) in d.iter().zip(&d3) {
        assert!((3.0 * x - y).abs() < 1e-13);
    }
}

#[test]
fn test_covariant_derivative_dimension_error_psi() {
    let psi = vec![1.0, 0.0]; // Wrong size
    let psi_gradient = vec![0.0; 24];
    let gluon_field = vec![0.0; 32];

    let result = covariant_derivative_kernel::<f64>(&psi, &psi_gradient, &gluon_field, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_covariant_derivative_dimension_error_gradient() {
    let psi = vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let psi_gradient = vec![0.0; 12]; // Wrong size
    let gluon_field = vec![0.0; 32];

    let result = covariant_derivative_kernel::<f64>(&psi, &psi_gradient, &gluon_field, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_covariant_derivative_dimension_error_gluon() {
    let psi = vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let psi_gradient = vec![0.0; 24];
    let gluon_field = vec![0.0; 16]; // Wrong size

    let result = covariant_derivative_kernel::<f64>(&psi, &psi_gradient, &gluon_field, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_covariant_derivative_non_finite_error() {
    // A NaN gluon component poisons the gauge term, producing a non-finite
    // result and exercising the NumericalInstability branch.
    let psi = vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let psi_gradient = vec![0.0; 24];
    let mut gluon_field = vec![0.0; 32];
    gluon_field[2] = f64::NAN; // A_0^3 = NaN drives λ_3 contribution to NaN
    let coupling = 1.0;

    let result = covariant_derivative_kernel::<f64>(&psi, &psi_gradient, &gluon_field, coupling);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// =============================================================================
// Wilson Loop Tests
// =============================================================================

#[test]
fn test_wilson_loop_trivial_path() {
    // Empty path should give Tr(I) = 3
    let gluon_values: Vec<f64> = vec![];
    let path_lengths: Vec<f64> = vec![];

    let result = wilson_loop_kernel::<f64>(&gluon_values, &path_lengths, 1.0);
    assert!(result.is_ok());
    assert!((result.unwrap() - 3.0).abs() < 1e-10);
}

#[test]
fn test_wilson_loop_zero_field() {
    // Zero gluon field should give W ≈ 3
    let gluon_values = vec![0.0; 16]; // 2 segments × 8 colors
    let path_lengths = vec![1.0, 1.0];

    let result = wilson_loop_kernel::<f64>(&gluon_values, &path_lengths, 1.0);
    assert!(result.is_ok());
    assert!((result.unwrap() - 3.0).abs() < 1e-10);
}

/// `Re Tr exp(i H)` from the power series, with `H = sum_a h_a lambda_a / 2`.
fn exponential_trace(h: [f64; 8]) -> f64 {
    type C = (f64, f64);
    let y = h[7] / 3.0_f64.sqrt();
    let m: [[C; 3]; 3] = [
        [(h[2] + y, 0.0), (h[0], -h[1]), (h[3], -h[4])],
        [(h[0], h[1]), (y - h[2], 0.0), (h[5], -h[6])],
        [(h[3], h[4]), (h[5], h[6]), (-2.0 * y, 0.0)],
    ];
    let mut term = [[(0.0, 0.0); 3]; 3];
    for (i, row) in term.iter_mut().enumerate() {
        row[i] = (1.0, 0.0);
    }
    let mut trace = 3.0;
    for n in 1..60 {
        // term = term * (i H) / n
        let mut next = [[(0.0, 0.0); 3]; 3];
        for (i, row) in next.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate() {
                for k in 0..3 {
                    let (a, b): C = term[i][k];
                    let (c, d) = m[k][j];
                    let scale = 0.5 / f64::from(n);
                    entry.0 -= (a * d + b * c) * scale;
                    entry.1 += (a * c - b * d) * scale;
                }
            }
        }
        term = next;
        trace += term[0][0].0 + term[1][1].0 + term[2][2].0;
    }
    trace
}

const WILSON_FIELDS: [[f64; 8]; 5] = [
    [1.0; 8],
    [0.3, -0.7, 0.2, 1.1, 0.4, -0.5, 0.9, -1.3],
    [-1.2, 0.8, 0.0, 0.6, -0.9, 1.4, 0.1, 0.7],
    [0.0, 1.5, -1.0, 0.0, 2.0, 0.5, -0.25, 0.0],
    [2.0, 0.0, 0.0, 2.0, 0.0, 2.0, 0.0, 0.0],
];

fn check_wilson_loop_against_the_exponential<R: RealField + FromPrimitive + Debug>(tol: f64) {
    let r = |x: f64| R::from_f64(x).unwrap();
    for field in WILSON_FIELDS {
        for scale in [0.01, 0.5, 1.0, 2.0] {
            // Two segments of the same field, of lengths 3 and -1, at g = scale / 2.
            let gluons: Vec<R> = field.iter().chain(&field).map(|&a| r(a)).collect();
            let got = wilson_loop_kernel(&gluons, &[r(3.0), r(-1.0)], r(0.5 * scale)).unwrap();
            let want = r(exponential_trace(field.map(|a| a * scale)));
            assert!(
                (got - want).abs() <= r(tol),
                "{field:?} x {scale}: {got:?}, expected {want:?}"
            );
        }
    }
}

#[test]
fn test_wilson_loop_is_the_trace_of_the_exponential() {
    check_wilson_loop_against_the_exponential::<BFloat16>(0.2);
    check_wilson_loop_against_the_exponential::<f32>(1e-5);
    check_wilson_loop_against_the_exponential::<f64>(1e-13);
    check_wilson_loop_against_the_exponential::<Float106>(1e-13);
}

#[test]
fn test_wilson_loop_of_a_single_colour() {
    // The first seven generators have the eigenvalues 1/2, -1/2 and 0, the eighth
    // 1 / (2 sqrt(3)) twice and -1 / sqrt(3).
    for a in 0..8 {
        for h in [1.0_f64, -2.5, 1e-3] {
            let mut field = [0.0; 8];
            field[a] = h;
            let want = if a < 7 {
                1.0 + 2.0 * (h / 2.0).cos()
            } else {
                2.0 * (h / 12.0_f64.sqrt()).cos() + (h / 3.0_f64.sqrt()).cos()
            };
            let got = wilson_loop_kernel(&field, &[1.0], 1.0).unwrap();
            assert!((got - want).abs() < 1e-14, "colour {a}, h = {h}: {got}");
        }
    }
}

fn check_wilson_loop_with_two_equal_phases<R: RealField + FromPrimitive + Debug>(sizes: &[f64]) {
    // H = s (v v^dagger - 1/3) with v = (1, 2i, 2) / 3 has the eigenvalues 2 s / 3 and twice
    // -s / 3. The components h_a = Tr(H lambda_a) are exact fractions times s.
    let r = |x: f64| R::from_f64(x).unwrap();
    let ninth = r(1.0) / r(9.0);
    let root3 = r(3.0).sqrt();
    for &size in sizes {
        let s = r(size);
        let mut field = [0.0, 4.0, -3.0, 4.0, 0.0, 0.0, -8.0, -3.0].map(|x| r(x) * ninth * s);
        field[7] /= root3;
        let got = wilson_loop_kernel(&field, &[r(1.0)], r(1.0)).unwrap();
        let third = s / r(3.0);
        let want = (third + third).cos() + third.cos() + third.cos();
        assert!(
            (got - want).abs() <= r(4.0) * R::epsilon() * s,
            "s = {size}: {got:?}, expected {want:?}"
        );
    }
}

#[test]
fn test_wilson_loop_with_two_equal_phases() {
    check_wilson_loop_with_two_equal_phases::<BFloat16>(&[2.0, 20.0]);
    check_wilson_loop_with_two_equal_phases::<f32>(&[2.0, 100.0, 1e4, 1e5]);
    check_wilson_loop_with_two_equal_phases::<f64>(&[2.0, 100.0, 1e4, 1e6, 1e10]);
    check_wilson_loop_with_two_equal_phases::<Float106>(&[2.0, 1e6]);
}

#[test]
fn test_wilson_loop_of_a_centre_element() {
    // h8 = 4 pi / sqrt(3) gives exp(2 pi i / 3) times the identity.
    let mut field = [0.0_f64; 8];
    field[7] = 4.0 * core::f64::consts::PI / 3.0_f64.sqrt();
    let w = wilson_loop_kernel(&field, &[1.0], 1.0).unwrap();
    assert!((w + 1.5).abs() < 1e-14, "{w}");
}

#[test]
fn test_wilson_loop_there_and_back_is_trivial() {
    let field = WILSON_FIELDS[1];
    let gluons: Vec<f64> = field.iter().chain(&field).copied().collect();
    assert_eq!(
        wilson_loop_kernel(&gluons, &[0.75, -0.75], 1.5).unwrap(),
        3.0
    );
}

#[test]
fn test_wilson_loop_refuses_phases_the_type_does_not_resolve() {
    let refused = |w: PhysicsErrorEnum| matches!(w, PhysicsErrorEnum::NumericalInstability { .. });
    for a in [1e16, 1e200] {
        let w = wilson_loop_kernel(&[a; 8], &[1.0_f64], 1.0);
        assert!(refused(w.unwrap_err().0), "{a}");
    }
    // sqrt(3) / 8 / epsilon is 27.7 for BFloat16.
    let single = |a: f64| {
        let mut field = [BFloat16::from_f64(0.0).unwrap(); 8];
        field[2] = BFloat16::from_f64(a).unwrap();
        let one = BFloat16::from_f64(1.0).unwrap();
        wilson_loop_kernel(&field, &[one], one)
    };
    assert!(single(27.0).is_ok());
    assert!(refused(single(28.5).unwrap_err().0));
    // Two components of 20 have the length 28.3.
    let mut field = [0.0; 8].map(|x| BFloat16::from_f64(x).unwrap());
    field[0] = BFloat16::from_f64(20.0).unwrap();
    field[2] = field[0];
    let one = BFloat16::from_f64(1.0).unwrap();
    assert!(refused(
        wilson_loop_kernel(&field, &[one], one).unwrap_err().0
    ));
}

#[test]
fn test_wilson_loop_dimension_error() {
    let gluon_values = vec![0.0; 8]; // 1 segment
    let path_lengths = vec![1.0, 2.0]; // 2 segments - mismatch

    let result = wilson_loop_kernel::<f64>(&gluon_values, &path_lengths, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_wilson_loop_non_finite_error() {
    let gluon_values = vec![f64::NAN; 8]; // 1 segment, NaN field
    let path_lengths = vec![1.0];

    let result = wilson_loop_kernel::<f64>(&gluon_values, &path_lengths, 1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// =============================================================================
// Confinement Potential Tests
// =============================================================================

#[test]
fn test_confinement_potential_linear() {
    // V(r) = σr for pure linear confinement
    let sigma = 0.18; // String tension in GeV²
    let r = 2.0;

    let result = confinement_potential_kernel::<f64>(r, sigma, None);
    assert!(result.is_ok());

    let v = result.unwrap();
    assert!((v - 0.36).abs() < 1e-10, "Expected V = 0.36, got {}", v);
}

#[test]
fn test_confinement_potential_with_coulomb() {
    // V(r) = σr - α/r
    let sigma = 0.18;
    let alpha = 0.3;
    let r = 2.0;

    let result = confinement_potential_kernel::<f64>(r, sigma, Some(alpha));
    assert!(result.is_ok());

    let v = result.unwrap();
    let expected = 0.21; // 0.36 - 0.15
    assert!(
        (v - expected).abs() < 1e-10,
        "Expected V = {}, got {}",
        expected,
        v
    );
}

#[test]
fn test_confinement_potential_nan_string_tension_error() {
    let r = confinement_potential_kernel::<f64>(1.0, f64::NAN, None);
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_confinement_potential_nan_coulomb_error() {
    let r = confinement_potential_kernel::<f64>(1.0, 0.18, Some(f64::NAN));
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_confinement_potential_zero_distance_error() {
    let result = confinement_potential_kernel::<f64>(0.0, 0.18, None);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_confinement_potential_negative_distance_error() {
    let result = confinement_potential_kernel::<f64>(-1.0, 0.18, None);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// =============================================================================
// Running Coupling (Asymptotic Freedom) Tests
// =============================================================================

#[test]
fn test_running_coupling_high_q2() {
    // At high Q², α_s should be small (asymptotic freedom)
    let q2 = 100.0; // 100 GeV²
    let lambda = 0.2; // Λ_QCD ≈ 200 MeV
    let nf = 3; // 3 light flavors

    let result = running_coupling_kernel::<f64>(q2, lambda, nf);
    assert!(result.is_ok());

    let alpha_s = result.unwrap();
    assert!(alpha_s < 1.0, "α_s should be < 1 at high Q²: {}", alpha_s);
    assert!(alpha_s > 0.0, "α_s should be positive: {}", alpha_s);
}

fn check_running_coupling<R: RealField + FromPrimitive + Debug>(rounding_units: f64) {
    // alpha_s = 4 pi / (b0 ln(Q^2 / Lambda^2)) with b0 = 11 - 2 n_f / 3. At Q^2 = 4 and
    // Lambda = 1/2 the logarithm is 4 ln 2, so alpha_s = pi / (b0 ln 2). b0 is 11, 9 and 7 at
    // n_f = 0, 3 and 6, and 1/3 at n_f = 16, the last flavor number with asymptotic freedom.
    let r = |x: f64| R::from_f64(x).unwrap();
    let ln2 = r(2.0).ln();
    for (nf, num, den) in [(0, 11.0, 1.0), (3, 9.0, 1.0), (6, 7.0, 1.0), (16, 1.0, 3.0)] {
        let want = R::pi() * r(den) / (r(num) * ln2);
        let got = running_coupling_kernel(r(4.0), r(0.5), nf).unwrap();
        // 11 - 2 n_f / 3 cancels to 1/3 at n_f = 16 and loses 5 bits.
        let units = if nf == 16 { 64.0 } else { 1.0 };
        assert!(
            (got - want).abs() <= want * R::epsilon() * r(rounding_units * units),
            "n_f = {nf}: {got:?}, expected {want:?}"
        );
    }
}

#[test]
fn test_running_coupling_matches_the_one_loop_formula() {
    check_running_coupling::<BFloat16>(4.0);
    check_running_coupling::<f32>(4.0);
    check_running_coupling::<f64>(4.0);
    // ln of a double-double carries a few hundred units in the last place.
    check_running_coupling::<Float106>(1024.0);

    let too_many = running_coupling_kernel::<f64>(4.0, 0.5, 17).unwrap_err();
    assert!(matches!(
        too_many.0,
        PhysicsErrorEnum::PhysicalInvariantBroken { .. }
    ));
}

#[test]
fn test_confinement_potential_refuses_an_overflowing_result() {
    for (r, sigma, alpha) in [(1e200, 1e200, None), (1e-200, 0.18, Some(1e200))] {
        assert!(matches!(
            confinement_potential_kernel::<f64>(r, sigma, alpha)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_running_coupling_decreases_with_q2() {
    // α_s(Q1²) > α_s(Q2²) when Q1² < Q2² (asymptotic freedom)
    let lambda = 0.2;
    let nf = 3;

    let alpha_low = running_coupling_kernel::<f64>(10.0, lambda, nf).unwrap();
    let alpha_high = running_coupling_kernel::<f64>(100.0, lambda, nf).unwrap();

    assert!(
        alpha_low > alpha_high,
        "α_s should decrease with Q²: α_s(10) = {}, α_s(100) = {}",
        alpha_low,
        alpha_high
    );
}

#[test]
fn test_running_coupling_q2_below_lambda_error() {
    // Q² ≤ Λ² should error (non-perturbative regime)
    let result = running_coupling_kernel::<f64>(0.01, 0.2, 3);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_running_coupling_zero_q2_error() {
    let result = running_coupling_kernel::<f64>(0.0, 0.2, 3);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_running_coupling_zero_lambda_error() {
    let result = running_coupling_kernel::<f64>(100.0, 0.0, 3);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_running_coupling_too_many_flavors_error() {
    // nf = 17 would make b0 = 11 - 34/3 < 0
    let result = running_coupling_kernel::<f64>(100.0, 0.2, 17);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_running_coupling_infinite_q2_non_finite_alpha_error() {
    // Infinite Q² passes the positivity/perturbative guards (inf > λ²) but makes
    // log_ratio = inf, so α_s = 4π/(b0·inf) = 0.0 → the `α_s <= 0.0` instability
    // branch triggers.
    let result = running_coupling_kernel::<f64>(f64::INFINITY, 0.2, 3);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_covariant_derivative_without_a_gluon_field_is_the_gradient() {
    let psi = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let gradient: Vec<f64> = (1..=24).map(f64::from).collect();
    let d = covariant_derivative_kernel(&psi, &gradient, &[0.0; 32], 1.3).unwrap();
    assert_eq!(d, gradient);
}

#[test]
fn test_confinement_potential_reports_a_non_finite_distance_as_such() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            confinement_potential_kernel(bad, 0.18, None).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}
