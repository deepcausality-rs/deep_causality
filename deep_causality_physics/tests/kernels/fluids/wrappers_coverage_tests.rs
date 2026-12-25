/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Coverage tests for reachable error arms in `kernels::fluids::wrappers`.

use deep_causality_physics::{
    Density, Length, Pressure, Speed, dynamic_pressure, hydrostatic_pressure,
};

// =============================================================================
// hydrostatic_pressure error arm
// =============================================================================

#[test]
fn test_hydrostatic_pressure_wrapper_error_path() {
    // ρ·g·h overflows to +∞ (both ρ and h finite but enormous), so the total
    // pressure is non-finite and `Pressure::new` rejects it; the wrapper
    // forwards the error effect.
    let p0 = Pressure::<f64>::new(0.0).unwrap();
    let density = Density::<f64>::new(1.0e200).unwrap();
    let depth = Length::<f64>::new(1.0e200).unwrap();

    let effect = hydrostatic_pressure(&p0, &density, &depth);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Physical Invariant Broken"),
        "expected a Physical Invariant Broken refusal, got {err}"
    );
}

// =============================================================================
// dynamic_pressure error arm
// =============================================================================

#[test]
fn test_dynamic_pressure_wrapper_error_path() {
    // q = 0.5·ρ·u² overflows to +∞ for a huge (but finite) speed, so
    // `Pressure::new` rejects the non-finite result and the wrapper forwards
    // the error effect.
    let rho = Density::<f64>::new(1.0e200).unwrap();
    let u = Speed::<f64>::new(1.0e200).unwrap();

    let effect = dynamic_pressure(&rho, &u);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Physical Invariant Broken"),
        "expected a Physical Invariant Broken refusal, got {err}"
    );
}
