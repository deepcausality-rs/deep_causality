/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{
    AVOGADRO_CONSTANT, BOLTZMANN_CONSTANT, ELEMENTARY_CHARGE, FARADAY_CONSTANT,
    FIRST_RADIATION_CONSTANT, MOLAR_GAS_CONSTANT, PLANCK_CONSTANT, SECOND_RADIATION_CONSTANT,
    SPEED_OF_LIGHT, STEFAN_BOLTZMANN_CONSTANT, WIEN_DISPLACEMENT_LAW_CONSTANT,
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
    assert_eq!(BOLTZMANN_CONSTANT, 1.380649e-23);
    assert_eq!(AVOGADRO_CONSTANT, 6.02214076e23);
}

#[test]
fn test_derived_values_follow_from_the_exact_ones() {
    // Exact in the SI; CODATA prints ten digits.
    let tol = 1e-9;
    let (h, c, k) = (PLANCK_CONSTANT, SPEED_OF_LIGHT, BOLTZMANN_CONSTANT);
    assert_rel("R", MOLAR_GAS_CONSTANT, AVOGADRO_CONSTANT * k, tol);
    assert_rel(
        "F",
        FARADAY_CONSTANT,
        AVOGADRO_CONSTANT * ELEMENTARY_CHARGE,
        tol,
    );
    assert_rel("c_1", FIRST_RADIATION_CONSTANT, 2.0 * PI * h * c * c, tol);
    assert_rel("c_2", SECOND_RADIATION_CONSTANT, h * c / k, tol);
    assert_rel(
        "sigma",
        STEFAN_BOLTZMANN_CONSTANT,
        2.0 * PI.powi(5) * k.powi(4) / (15.0 * h.powi(3) * c * c),
        tol,
    );
    // b = c_2 / x, with x = 4.965 114 231 744 276 the root of x = 5 (1 - exp(-x)).
    let x = 4.965114231744276_f64;
    assert!((x - 5.0 * (1.0 - (-x).exp())).abs() < 1e-14);
    assert_rel("b", WIEN_DISPLACEMENT_LAW_CONSTANT, h * c / (k * x), tol);
}
