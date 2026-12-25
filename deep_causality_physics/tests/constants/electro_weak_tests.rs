/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{
    ALPHA_EM, ALPHA_EM_MZ, ELEMENTARY_CHARGE, EM_COUPLING, EM_COUPLING_MZ, FERMI_CONSTANT,
    FINE_STRUCTURE_CONSTANT, GEV2_TO_NB, GEV2_TO_PB, HIGGS_MASS, HIGGS_VEV, PLANCK_CONSTANT,
    SIN2_THETA_W, SPEED_OF_LIGHT, TOP_MASS, W_MASS, Z_MASS, Z_PARTIAL_WIDTH_EE,
    Z_PARTIAL_WIDTH_HAD, Z_WIDTH,
};
use std::f64::consts::PI;

#[test]
fn test_measured_values_match_pdg_2024() {
    // Navas et al., Phys. Rev. D 110, 030001 (2024): summary tables, and Table 1.1 for G_F and
    // the MS-bar angle.
    assert_eq!(FERMI_CONSTANT, 1.1663788e-5);
    assert_eq!(W_MASS, 80.3692);
    assert_eq!(Z_MASS, 91.1880);
    assert_eq!(HIGGS_MASS, 125.20);
    assert_eq!(TOP_MASS, 172.57);
    assert_eq!(SIN2_THETA_W, 0.23129);
    assert_eq!(Z_WIDTH, 2.4955);
    assert_eq!(Z_PARTIAL_WIDTH_EE, 0.08391);
    assert_eq!(Z_PARTIAL_WIDTH_HAD, 1.7444);
}

#[test]
fn test_low_energy_coupling() {
    // CODATA 2022: 1/alpha = 137.035 999 177(21).
    assert!((1.0 / ALPHA_EM - 137.035999177).abs() < 1e-12);
    assert!((ALPHA_EM / FINE_STRUCTURE_CONSTANT - 1.0).abs() < 1e-10);
    assert!((EM_COUPLING - (4.0 * PI * ALPHA_EM).sqrt()).abs() < 1e-7);
}

#[test]
fn test_coupling_at_the_z_pole() {
    assert!((1.0 / ALPHA_EM_MZ - 127.930).abs() < 1e-12);
    assert!((EM_COUPLING_MZ - (4.0 * PI * ALPHA_EM_MZ).sqrt()).abs() < 1e-6);
}

#[test]
fn test_higgs_vev_follows_from_the_fermi_constant() {
    let vev = 1.0 / (2.0_f64.sqrt() * FERMI_CONSTANT).sqrt();
    assert!((HIGGS_VEV - vev).abs() < 5e-3, "v = {vev}");
}

#[test]
fn test_z_widths_reproduce_the_hadronic_pole_cross_section() {
    // sigma_had^0 = 12 pi Gamma_ee Gamma_had / (M_Z^2 Gamma_Z^2); LEP: 41.54 nb.
    let sigma = 12.0 * PI * Z_PARTIAL_WIDTH_EE * Z_PARTIAL_WIDTH_HAD
        / (deep_causality_physics::Z_MASS * Z_WIDTH).powi(2)
        * GEV2_TO_NB;
    assert!((sigma - 41.54).abs() < 0.1, "sigma_had = {sigma} nb");
}

#[test]
fn test_cross_section_conversion_is_hbar_c_squared() {
    // hbar c in GeV m; 1 nb = 1e-37 m^2.
    let hbar_c = PLANCK_CONSTANT / (2.0 * PI) * SPEED_OF_LIGHT / ELEMENTARY_CHARGE * 1e-9;
    let nb = hbar_c * hbar_c / 1e-37;
    assert!((GEV2_TO_NB / nb - 1.0).abs() < 1e-9, "(hbar c)^2 = {nb} nb");
    assert_eq!(GEV2_TO_PB, 389379372.1);
    assert!((GEV2_TO_PB / GEV2_TO_NB - 1000.0).abs() < 1e-9);
}
