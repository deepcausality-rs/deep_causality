/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Comprehensive tests for Electroweak Radiative Corrections.
//!
//! Coverage includes:
//! - Veltman screening correction (Δρ)
//! - Weak radiative correction (Δr_weak)
//! - Effective weak mixing angle
//! - Full W mass solver with radiative corrections

use deep_causality_physics::theories::electroweak::{
    calculate_delta_r_weak, calculate_delta_rho, calculate_effective_angle, solve_w_mass,
};
use deep_causality_physics::{
    ALPHA_EM, ALPHA_EM_MZ, FERMI_CONSTANT, PhysicsErrorEnum, TOP_MASS, Z_MASS,
};

// ============================================================================
// Veltman Screening Correction (Δρ) Tests
// ============================================================================

/// The top correction is 3.1337e-3 for 100 GeV, and grows with the square of the mass.
#[test]
fn test_calculate_delta_rho() {
    for (mass, scale) in [(100.0, 1.0), (200.0, 4.0), (0.0, 0.0)] {
        let delta_rho: f64 = calculate_delta_rho(mass);
        assert!((delta_rho - 3.1337e-3 * scale).abs() < 1e-7, "{delta_rho}");
    }
}

// ============================================================================
// Weak Radiative Correction (Δr_weak) Tests
// ============================================================================

/// `cot²θ = 3` at `sin²θ = 1/4`.
#[test]
fn test_calculate_delta_r_weak() {
    let delta_r: f64 = calculate_delta_r_weak(0.25, 0.01);
    assert!((delta_r + 0.03).abs() < 1e-16, "{delta_r}");
}

// ============================================================================
// Effective Weak Mixing Angle Tests
// ============================================================================

/// `1/4 + 3/4 · 0.01`.
#[test]
fn test_calculate_effective_angle() {
    let sin2: f64 = calculate_effective_angle(0.25, 0.01);
    assert!((sin2 - 0.2575).abs() < 1e-15, "{sin2}");
}

// ============================================================================
// W Mass Solver Tests
// ============================================================================

/// The solution satisfies `M_W² (1 - M_W²/M_Z²) (1 - Δr) = π α / (√2 G_F)` with the weak Δr and
/// α(M_Z), and with the reported Δr and α(0). The measured mass is
/// 80.3692 ± 0.0133 GeV (PDG 2024, Eq. 10.62).
#[test]
fn test_solve_w_mass_solves_both_forms_of_the_mass_relation() {
    let c = solve_w_mass(Z_MASS, TOP_MASS, ALPHA_EM_MZ, ALPHA_EM, FERMI_CONSTANT).unwrap();
    let mw = c.w_mass_corrected;
    assert!((mw - 80.3692).abs() < 0.0133, "{mw}");

    let sin2 = 1.0 - (mw / Z_MASS).powi(2);
    let coupling = 2.0_f64.sqrt() * FERMI_CONSTANT * mw * mw * sin2 / core::f64::consts::PI;
    let delta_r_weak = -(1.0 - sin2) / sin2 * c.delta_rho;
    let weak = coupling * (1.0 - delta_r_weak) / ALPHA_EM_MZ;
    assert!((weak - 1.0).abs() < 1e-7, "{weak}");
    let standard = coupling * (1.0 - c.delta_r) / ALPHA_EM;
    assert!((standard - 1.0).abs() < 1e-7, "{standard}");

    assert_eq!(c.delta_rho, calculate_delta_rho(TOP_MASS));
    assert!((c.sin2_theta_eff - sin2 - (1.0 - sin2) * c.delta_rho).abs() < 1e-7);
}

/// A type with fewer digits stops at its own accuracy.
#[test]
fn test_solve_w_mass_f32() {
    let args = [Z_MASS, TOP_MASS, ALPHA_EM_MZ, ALPHA_EM, FERMI_CONSTANT].map(|x| x as f32);
    let c = solve_w_mass(args[0], args[1], args[2], args[3], args[4]).unwrap();
    assert!((c.w_mass_corrected - 80.3692).abs() < 0.0133);
}

/// At a fixed Δρ the relation depends on `M_Z² G_F` and `M_W / M_Z` alone. The top mass fixes Δρ.
#[test]
fn test_solve_w_mass_f32_scales_with_the_z_mass() {
    let reference: f64 = solve_w_mass(Z_MASS, TOP_MASS, ALPHA_EM_MZ, ALPHA_EM, FERMI_CONSTANT)
        .unwrap()
        .w_mass_corrected
        / Z_MASS;
    for scale in [1.0e-2, 1.0, 1.0e3, 1.0e6] {
        let g_f = FERMI_CONSTANT / scale / scale;
        let args = [Z_MASS * scale, TOP_MASS, ALPHA_EM_MZ, ALPHA_EM, g_f].map(|x| x as f32);
        let c = solve_w_mass(args[0], args[1], args[2], args[3], args[4]).unwrap();
        let ratio = c.w_mass_corrected / args[0];
        assert!(
            (ratio - reference as f32).abs() <= 4.0 * f32::EPSILON,
            "scale {scale}: {ratio}, expected {reference}"
        );
    }
}

#[test]
fn test_solve_w_mass_refuses_non_finite_input() {
    let args = [Z_MASS, TOP_MASS, ALPHA_EM_MZ, ALPHA_EM, FERMI_CONSTANT];
    for bad in [f64::NAN, f64::INFINITY] {
        for i in 0..args.len() {
            let mut a = args;
            a[i] = bad;
            let error = solve_w_mass(a[0], a[1], a[2], a[3], a[4]).unwrap_err();
            assert!(
                matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)),
                "argument {i} = {bad}: {error:?}"
            );
        }
    }
}

#[test]
fn test_solve_w_mass_refuses_unphysical_signs() {
    let args = [Z_MASS, TOP_MASS, ALPHA_EM_MZ, ALPHA_EM, FERMI_CONSTANT];
    let solve = |i: usize, value: f64| {
        let mut a = args;
        a[i] = value;
        solve_w_mass(a[0], a[1], a[2], a[3], a[4])
    };
    for (i, x) in args.into_iter().enumerate() {
        let error = solve(i, -x).unwrap_err();
        assert!(
            matches!(error.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
            "argument {i}: {error:?}"
        );
    }
    // Zero is refused for the couplings and accepted for the top mass, where Δρ vanishes.
    assert!(matches!(
        solve(3, 0.0).unwrap_err().0,
        PhysicsErrorEnum::PhysicalInvariantBroken(_)
    ));
    assert_eq!(solve(1, 0.0).unwrap().delta_rho, 0.0);
}

#[test]
fn test_solve_w_mass_negative_discriminant() {
    // Create conditions that would cause negative discriminant
    // This happens when A is too large relative to M_Z²
    // Using very small G_F to make A very large
    let mz = Z_MASS;
    let top_mass = TOP_MASS;
    let alpha_mz = ALPHA_EM_MZ;
    let alpha_0 = ALPHA_EM;
    let tiny_gf = 1e-20; // Unrealistically small G_F

    let result = solve_w_mass(mz, top_mass, alpha_mz, alpha_0, tiny_gf);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

/// Without a top quark the equation is a quadratic in `M_W²`.
#[test]
fn test_solve_w_mass_without_corrections() {
    let c = solve_w_mass(Z_MASS, 0.0, ALPHA_EM_MZ, ALPHA_EM, FERMI_CONSTANT).unwrap();
    assert_eq!(c.delta_rho, 0.0);
    let ratio = 4.0 * core::f64::consts::PI * ALPHA_EM_MZ
        / (2.0_f64.sqrt() * FERMI_CONSTANT * Z_MASS * Z_MASS);
    let expected = Z_MASS * ((1.0 + (1.0 - ratio).sqrt()) / 2.0).sqrt();
    assert!((c.w_mass_corrected - expected).abs() < 1e-11);
    assert!((c.delta_r - (1.0 - ALPHA_EM / ALPHA_EM_MZ)).abs() < 1e-15);
}

/// PDG 2024, Sec. 10, Eq. (10.23): `ρ_t = 0.00934 (m_t / 172.61 GeV)²`.
#[test]
fn test_delta_rho_matches_the_published_value() {
    let delta_rho: f64 = calculate_delta_rho(172.61);
    assert!((delta_rho - 0.00934).abs() < 5e-6, "{delta_rho}");
}
