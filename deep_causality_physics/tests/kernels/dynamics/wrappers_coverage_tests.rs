/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Coverage tests for error branches in `kernels::dynamics::wrappers`.

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_physics::{
    Frequency, Mass, MomentOfInertia, kinetic_energy, rotational_kinetic_energy,
};

// =============================================================================
// kinetic_energy wrapper kernel-error branch (wrappers.rs:55)
// =============================================================================

#[test]
fn test_kinetic_energy_wrapper_kernel_error_path() {
    // A non-finite velocity component drives `kinetic_energy_kernel` into its
    // `!v_sq.is_finite()` error, which the wrapper forwards as an error effect
    // (wrappers.rs:55, the `Err(e) =>` arm of the inner kernel match).
    let mass = Mass::<f64>::new(2.0).unwrap();
    let velocity = CausalMultiVector::new(
        vec![0.0, f64::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();

    let effect = kinetic_energy(&mass, &velocity);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Numerical Instability"),
        "expected a Numerical Instability refusal, got {err}"
    );
}

#[test]
fn test_rotational_kinetic_energy_wrapper_kernel_error_path() {
    // ω² overflows, and the wrapper forwards the kernel's refusal.
    let inertia = MomentOfInertia::<f64>::new(1.0).unwrap();
    let omega = Frequency::<f64>::new(1e200).unwrap();
    let effect = rotational_kinetic_energy(&inertia, &omega);
    let err = effect.error().expect("the call must fail");
    assert!(err.to_string().contains("Numerical Instability"), "{err}");
}

// `Energy::new` accepts every value, so the `Err` arms around it in both wrappers are unreachable.
