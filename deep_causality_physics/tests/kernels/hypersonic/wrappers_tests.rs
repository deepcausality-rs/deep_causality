/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    ElectronTemperature, EquilibriumConstant, IonizationFraction, NO_IONIZATION_ENERGY_EV,
    THETA_VIB_N2, Temperature, VibrationalTemperature, arrhenius_rate, arrhenius_rate_kernel,
    dissociation_equilibrium_fraction, dissociation_equilibrium_fraction_kernel, electron_density,
    electron_density_kernel, electron_impact_ionization_n_rate,
    electron_impact_ionization_n_rate_kernel, electron_impact_ionization_o_rate,
    electron_impact_ionization_o_rate_kernel, finite_rate_ionization_fixed_point,
    finite_rate_ionization_fixed_point_kernel, n2_dissociation_equilibrium,
    n2_dissociation_equilibrium_kernel, no_associative_ionization_rate,
    no_associative_ionization_rate_kernel, no_dissociative_recombination_rate,
    no_dissociative_recombination_rate_kernel, o2_dissociation_equilibrium,
    o2_dissociation_equilibrium_kernel, park_controlling_temperature,
    park_controlling_temperature_kernel, park2t_ionization_surrogate,
    park2t_ionization_surrogate_kernel, rankine_hugoniot_temperature,
    rankine_hugoniot_temperature_kernel, recovery_temperature, recovery_temperature_kernel,
    saha_ionization_fraction, saha_ionization_fraction_kernel, vibrational_relaxation,
    vibrational_relaxation_kernel, zeldovich_exchange_rate, zeldovich_exchange_rate_kernel,
};

#[test]
fn test_vibrational_relaxation_wrapper() {
    let t_ve = VibrationalTemperature::<f64>::new(300.0).unwrap();
    let t_tr = Temperature::<f64>::new(7000.0).unwrap();
    let ok = vibrational_relaxation(t_ve, t_tr, 1.0, 14.0, THETA_VIB_N2, 1.0);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        vibrational_relaxation_kernel(t_ve, t_tr, 1.0, 14.0, THETA_VIB_N2, 1.0).unwrap(),
        "vibrational_relaxation must carry the value its kernel produced"
    );
    if let Some(v) = ok.value() {
        assert!((v.value() - 7000.0).abs() < 1.0);
    } else {
        panic!("expected Value");
    }
    // Error arm: zero pressure.
    let err = vibrational_relaxation(t_ve, t_tr, 0.0, 14.0, THETA_VIB_N2, 1.0);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Singularity"),
        "expected a Singularity refusal, got {err}"
    );
}

#[test]
fn test_arrhenius_rate_wrapper() {
    let t = Temperature::<f64>::new(7000.0).unwrap();
    let ok = arrhenius_rate(t, 9.03e9, 0.5, 32400.0);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        arrhenius_rate_kernel(t, 9.03e9, 0.5, 32400.0).unwrap(),
        "arrhenius_rate must carry the value its kernel produced"
    );
    if let Some(v) = ok.value() {
        assert!(v.value() > 0.0);
    } else {
        panic!("expected Value");
    }
    let err = arrhenius_rate(Temperature::<f64>::new(0.0).unwrap(), 1.0, 0.0, 100.0);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Singularity"),
        "expected a Singularity refusal, got {err}"
    );
}

#[test]
fn test_saha_wrapper() {
    let t = Temperature::<f64>::new(8000.0).unwrap();
    let ok = saha_ionization_fraction(t, 1.0e22, NO_IONIZATION_ENERGY_EV, 2.0);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        saha_ionization_fraction_kernel(t, 1.0e22, NO_IONIZATION_ENERGY_EV, 2.0).unwrap(),
        "saha_ionization_fraction must carry the value its kernel produced"
    );
    let err = saha_ionization_fraction(t, 0.0, NO_IONIZATION_ENERGY_EV, 2.0);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Singularity"),
        "expected a Singularity refusal, got {err}"
    );
}

#[test]
fn test_surrogate_wrapper() {
    let t = Temperature::<f64>::new(8000.0).unwrap();
    let ok = park2t_ionization_surrogate(t, 1.0e22);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        park2t_ionization_surrogate_kernel(t, 1.0e22).unwrap(),
        "park2t_ionization_surrogate must carry the value its kernel produced"
    );
    if let Some(v) = ok.value() {
        assert!(v.value() > 0.0);
    } else {
        panic!("expected Value");
    }
    let err = park2t_ionization_surrogate(t, 0.0);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Singularity"),
        "expected a Singularity refusal, got {err}"
    );
}

#[test]
fn test_electron_density_wrapper() {
    let alpha = IonizationFraction::<f64>::new(0.01).unwrap();
    let ok = electron_density(alpha, 1.0e22);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        electron_density_kernel(alpha, 1.0e22).unwrap(),
        "electron_density must carry the value its kernel produced"
    );
    let err = electron_density(alpha, -1.0);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Physical Invariant Broken"),
        "expected a Physical Invariant Broken refusal, got {err}"
    );
}

#[test]
fn test_rankine_hugoniot_wrapper() {
    let t_inf = Temperature::<f64>::new(200.0).unwrap();
    let ok = rankine_hugoniot_temperature(t_inf, 25.0, 1.4);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        rankine_hugoniot_temperature_kernel(t_inf, 25.0, 1.4).unwrap(),
        "rankine_hugoniot_temperature must carry the value its kernel produced"
    );
    if let Some(v) = ok.value() {
        assert!(v.value() > 1.0e4);
    } else {
        panic!("expected Value");
    }
    let err = rankine_hugoniot_temperature(t_inf, 0.5, 1.4);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Physical Invariant Broken"),
        "expected a Physical Invariant Broken refusal, got {err}"
    );
}

#[test]
fn test_recovery_temperature_wrapper() {
    let t_post = Temperature::<f64>::new(24500.0).unwrap();
    let ok = recovery_temperature(t_post, 2000.0, 1004.0);
    // Delegation, not merely success: `assert!(ok.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        ok.value_cloned().unwrap(),
        recovery_temperature_kernel(t_post, 2000.0, 1004.0).unwrap(),
        "recovery_temperature must carry the value its kernel produced"
    );
    let err = recovery_temperature(Temperature::<f64>::new(300.0).unwrap(), 2000.0, 1004.0);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = err.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Zero Kelvin Violation"),
        "expected a Zero Kelvin Violation refusal, got {err}"
    );
}

#[test]
fn test_finite_rate_network_wrappers() {
    let te = ElectronTemperature::<f64>::new(6_000.0).unwrap();
    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = no_dissociative_recombination_rate(te);
    assert_eq!(
        effect.value_cloned().unwrap(),
        no_dissociative_recombination_rate_kernel(te).unwrap(),
        "no_dissociative_recombination_rate must carry the value its kernel produced"
    );
    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = electron_impact_ionization_n_rate(te);
    assert_eq!(
        effect.value_cloned().unwrap(),
        electron_impact_ionization_n_rate_kernel(te).unwrap(),
        "electron_impact_ionization_n_rate must carry the value its kernel produced"
    );
    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = electron_impact_ionization_o_rate(te);
    assert_eq!(
        effect.value_cloned().unwrap(),
        electron_impact_ionization_o_rate_kernel(te).unwrap(),
        "electron_impact_ionization_o_rate must carry the value its kernel produced"
    );

    let t = Temperature::<f64>::new(6_000.0).unwrap();
    assert_eq!(
        no_associative_ionization_rate(t).value_cloned().unwrap(),
        no_associative_ionization_rate_kernel(t).unwrap()
    );
    assert_eq!(
        zeldovich_exchange_rate(t).value_cloned().unwrap(),
        zeldovich_exchange_rate_kernel(t).unwrap()
    );
    let t_vib = Temperature::<f64>::new(3_000.0).unwrap();
    assert_eq!(
        park_controlling_temperature(t, t_vib, 0.7)
            .value_cloned()
            .unwrap(),
        park_controlling_temperature_kernel(t, t_vib, 0.7).unwrap()
    );
    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = n2_dissociation_equilibrium(t);
    assert_eq!(
        effect.value_cloned().unwrap(),
        n2_dissociation_equilibrium_kernel(t).unwrap(),
        "n2_dissociation_equilibrium must carry the value its kernel produced"
    );
    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = o2_dissociation_equilibrium(t);
    assert_eq!(
        effect.value_cloned().unwrap(),
        o2_dissociation_equilibrium_kernel(t).unwrap(),
        "o2_dissociation_equilibrium must carry the value its kernel produced"
    );

    let k = EquilibriumConstant::<f64>::new(1.0e-8).unwrap();
    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = dissociation_equilibrium_fraction(k, 1.0e-6);
    assert_eq!(
        effect.value_cloned().unwrap(),
        dissociation_equilibrium_fraction_kernel(k, 1.0e-6).unwrap(),
        "dissociation_equilibrium_fraction must carry the value its kernel produced"
    );
    assert!(!dissociation_equilibrium_fraction(k, 0.0).is_ok());

    // Delegation, not merely success: `assert!(x.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = finite_rate_ionization_fixed_point(1.0e-10_f64, 0.0, 1.0e12);
    assert_eq!(
        effect.value_cloned().unwrap(),
        finite_rate_ionization_fixed_point_kernel(1.0e-10_f64, 0.0, 1.0e12).unwrap(),
        "finite_rate_ionization_fixed_point must carry the value its kernel produced"
    );
    assert!(!finite_rate_ionization_fixed_point(1.0e-10_f64, 0.0, 0.0).is_ok());
}
