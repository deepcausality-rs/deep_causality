/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Coverage for the propulsion constants and their typed real-field accessors.

use deep_causality_physics::{
    CORDELL_GAMMA_ENVELOPE_HI, CORDELL_GAMMA_ENVELOPE_LO, CORDELL_MACH_ENVELOPE_HI,
    CORDELL_MACH_ENVELOPE_LO, JARVINEN_ADAMS_BASELINE_CA0, JARVINEN_ADAMS_CA0_M2,
    JARVINEN_ADAMS_PRESERVED_DRAG_M2, JARVINEN_ADAMS_TRANSITION_CT_HI,
    JARVINEN_ADAMS_TRANSITION_CT_LO, JARVINEN_ADAMS_TRANSITION_CT_M2,
    JARVINEN_ADAMS_TRANSITION_PRESSURE_RATIO_HI, JARVINEN_ADAMS_TRANSITION_PRESSURE_RATIO_LO,
    KEYES_HEFNER_PERIPHERAL_RIPPLE_CT, SIBULKIN_SCALING_COEFFICIENT,
    jarvinen_adams_transition_ct_m2, jarvinen_adams_transition_pressure_ratio_lo,
    sibulkin_scaling_coefficient,
};

#[test]
fn test_transition_ct_accessor_matches_constant() {
    let v: f64 = jarvinen_adams_transition_ct_m2();
    assert_eq!(v, JARVINEN_ADAMS_TRANSITION_CT_M2);
    assert_eq!(v, 1.0);
}

#[test]
fn test_transition_pressure_ratio_accessor_matches_constant() {
    let v: f64 = jarvinen_adams_transition_pressure_ratio_lo();
    assert_eq!(v, JARVINEN_ADAMS_TRANSITION_PRESSURE_RATIO_LO);
    assert_eq!(v, 7.0);
}

#[test]
fn test_sibulkin_accessor_matches_constant() {
    let v: f64 = sibulkin_scaling_coefficient();
    assert_eq!(v, SIBULKIN_SCALING_COEFFICIENT);
    assert_eq!(v, 0.4);
}

#[test]
fn test_peripheral_ripple_onset_value() {
    // Keyes-Hefner peripheral bow-shock rippling onset (Korzun survey p. 6).
    assert_eq!(KEYES_HEFNER_PERIPHERAL_RIPPLE_CT, 3.0);
}

#[test]
fn test_preserved_drag_table_matches_figure_32() {
    // Forebody axial-force coefficients read off Fig. 32 (report p. 54) for M = 2.0; the table
    // stores them divided by the unpowered value.
    let figure = [
        (0.00, 1.25),
        (0.46, 0.27),
        (1.98, -0.04),
        (3.98, -0.12),
        (4.05, -0.13),
        (7.00, -0.15),
        (7.05, -0.15),
        (8.80, -0.15),
    ];
    for (ct, ca) in figure {
        let (_, fraction) = JARVINEN_ADAMS_PRESERVED_DRAG_M2
            .iter()
            .find(|(x, _)| *x == ct)
            .expect("the figure abscissa is a table row");
        assert!(
            (fraction * JARVINEN_ADAMS_CA0_M2 - ca).abs() < 0.025,
            "C_A({ct}) = {}, figure {ca}",
            fraction * JARVINEN_ADAMS_CA0_M2
        );
    }
    let (first, last) = (
        JARVINEN_ADAMS_PRESERVED_DRAG_M2[0],
        JARVINEN_ADAMS_PRESERVED_DRAG_M2[11],
    );
    assert_eq!((first.0, last.0), (0.0, 8.8), "documented domain");
    assert!(
        JARVINEN_ADAMS_PRESERVED_DRAG_M2
            .windows(2)
            .all(|w| w[0].0 < w[1].0),
        "interpolation needs a strictly increasing abscissa"
    );
}

#[test]
fn test_preserved_drag_drops_at_the_transition_coefficient() {
    // The steepest segment of the table is the jet-penetration to blunt-flow transition.
    let steepest = JARVINEN_ADAMS_PRESERVED_DRAG_M2
        .windows(2)
        .skip(1)
        .min_by(|a, b| {
            let slope = |w: &[(f64, f64)]| (w[1].1 - w[0].1) / (w[1].0 - w[0].0);
            slope(a).total_cmp(&slope(b))
        })
        .expect("the table has segments");
    assert_eq!((steepest[0].0, steepest[1].0), (1.03, 1.05));
    assert!((steepest[0].0 - JARVINEN_ADAMS_TRANSITION_CT_M2).abs() < 0.05);
}

#[test]
fn test_baseline_drag_table() {
    assert!(
        JARVINEN_ADAMS_BASELINE_CA0
            .windows(2)
            .all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1),
        "C_A0 rises with Mach over the tested range"
    );
    assert_eq!(JARVINEN_ADAMS_BASELINE_CA0[0], (0.6, 0.6));
    assert_eq!(JARVINEN_ADAMS_BASELINE_CA0[2], (1.05, 0.89));
    assert_eq!(JARVINEN_ADAMS_BASELINE_CA0[4], (2.0, JARVINEN_ADAMS_CA0_M2));
}

#[test]
fn test_envelope_bounds() {
    assert_eq!(JARVINEN_ADAMS_TRANSITION_PRESSURE_RATIO_HI, 7.2);
    assert_eq!(
        (
            JARVINEN_ADAMS_TRANSITION_CT_LO,
            JARVINEN_ADAMS_TRANSITION_CT_HI
        ),
        (0.5, 3.0)
    );
    assert_eq!(
        (CORDELL_MACH_ENVELOPE_LO, CORDELL_MACH_ENVELOPE_HI),
        (2.0, 4.0)
    );
    assert_eq!(
        (CORDELL_GAMMA_ENVELOPE_LO, CORDELL_GAMMA_ENVELOPE_HI),
        (1.2, 1.4)
    );
}
