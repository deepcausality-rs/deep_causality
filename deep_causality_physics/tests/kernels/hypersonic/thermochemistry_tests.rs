/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    PARK_NO_IONIZATION_ACTIVATION_TEMP, PARK_NO_IONIZATION_EXPONENT, PARK_NO_IONIZATION_PREFACTOR,
    PhysicsErrorEnum, THETA_VIB_N2, THETA_VIB_O2, Temperature, VibrationalTemperature,
    arrhenius_rate_kernel, vibrational_relaxation_kernel,
};

// ── Arrhenius rate kernel ────────────────────────────────────────────────

#[test]
fn test_arrhenius_matches_closed_form() {
    // k(T) = Cf · T^η · exp(−θd / T) with the Gupta RP-1232 N+O→NO⁺+e⁻ coeffs.
    let t = Temperature::<f64>::new(7000.0).unwrap();
    let k = arrhenius_rate_kernel(
        t,
        PARK_NO_IONIZATION_PREFACTOR,
        PARK_NO_IONIZATION_EXPONENT,
        PARK_NO_IONIZATION_ACTIVATION_TEMP,
    )
    .unwrap();
    let expected = PARK_NO_IONIZATION_PREFACTOR
        * 7000.0_f64.powf(PARK_NO_IONIZATION_EXPONENT)
        * (-PARK_NO_IONIZATION_ACTIVATION_TEMP / 7000.0).exp();
    assert!((k.value() - expected).abs() / expected < 1e-12);
    assert!(k.value() > 0.0);
}

#[test]
fn test_arrhenius_monotonic_in_temperature() {
    // For θd > 0 the forward rate increases with temperature.
    let lo = arrhenius_rate_kernel(
        Temperature::<f64>::new(5000.0).unwrap(),
        PARK_NO_IONIZATION_PREFACTOR,
        PARK_NO_IONIZATION_EXPONENT,
        PARK_NO_IONIZATION_ACTIVATION_TEMP,
    )
    .unwrap();
    let hi = arrhenius_rate_kernel(
        Temperature::<f64>::new(9000.0).unwrap(),
        PARK_NO_IONIZATION_PREFACTOR,
        PARK_NO_IONIZATION_EXPONENT,
        PARK_NO_IONIZATION_ACTIVATION_TEMP,
    )
    .unwrap();
    assert!(hi.value() > lo.value());
}

#[test]
fn test_arrhenius_rejects_nonpositive_temperature() {
    // Temperature::new already rejects negatives; zero is rejected by the kernel.
    let zero = Temperature::<f64>::new(0.0).unwrap();
    assert!(
        matches!(
            arrhenius_rate_kernel(zero, 1.0, 0.0, 100.0).unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_arrhenius_accepts_a_zero_prefactor() {
    let t = Temperature::<f64>::new(1000.0).unwrap();
    let k = arrhenius_rate_kernel(t, 0.0, 0.5, 100.0).unwrap();
    assert_eq!(k.value(), 0.0);
}

#[test]
fn test_arrhenius_rejects_negative_prefactor() {
    let t = Temperature::<f64>::new(7000.0).unwrap();
    assert!(
        matches!(
            arrhenius_rate_kernel(t, -1.0, 0.0, 100.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// ── Vibrational relaxation (LER) kernel ──────────────────────────────────

#[test]
fn test_vibrational_relaxation_zero_dt_is_identity() {
    let t_ve = VibrationalTemperature::<f64>::new(300.0).unwrap();
    let t_tr = Temperature::<f64>::new(7000.0).unwrap();
    let out = vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 14.0, THETA_VIB_N2, 0.0).unwrap();
    assert!((out.value() - 300.0).abs() < 1e-9);
}

#[test]
fn test_vibrational_relaxation_large_dt_reaches_target() {
    // dt ≫ τ ⇒ T_ve → T_tr (the stiff / equilibrium limit), bounded, no overshoot.
    let t_ve = VibrationalTemperature::<f64>::new(300.0).unwrap();
    let t_tr = Temperature::<f64>::new(7000.0).unwrap();
    let out = vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 14.0, THETA_VIB_N2, 1.0).unwrap();
    assert!((out.value() - 7000.0).abs() < 1.0);
    assert!(out.value() <= 7000.0); // never overshoots the target
}

#[test]
fn test_vibrational_relaxation_matches_the_millikan_white_time() {
    // The Millikan–White time and the exponential update, evaluated in 40-digit decimal
    // arithmetic from A = 1.16e-3, B = 0.015 and C = 18.42. τ is 1.721e-6 s in the first row
    // (N₂–N₂ at 1 atm) and 2.454e-6 s in the second (O₂–O₂ at 0.05 atm).
    for (t_ve, t_tr, p, mu, theta, dt, want) in [
        (
            300.0,
            7_000.0,
            1.0,
            14.0,
            THETA_VIB_N2,
            2.0e-6,
            4_903.983_090_567_594,
        ),
        (
            4_000.0,
            9_000.0,
            0.05,
            16.0,
            THETA_VIB_O2,
            1.0e-5,
            8_915.040_758_272_085,
        ),
    ] {
        let out = vibrational_relaxation_kernel(
            VibrationalTemperature::<f64>::new(t_ve).unwrap(),
            Temperature::<f64>::new(t_tr).unwrap(),
            p,
            mu,
            theta,
            dt,
        )
        .unwrap()
        .value();
        assert!((out - want).abs() < 1e-11 * want, "{out} vs {want}");
    }
}

#[test]
fn test_two_half_steps_equal_one_full_step() {
    let t_tr = Temperature::<f64>::new(7000.0).unwrap();
    let step =
        |t_ve, dt| vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 14.0, THETA_VIB_N2, dt).unwrap();
    let start = VibrationalTemperature::<f64>::new(300.0).unwrap();
    let full = step(start, 2.0e-6).value();
    let halves = step(step(start, 1.0e-6), 1.0e-6).value();
    assert!((full - halves).abs() < 1e-9, "{full} vs {halves}");
}

#[test]
fn test_vibrational_relaxation_rejects_bad_inputs() {
    let t_ve = VibrationalTemperature::<f64>::new(300.0).unwrap();
    let t_tr = Temperature::<f64>::new(7000.0).unwrap();
    assert!(
        matches!(
            vibrational_relaxation_kernel(t_ve, t_tr, 0.0, 14.0, THETA_VIB_N2, 1e-6)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 0.0, THETA_VIB_N2, 1e-6)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 14.0, 0.0, 1e-6)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 14.0, THETA_VIB_N2, -1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_thermochemistry_rejects_non_finite_inputs() {
    let t = Temperature::<f64>::new(7000.0).unwrap();
    let t_ve = VibrationalTemperature::<f64>::new(300.0).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        for result in [
            arrhenius_rate_kernel(t, bad, 0.0, 100.0),
            arrhenius_rate_kernel(t, 1.0, bad, 100.0),
            arrhenius_rate_kernel(t, 1.0, 0.0, bad),
        ] {
            let err = result.unwrap_err();
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                    if m.contains("coefficients must be finite")),
                "{err:?}"
            );
        }
        let err = vibrational_relaxation_kernel(t_ve, t, 1.0, 14.0, THETA_VIB_N2, bad).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("Timestep")),
            "{err:?}"
        );
        // A non-finite pressure, mass or characteristic temperature gives no relaxation time.
        for result in [
            vibrational_relaxation_kernel(t_ve, t, bad, 14.0, THETA_VIB_N2, 1e-6),
            vibrational_relaxation_kernel(t_ve, t, 1.0, bad, THETA_VIB_N2, 1e-6),
            vibrational_relaxation_kernel(t_ve, t, 1.0, 14.0, bad, 1e-6),
        ] {
            let err = result.unwrap_err();
            assert!(
                matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m)
                    if m.contains("relaxation time")),
                "{err:?}"
            );
        }
    }
    let err = arrhenius_rate_kernel(t, 1.0, 0.0, -100.0).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "{err:?}"
    );
    let zero = Temperature::<f64>::new(0.0).unwrap();
    let err = vibrational_relaxation_kernel(t_ve, zero, 1.0, 14.0, THETA_VIB_N2, 1e-6).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("Translational")),
        "{err:?}"
    );
}

#[test]
fn test_arrhenius_refuses_a_non_finite_temperature() {
    // T^η with η < 0 is zero at an infinite temperature.
    for bad in [f64::NAN, f64::INFINITY] {
        let err =
            arrhenius_rate_kernel(Temperature::new_unchecked(bad), 1.0, -1.0, 0.0).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("Temperature")),
            "{err:?}"
        );
    }
}
