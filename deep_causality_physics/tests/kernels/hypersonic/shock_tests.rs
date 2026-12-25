/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    PhysicsErrorEnum, Temperature, rankine_hugoniot_temperature_kernel, recovery_temperature_kernel,
};

#[test]
fn test_rankine_hugoniot_matches_the_normal_shock_relations() {
    // T₂/T₁ at M = 2, γ = 1.4 is 1.6875 (NACA Report 1135, Table II: 1.688). The other two rows
    // are the exact rational value of the relation: M = 25, γ = 7/5 gives 122.472, and
    // M = 3, γ = 6/5 gives 1.8668503….
    for (t1, mach, gamma, want) in [
        (200.0, 2.0, 1.4, 337.5),
        (200.0, 25.0, 1.4, 24_494.4),
        (250.0, 3.0, 1.2, 250.0 * 1.866_850_321_395_776),
    ] {
        let t2 =
            rankine_hugoniot_temperature_kernel(Temperature::<f64>::new(t1).unwrap(), mach, gamma)
                .unwrap()
                .value();
        assert!(
            (t2 - want).abs() < 1e-12 * want,
            "M = {mach}: {t2} vs {want}"
        );
    }
}

#[test]
fn test_rankine_hugoniot_reproduces_naca_1135_table_ii() {
    // NACA Report 1135, Table II, column T₂/T₁ (γ = 7/5), printed to four digits.
    for (mach, ratio) in [(1.25, 1.159), (1.5, 1.320), (1.75, 1.495), (2.1, 1.770)] {
        let t1 = Temperature::<f64>::new(1.0).unwrap();
        let t2 = rankine_hugoniot_temperature_kernel(t1, mach, 1.4)
            .unwrap()
            .value();
        assert!((t2 - ratio).abs() < 5.1e-4, "M = {mach}: {t2} vs {ratio}");
    }
}

#[test]
fn test_rankine_hugoniot_identity_at_mach1() {
    // A Mach-1 "shock" is no jump: T_post = T_inf.
    let t_inf = Temperature::<f64>::new(300.0).unwrap();
    let t_post = rankine_hugoniot_temperature_kernel(t_inf, 1.0, 1.4).unwrap();
    assert!((t_post.value() - 300.0).abs() < 1e-9);
}

#[test]
fn test_rankine_hugoniot_rejects_bad_inputs() {
    let t_inf = Temperature::<f64>::new(200.0).unwrap();
    assert!(
        matches!(
            rankine_hugoniot_temperature_kernel(t_inf, 0.5, 1.4)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    ); // M < 1
    assert!(
        matches!(
            rankine_hugoniot_temperature_kernel(t_inf, 25.0, 1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    ); // γ ≤ 1
}

#[test]
fn test_recovery_temperature_subtracts_kinetic_term() {
    // T_tr = T_post − ½|u|²/c_p.
    let t_post = Temperature::<f64>::new(24500.0).unwrap();
    let t_tr = recovery_temperature_kernel(t_post, 2000.0, 1004.0).unwrap();
    let expected = 24500.0 - 0.5 * 2000.0 * 2000.0 / 1004.0;
    assert!((t_tr.value() - expected).abs() < 1e-6);
    // The line above retypes the kernel's formula. The arithmetic worked out independently:
    // 0.5 * 2000^2 = 2e6, divided by c_p = 1004 gives 1992.0318725..., so T_tr = 22507.968127...
    assert!(
        (t_tr.value() - 22_507.968_127_490_04).abs() < 1e-8,
        "T_tr = {}, expected 22507.968127",
        t_tr.value()
    );
}

#[test]
fn test_recovery_temperature_overcooling_errors() {
    // Subtracting more enthalpy than available drives T below 0 ⇒ rejected.
    let t_post = Temperature::<f64>::new(300.0).unwrap();
    assert!(
        matches!(
            recovery_temperature_kernel(t_post, 2000.0, 1004.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::ZeroKelvinViolation
        ),
        "expected a ZeroKelvinViolation refusal"
    );
}

#[test]
fn test_recovery_temperature_rejects_bad_cp() {
    let t_post = Temperature::<f64>::new(24500.0).unwrap();
    assert!(
        matches!(
            recovery_temperature_kernel(t_post, 2000.0, 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_rankine_hugoniot_rejects_a_zero_freestream_temperature() {
    let zero = Temperature::<f64>::new(0.0).unwrap();
    let err = rankine_hugoniot_temperature_kernel(zero, 2.0, 1.4).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("Freestream temperature")),
        "{err:?}"
    );
}

#[test]
fn test_shock_kernels_reject_non_finite_inputs() {
    let t = Temperature::<f64>::new(24_500.0).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        for (result, message) in [
            (
                rankine_hugoniot_temperature_kernel(t, bad, 1.4),
                "Mach number",
            ),
            (
                rankine_hugoniot_temperature_kernel(t, 2.0, bad),
                "specific heats",
            ),
            (recovery_temperature_kernel(t, bad, 1004.0), "Speed"),
        ] {
            let err = result.unwrap_err();
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains(message)),
                "{err:?}"
            );
        }
        let err = recovery_temperature_kernel(t, 2000.0, bad).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("c_p")),
            "{err:?}"
        );
    }
}

#[test]
fn test_recovery_temperature_refuses_a_negative_speed() {
    let t = Temperature::<f64>::new(24_500.0).unwrap();
    let err = recovery_temperature_kernel(t, -2000.0, 1004.0).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("Speed")),
        "{err:?}"
    );
    // Zero is the smallest speed accepted: a gas at rest keeps its temperature.
    let at_rest = recovery_temperature_kernel(t, 0.0, 1004.0).unwrap();
    assert_eq!(at_rest.value(), 24_500.0);
}
