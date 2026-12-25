/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{
    ATOMIC_MASS_CONSTANT, AVOGADRO_CONSTANT, BOHR_RADIUS, CLASSICAL_ELECTRON_RADIUS,
    ELECTRON_COMPTON_WAVELENGTH, ELECTRON_MASS, ELECTRON_MUON_MASS_RATIO,
    ELECTRON_PROTON_MASS_RATIO, FINE_STRUCTURE_CONSTANT, HARTREE_ENERGY, MUON_ELECTRON_MASS_RATIO,
    PLANCK_CONSTANT, PROTON_ELECTRON_MASS_RATIO, PROTON_MASS, RYDBERG_CONSTANT, SPEED_OF_LIGHT,
    THOMSON_CROSS_SECTION,
};
use std::f64::consts::PI;

/// Relative agreement of a constant with a value derived from other constants.
fn assert_rel(name: &str, got: f64, want: f64, tol: f64) {
    assert!(
        ((got - want) / want).abs() <= tol,
        "{name} = {got:e}, expected {want:e}"
    );
}

#[test]
fn test_masses_match_codata_2022() {
    // CODATA 2022: m_e = 9.109 383 7139(28)e-31, m_p = 1.672 621 925 95(52)e-27,
    // m_u = 1.660 539 068 92(52)e-27 kg.
    assert_eq!(ELECTRON_MASS, 9.1093837139e-31);
    assert_eq!(PROTON_MASS, 1.67262192595e-27);
    assert_eq!(ATOMIC_MASS_CONSTANT, 1.66053906892e-27);
    // N_A m_u is the molar mass constant, 1.000 000 001 05(31)e-3 kg/mol in CODATA 2022.
    assert_rel(
        "M_u",
        AVOGADRO_CONSTANT * ATOMIC_MASS_CONSTANT,
        1.00000000105e-3,
        1e-11,
    );
}

#[test]
fn test_mass_ratios_agree_with_the_masses() {
    assert_rel(
        "m_p/m_e",
        PROTON_ELECTRON_MASS_RATIO,
        PROTON_MASS / ELECTRON_MASS,
        1e-10,
    );
    assert_rel(
        "m_e/m_p",
        ELECTRON_PROTON_MASS_RATIO,
        1.0 / PROTON_ELECTRON_MASS_RATIO,
        1e-12,
    );
    assert_rel(
        "m_e/m_mu",
        ELECTRON_MUON_MASS_RATIO,
        1.0 / MUON_ELECTRON_MASS_RATIO,
        1e-8,
    );
}

#[test]
fn test_atomic_lengths_and_energies_follow_from_alpha() {
    // The tolerance covers the uncertainty of h/m_e, 3e-10 relative in CODATA 2022.
    let tol = 1e-9;
    let (h, c, alpha) = (PLANCK_CONSTANT, SPEED_OF_LIGHT, FINE_STRUCTURE_CONSTANT);
    let compton = h / (ELECTRON_MASS * c);
    assert_rel("lambda_C", ELECTRON_COMPTON_WAVELENGTH, compton, tol);
    assert_rel("a_0", BOHR_RADIUS, compton / (2.0 * PI * alpha), tol);
    assert_rel(
        "R_inf",
        RYDBERG_CONSTANT,
        alpha * alpha / (2.0 * compton),
        tol,
    );
    assert_rel("E_h", HARTREE_ENERGY, 2.0 * h * c * RYDBERG_CONSTANT, tol);
    assert_rel(
        "r_e",
        CLASSICAL_ELECTRON_RADIUS,
        alpha * alpha * BOHR_RADIUS,
        tol,
    );
    assert_rel(
        "sigma_e",
        THOMSON_CROSS_SECTION,
        8.0 * PI / 3.0 * CLASSICAL_ELECTRON_RADIUS * CLASSICAL_ELECTRON_RADIUS,
        tol,
    );
}
