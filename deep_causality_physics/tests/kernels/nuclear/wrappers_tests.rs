/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    AmountOfSubstance, HalfLife, Mass, Time, binding_energy, radioactive_decay,
};

// =============================================================================
// radioactive_decay Wrapper Tests
// =============================================================================

#[test]
fn test_radioactive_decay_wrapper_success() {
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new(100.0).unwrap();
    let time = Time::new(50.0).unwrap();

    let effect = radioactive_decay(&n0, &half_life, &time);
    assert!(effect.is_ok());

    let n = effect.value_cloned().unwrap();
    // Half a half-life: 1000 / sqrt(2).
    assert!((n.value() - 707.106_781_186_547_5).abs() < 1e-10);
}

// =============================================================================
// binding_energy Wrapper Tests
// =============================================================================

#[test]
fn test_radioactive_decay_wrapper_error() {
    // new_unchecked(0.0) bypasses the HalfLife guard so the kernel returns a
    // Singularity error, exercising the wrapper's `Err => from_error` branch.
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new_unchecked(0.0);
    let time = Time::new(50.0).unwrap();

    let effect = radioactive_decay(&n0, &half_life, &time);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Singularity"),
        "expected a Singularity refusal, got {err}"
    );
}

#[test]
fn test_binding_energy_wrapper_success() {
    let mass_defect = Mass::new(1e-27).unwrap();

    let effect = binding_energy(&mass_defect);
    assert!(effect.is_ok());

    let energy = effect.value_cloned().unwrap();
    // c^2 = 8.987551787e16 m^2/s^2.
    assert!((energy.value() - 8.987_551_787e-11_f64).abs() < 1e-19);
}

#[test]
fn test_binding_energy_wrapper_error() {
    let effect = binding_energy(&Mass::<f64>::new(f64::MAX).unwrap());
    let err = effect.error().expect("the call must fail");
    assert!(err.to_string().contains("Numerical Instability"), "{err}");
}
