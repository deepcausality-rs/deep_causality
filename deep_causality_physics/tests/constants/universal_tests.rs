/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{
    COSMOLOGICAL_CONSTANT, G, NEWTONIAN_CONSTANT_OF_GRAVITATION, PLANCK_CONSTANT, PLANCK_LENGTH,
    PLANCK_MASS, REDUCED_PLANCK_CONSTANT, SPEED_OF_LIGHT, VACUUM_ELECTRIC_PERMITTIVITY,
    VACUUM_MAGNETIC_PERMEABILITY, reduced_planck_constant, speed_of_light,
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
fn test_exact_si_values() {
    assert_eq!(SPEED_OF_LIGHT, 299792458.0);
    assert_eq!(PLANCK_CONSTANT, 6.62607015e-34);
    assert_eq!(G, 9.80665); // standard acceleration of gravity, 3rd CGPM 1901
    assert_rel(
        "hbar",
        REDUCED_PLANCK_CONSTANT,
        PLANCK_CONSTANT / (2.0 * PI),
        1e-9,
    );
}

#[test]
fn test_vacuum_constants_satisfy_the_wave_speed_relation() {
    assert_rel(
        "mu_0 eps_0 c^2",
        VACUUM_MAGNETIC_PERMEABILITY
            * VACUUM_ELECTRIC_PERMITTIVITY
            * SPEED_OF_LIGHT
            * SPEED_OF_LIGHT,
        1.0,
        1e-10,
    );
    // mu_0 / (4 pi 1e-7) - 1 = -1.3(1.6)e-10 in CODATA 2022.
    assert_rel("mu_0", VACUUM_MAGNETIC_PERMEABILITY, 4e-7 * PI, 1e-9);
}

#[test]
fn test_gravitation_and_planck_units() {
    assert_eq!(NEWTONIAN_CONSTANT_OF_GRAVITATION, 6.67430e-11);
    let (hbar, c, big_g) = (
        REDUCED_PLANCK_CONSTANT,
        SPEED_OF_LIGHT,
        NEWTONIAN_CONSTANT_OF_GRAVITATION,
    );
    assert_rel(
        "l_P",
        PLANCK_LENGTH,
        (hbar * big_g / c.powi(3)).sqrt(),
        1e-6,
    );
    assert_rel("m_P", PLANCK_MASS, (hbar * c / big_g).sqrt(), 1e-6);
    // Lambda = 3 Omega_L (H_0/c)^2 with the Planck 2018 values H_0 = 67.4 km/s/Mpc and
    // Omega_L = 0.685. The constant is stated to two digits.
    let hubble = 67.4e3 / 3.085_677_581_491_367e22;
    assert_rel(
        "Lambda",
        COSMOLOGICAL_CONSTANT,
        3.0 * 0.685 * (hubble / c).powi(2),
        0.02,
    );
}

#[test]
fn test_accessors_return_the_constant_at_each_precision() {
    assert_eq!(speed_of_light::<f64>(), 299792458.0);
    assert_eq!(speed_of_light::<f32>(), 299792458.0_f32);
    assert_eq!(reduced_planck_constant::<f64>(), 1.054571817e-34);
    assert_eq!(reduced_planck_constant::<f32>(), 1.054_571_8e-34_f32);
}
