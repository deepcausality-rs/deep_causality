/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{
    BOHR_MAGNETON, ELECTRON_CHARGE_TO_MASS_QUOTIENT, ELECTRON_MAGNETIC_MOMENT, ELECTRON_MASS,
    ELEMENTARY_CHARGE, FINE_STRUCTURE_CONSTANT, JOSEPHSON_CONSTANT, MAGNETIC_FLUX_QUANTUM,
    MUON_ELECTRON_MASS_RATIO, MUON_MAGNETIC_MOMENT, NEUTRON_MAGNETIC_MOMENT, NUCLEAR_MAGNETON,
    PLANCK_CONSTANT, PROTON_MAGNETIC_MOMENT, PROTON_MASS, SPEED_OF_LIGHT,
    VACUUM_ELECTRIC_PERMITTIVITY, VON_KLITZING_CONSTANT,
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
fn test_elementary_charge_and_alpha() {
    assert_eq!(ELEMENTARY_CHARGE, 1.602176634e-19); // exact in the SI
    assert_rel(
        "alpha",
        FINE_STRUCTURE_CONSTANT,
        ELEMENTARY_CHARGE * ELEMENTARY_CHARGE
            / (2.0 * VACUUM_ELECTRIC_PERMITTIVITY * PLANCK_CONSTANT * SPEED_OF_LIGHT),
        1e-10,
    );
}

#[test]
fn test_quantum_electrical_standards_follow_from_e_and_h() {
    // Exact in the SI; CODATA prints ten digits.
    let tol = 1e-9;
    let (e, h) = (ELEMENTARY_CHARGE, PLANCK_CONSTANT);
    assert_rel("K_J", JOSEPHSON_CONSTANT, 2.0 * e / h, tol);
    assert_rel("R_K", VON_KLITZING_CONSTANT, h / (e * e), tol);
    assert_rel("Phi_0", MAGNETIC_FLUX_QUANTUM, h / (2.0 * e), tol);
}

#[test]
fn test_magnetons_and_charge_to_mass_quotient() {
    let tol = 1e-9;
    let e_hbar = ELEMENTARY_CHARGE * PLANCK_CONSTANT / (2.0 * PI);
    assert_rel("mu_B", BOHR_MAGNETON, e_hbar / (2.0 * ELECTRON_MASS), tol);
    assert_rel("mu_N", NUCLEAR_MAGNETON, e_hbar / (2.0 * PROTON_MASS), tol);
    assert_rel(
        "-e/m_e",
        ELECTRON_CHARGE_TO_MASS_QUOTIENT,
        -ELEMENTARY_CHARGE / ELECTRON_MASS,
        tol,
    );
}

#[test]
fn test_magnetic_moments_match_the_published_ratios() {
    // CODATA 2022 ratios: mu_e/mu_B = -1.001 159 652 180 46, mu_p/mu_N = 2.792 847 344 63,
    // mu_n/mu_N = -1.913 042 76.
    assert_rel(
        "mu_e/mu_B",
        ELECTRON_MAGNETIC_MOMENT / BOHR_MAGNETON,
        -1.00115965218046,
        1e-10,
    );
    assert_rel(
        "mu_p/mu_N",
        PROTON_MAGNETIC_MOMENT / NUCLEAR_MAGNETON,
        2.79284734463,
        1e-9,
    );
    assert_rel(
        "mu_n/mu_N",
        NEUTRON_MAGNETIC_MOMENT / NUCLEAR_MAGNETON,
        -1.91304276,
        1e-7,
    );
    // mu_mu = -(1 + a_mu) mu_B m_e/m_mu with a_mu = 1.165 920 62e-3.
    assert_rel(
        "mu_mu",
        MUON_MAGNETIC_MOMENT,
        -(1.0 + 1.16592062e-3) * BOHR_MAGNETON / MUON_ELECTRON_MASS_RATIO,
        5e-8,
    );
}
