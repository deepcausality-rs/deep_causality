/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_physics::{
    BOLTZMANN_CONSTANT, MILLIKAN_WHITE_A_COEFFICIENT, MILLIKAN_WHITE_LOG_OFFSET,
    MILLIKAN_WHITE_MU_OFFSET, NO_GROUND_TERM_WEIGHT, NO_ION_GROUND_TERM_WEIGHT,
    NO_IONIZATION_ENERGY_EV, PARK_LIMITING_CROSS_SECTION, PARK_LIMITING_REFERENCE_TEMP,
    PLANCK_CONSTANT, SPEED_OF_LIGHT, THETA_VIB_N2, THETA_VIB_NO, THETA_VIB_O2,
    air_n2_mole_fraction, air_o2_mole_fraction, park_dissociation_q,
    park_no_ionization_activation_temp, park_no_ionization_exponent, park_no_ionization_prefactor,
    rp1232_ei_n_activation_temp, rp1232_ei_n_exponent, rp1232_ei_n_prefactor,
    rp1232_ei_o_activation_temp, rp1232_ei_o_exponent, rp1232_ei_o_prefactor,
    rp1232_n2_diss_activation_temp, rp1232_n2_diss_exponent, rp1232_n2_diss_prefactor,
    rp1232_n2_recomb_exponent, rp1232_n2_recomb_prefactor, rp1232_no_dr_activation_temp,
    rp1232_no_dr_exponent, rp1232_no_dr_prefactor, rp1232_o2_diss_activation_temp,
    rp1232_o2_diss_exponent, rp1232_o2_diss_prefactor, rp1232_o2_recomb_exponent,
    rp1232_o2_recomb_prefactor, rp1232_zeldovich_activation_temp, rp1232_zeldovich_exponent,
    rp1232_zeldovich_prefactor,
};

/// The forward rate coefficients of NASA RP-1232 (Gupta et al. 1990), Table II, page 46, plus the
/// backward rate of reaction 7: `[prefactor, exponent, activation temperature]`.
fn assert_arrhenius_accessors<R: RealField + FromPrimitive + core::fmt::Debug>() {
    let rows: [([R; 3], [f64; 3]); 7] = [
        (
            [
                rp1232_no_dr_prefactor::<R>(),
                rp1232_no_dr_exponent(),
                rp1232_no_dr_activation_temp(),
            ],
            [1.80e19, -1.0, 0.0],
        ),
        (
            [
                rp1232_ei_o_prefactor::<R>(),
                rp1232_ei_o_exponent(),
                rp1232_ei_o_activation_temp(),
            ],
            [3.6e31, -2.91, 1.58e5],
        ),
        (
            [
                rp1232_ei_n_prefactor::<R>(),
                rp1232_ei_n_exponent(),
                rp1232_ei_n_activation_temp(),
            ],
            [1.1e32, -314.0 / 100.0, 1.69e5],
        ),
        (
            [
                rp1232_o2_diss_prefactor::<R>(),
                rp1232_o2_diss_exponent(),
                rp1232_o2_diss_activation_temp(),
            ],
            [3.61e18, -1.0, 5.94e4],
        ),
        (
            [
                rp1232_n2_diss_prefactor::<R>(),
                rp1232_n2_diss_exponent(),
                rp1232_n2_diss_activation_temp(),
            ],
            [1.92e17, -0.5, 1.131e5],
        ),
        (
            [
                rp1232_zeldovich_prefactor::<R>(),
                rp1232_zeldovich_exponent(),
                rp1232_zeldovich_activation_temp(),
            ],
            [6.75e13, 0.0, 3.75e4],
        ),
        (
            [
                park_no_ionization_prefactor::<R>(),
                park_no_ionization_exponent(),
                park_no_ionization_activation_temp(),
            ],
            [9.03e9, 0.5, 3.24e4],
        ),
    ];
    for (row, (got, want)) in rows.into_iter().enumerate() {
        assert_eq!(
            got,
            want.map(|v| R::from_f64(v).expect("lifts")),
            "row {row}"
        );
    }
}

fn assert_other_accessors<R: RealField + FromPrimitive + core::fmt::Debug>() {
    let lift = |v: f64| R::from_f64(v).expect("lifts");
    // RP-1232 Table II, backward rates of reactions 1 and 2.
    assert_eq!(rp1232_o2_recomb_prefactor::<R>(), lift(3.01e15));
    assert_eq!(rp1232_o2_recomb_exponent::<R>(), lift(-0.5));
    assert_eq!(rp1232_n2_recomb_prefactor::<R>(), lift(1.09e16));
    assert_eq!(rp1232_n2_recomb_exponent::<R>(), lift(-0.5));
    assert_eq!(air_n2_mole_fraction::<R>(), lift(0.79));
    assert_eq!(air_o2_mole_fraction::<R>(), lift(0.21));
    assert_eq!(park_dissociation_q::<R>(), lift(0.7));
}

#[test]
fn test_accessors_return_the_table_values_f64() {
    assert_arrhenius_accessors::<f64>();
    assert_other_accessors::<f64>();
}

#[test]
fn test_accessors_return_the_table_values_f32() {
    assert_arrhenius_accessors::<f32>();
    assert_other_accessors::<f32>();
}

#[test]
fn test_vibrational_temperatures_follow_from_the_spectroscopic_constants() {
    // theta_v = h c omega_e / k_B with omega_e from Huber & Herzberg (1979):
    // N2 2358.57, O2 1580.19, NO 1904.20 cm^-1.
    let second_radiation_cm = PLANCK_CONSTANT * SPEED_OF_LIGHT / BOLTZMANN_CONSTANT * 100.0;
    for (theta, omega) in [
        (THETA_VIB_N2, 2358.57),
        (THETA_VIB_O2, 1580.19),
        (THETA_VIB_NO, 1904.20),
    ] {
        let want = second_radiation_cm * omega;
        assert!(
            (theta - want).abs() < 1.5,
            "theta_v = {theta}, expected {want}"
        );
    }
}

#[test]
fn test_millikan_white_and_park_values() {
    assert_eq!(MILLIKAN_WHITE_A_COEFFICIENT, 1.16e-3);
    assert_eq!(MILLIKAN_WHITE_MU_OFFSET, 0.015);
    // C is 8.00 in base-10 form.
    assert!((MILLIKAN_WHITE_LOG_OFFSET - 8.0 * 10.0_f64.ln()).abs() < 5e-3);
    // NASA TP-2867 (1989), Table I: A_s = 220 for N2.
    let a_n2 = MILLIKAN_WHITE_A_COEFFICIENT * 14.0_f64.sqrt() * THETA_VIB_N2.powf(4.0 / 3.0);
    assert!((a_n2 - 220.0).abs() < 2.2, "A_N2 = {a_n2}");
    // Park (1990): sigma_v = 1e-17 cm^2 (50000 K / T)^2.
    assert_eq!(PARK_LIMITING_CROSS_SECTION, 1.0e-21);
    assert_eq!(PARK_LIMITING_REFERENCE_TEMP, 50000.0);
    // NIST WebBook: 9.2642 eV.
    assert!((NO_IONIZATION_ENERGY_EV - 9.2642).abs() < 5e-3);
}

#[test]
fn test_no_ground_term_weights() {
    // NO X²Π: J = 1/2 and J = 3/2 components, each a Λ-doublet. NO⁺ X¹Σ⁺: one state.
    assert_eq!(NO_GROUND_TERM_WEIGHT, 4.0);
    assert_eq!(NO_ION_GROUND_TERM_WEIGHT, 1.0);
}
