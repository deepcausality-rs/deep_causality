/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    Area, Density, Force, JARVINEN_ADAMS_CA0_M2, JARVINEN_ADAMS_TRANSITION_CT_M2, PhysicsErrorEnum,
    Pressure, Speed, jarvinen_adams_baseline_axial_coefficient_kernel, momentum_flux_ratio_kernel,
    srp_flow_regime_margin_kernel, srp_preserved_drag_fraction_kernel,
    srp_thrust_coefficient_kernel, srp_total_axial_force_coefficient_kernel,
};

#[test]
fn test_thrust_coefficient_definition() {
    // C_T = T/(q_inf * S_ref): 1000 N, q = 500 Pa, S = 0.5 m^2 -> C_T = 4.0.
    let c_t = srp_thrust_coefficient_kernel(
        Force::new(1000.0_f64).unwrap(),
        Pressure::new(500.0).unwrap(),
        Area::new(0.5).unwrap(),
    )
    .unwrap();
    assert!((c_t - 4.0).abs() < 1e-12);
}

#[test]
fn test_thrust_coefficient_rejects_degenerate() {
    assert!(
        matches!(
            srp_thrust_coefficient_kernel(
                Force::new(1000.0_f64).unwrap(),
                Pressure::new(0.0).unwrap(),
                Area::new(0.5).unwrap()
            )
            .unwrap_err()
            .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            srp_thrust_coefficient_kernel(
                Force::new(-1.0_f64).unwrap(),
                Pressure::new(500.0).unwrap(),
                Area::new(0.5).unwrap()
            )
            .unwrap_err()
            .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // Zero reference area is a singularity.
    assert!(
        matches!(
            srp_thrust_coefficient_kernel(
                Force::new(1000.0_f64).unwrap(),
                Pressure::new(500.0).unwrap(),
                Area::new(0.0).unwrap()
            )
            .unwrap_err()
            .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_preserved_drag_interpolates_between_knots_and_rejects_nan() {
    // A C_T strictly between two digitized abscissae exercises the
    // interpolation arm (not an exact knot): between 0.46 (0.22) and 0.72
    // (0.17), a quarter of the way at 0.525, the value is 0.22 − 0.0125.
    let quarter = srp_preserved_drag_fraction_kernel(0.525_f64).unwrap();
    assert!((quarter - 0.2075).abs() < 1e-12, "{quarter}");
    // A non-finite C_T reaches the interpolator's finiteness guard (it passes
    // the c_t < 0 check because NaN comparisons are false).
    assert!(
        matches!(
            srp_preserved_drag_fraction_kernel(f64::NAN).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_momentum_flux_ratio_definition() {
    let j = momentum_flux_ratio_kernel(
        Density::new(2.0_f64).unwrap(),
        Speed::new(300.0).unwrap(),
        Density::new(0.5).unwrap(),
        Speed::new(100.0).unwrap(),
    )
    .unwrap();
    // (2 * 300^2) / (0.5 * 100^2) = 180000 / 5000
    assert!((j - 36.0).abs() < 1e-12);
}

#[test]
fn test_momentum_flux_ratio_rejects_zero_freestream() {
    assert!(
        matches!(
            momentum_flux_ratio_kernel(
                Density::new(2.0_f64).unwrap(),
                Speed::new(100.0).unwrap(),
                Density::new(0.0).unwrap(),
                Speed::new(200.0).unwrap()
            )
            .unwrap_err()
            .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_preserved_drag_reproduces_digitized_points() {
    // Every digitized (C_T, fraction) abscissa from JARVINEN_ADAMS_PRESERVED_DRAG_M2
    // must return its ordinate exactly (interpolation lands on the knot).
    for &(c_t, frac) in &[
        (0.00_f64, 1.00_f64),
        (0.46, 0.22),
        (1.05, 0.02),
        (1.98, -0.03),
        (8.80, -0.12),
    ] {
        let got = srp_preserved_drag_fraction_kernel(c_t).unwrap();
        assert!(
            (got - frac).abs() < 1e-9,
            "C_T {c_t}: got {got}, expected {frac}"
        );
    }
}

#[test]
fn test_preserved_drag_collapse_structure() {
    // The report's central-nozzle drag collapse: preserved fraction is a
    // small remnant of its unpowered (1.0) value by C_T ~ 1, corroborated by
    // the Korzun survey's "~10% of the no-jet value".
    let near_unity = srp_preserved_drag_fraction_kernel(1.05_f64).unwrap();
    assert!(
        near_unity < 0.10,
        "drag not collapsed at C_T ~ 1: {near_unity}"
    );
    // Monotone drop from C_T = 0 to the collapse.
    assert!(srp_preserved_drag_fraction_kernel(0.0_f64).unwrap() > 0.9);
    assert!(
        srp_preserved_drag_fraction_kernel(0.46_f64).unwrap()
            > srp_preserved_drag_fraction_kernel(1.03_f64).unwrap()
    );
}

#[test]
fn test_preserved_drag_rejects_out_of_domain() {
    assert!(
        matches!(
            srp_preserved_drag_fraction_kernel(-0.1_f64).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            srp_preserved_drag_fraction_kernel(9.0_f64).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    ); // domain ends at 8.8
}

#[test]
fn test_baseline_axial_coefficient_digitized_points() {
    for &(m, ca0) in &[
        (0.60_f64, 0.60_f64),
        (1.05, 0.89),
        (1.50, 1.12),
        (2.00, 1.25),
    ] {
        let got = jarvinen_adams_baseline_axial_coefficient_kernel(m).unwrap();
        assert!((got - ca0).abs() < 1e-9, "M {m}: got {got}, expected {ca0}");
    }
    // A quarter of the way from 0.60 (0.60) to 0.80 (0.68).
    let quarter = jarvinen_adams_baseline_axial_coefficient_kernel(0.65_f64).unwrap();
    assert!((quarter - 0.62).abs() < 1e-12, "{quarter}");
}

#[test]
fn test_baseline_axial_coefficient_rejects_out_of_envelope() {
    assert!(
        matches!(
            jarvinen_adams_baseline_axial_coefficient_kernel(0.4_f64)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            jarvinen_adams_baseline_axial_coefficient_kernel(2.5_f64)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_total_axial_force_non_monotone_band() {
    // At M = 2.0, C_A,total = C_T + preserved(C_T)*C_A0 dips BELOW the
    // unpowered C_A0 = 1.25 in the low-C_T band (lighting the engine gently
    // buys less deceleration than coasting), then rises as thrust dominates.
    let unpowered = JARVINEN_ADAMS_CA0_M2;
    let at_046 = srp_total_axial_force_coefficient_kernel(0.46_f64, 2.0).unwrap();
    // 0.46 + 0.22·1.25.
    assert!((at_046 - 0.735).abs() < 1e-12, "{at_046}");
    assert!(
        at_046 < unpowered,
        "low-C_T total axial force {at_046} should dip below unpowered {unpowered}"
    );
    // Marginal gain in the low band is well below 1 (thrust replacing lost drag).
    let at_00 = srp_total_axial_force_coefficient_kernel(0.0_f64, 2.0).unwrap();
    let marginal = (at_046 - at_00) / 0.46;
    assert!(
        marginal < 1.0,
        "marginal C_A per C_T in the collapse band should be < 1, got {marginal}"
    );
    // By high C_T thrust dominates and total axial force exceeds unpowered.
    let at_4 = srp_total_axial_force_coefficient_kernel(4.05_f64, 2.0).unwrap();
    assert!(at_4 > unpowered);
}

#[test]
fn test_flow_regime_margin_sign() {
    let transition = JARVINEN_ADAMS_TRANSITION_CT_M2; // 1.0 at M = 2
    assert_eq!(
        srp_flow_regime_margin_kernel(2.5_f64, transition).unwrap(),
        1.5
    );
    assert!(srp_flow_regime_margin_kernel(0.5_f64, transition).unwrap() < 0.0);
    assert!(
        srp_flow_regime_margin_kernel(1.0_f64, transition)
            .unwrap()
            .abs()
            < 1e-12
    );
}

#[test]
fn test_flow_regime_margin_rejects_bad_inputs() {
    assert!(
        matches!(
            srp_flow_regime_margin_kernel(-1.0_f64, 1.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            srp_flow_regime_margin_kernel(2.0_f64, 0.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_unpowered_vehicle_has_a_zero_thrust_coefficient_below_the_transition() {
    let c_t = srp_thrust_coefficient_kernel(
        Force::new(0.0_f64).unwrap(),
        Pressure::new(500.0).unwrap(),
        Area::new(0.5).unwrap(),
    )
    .unwrap();
    assert_eq!(c_t, 0.0);
    assert_eq!(srp_flow_regime_margin_kernel(c_t, 1.5).unwrap(), -1.5);
}

#[test]
fn test_srp_similarity_numbers_refuse_a_non_finite_divisor_or_result() {
    let thrust = Force::<f64>::new(1.0e5).unwrap();
    let area = Area::<f64>::new(1.0).unwrap();
    let rho = Density::<f64>::new(1.0).unwrap();
    let u = Speed::<f64>::new(1.0).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        for err in [
            srp_thrust_coefficient_kernel(thrust, Pressure::new_unchecked(bad), area).unwrap_err(),
            srp_thrust_coefficient_kernel(
                Force::new_unchecked(bad),
                Pressure::new(1.0e4).unwrap(),
                area,
            )
            .unwrap_err(),
            momentum_flux_ratio_kernel(rho, u, rho, Speed::new_unchecked(bad)).unwrap_err(),
            momentum_flux_ratio_kernel(rho, Speed::new_unchecked(bad), rho, u).unwrap_err(),
        ] {
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                    if m.contains("finite")),
                "{err:?}"
            );
        }
    }
}
