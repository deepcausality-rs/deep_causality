/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{Efficiency, Entropy, PhysicsErrorEnum};

// =============================================================================
// Entropy Tests
// =============================================================================

#[test]
fn test_entropy_new_valid() {
    let entropy = Entropy::<f64>::new(100.0);
    assert!(entropy.is_ok());
    assert!((entropy.unwrap().value() - 100.0).abs() < 1e-10);
}

#[test]
fn test_entropy_new_negative() {
    // Entropy can be negative in some contexts (relative entropy)
    let entropy = Entropy::<f64>::new(-10.0).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (entropy.value() - (-10.0)).abs() < 1e-10,
        "constructed value = {}",
        entropy.value()
    );
}

#[test]
fn test_entropy_default() {
    let entropy = Entropy::<f64>::default();
    assert!((entropy.value() - 0.0).abs() < 1e-10);
}

#[test]
fn test_entropy_into_f64() {
    let entropy = Entropy::<f64>::new_unchecked(42.0);
    let val: f64 = entropy.into();
    assert!((val - 42.0).abs() < 1e-10);
}

// =============================================================================
// Efficiency Tests
// =============================================================================

#[test]
fn test_efficiency_new_valid() {
    let eff = Efficiency::<f64>::new(0.5);
    assert!(eff.is_ok());
    assert!((eff.unwrap().value() - 0.5).abs() < 1e-10);
}

#[test]
fn test_efficiency_new_zero() {
    let eff = Efficiency::<f64>::new(0.0).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (eff.value() - (0.0)).abs() < 1e-10,
        "constructed value = {}",
        eff.value()
    );
}

#[test]
fn test_efficiency_new_one() {
    let eff = Efficiency::<f64>::new(1.0).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (eff.value() - (1.0)).abs() < 1e-10,
        "constructed value = {}",
        eff.value()
    );
}

#[test]
fn test_efficiency_new_error_negative() {
    let eff = Efficiency::<f64>::new(-0.1);
    assert!(
        matches!(
            eff.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    let err = eff.unwrap_err();
    assert!(matches!(
        &err.0,
        PhysicsErrorEnum::PhysicalInvariantBroken(_)
    ));
}

#[test]
fn test_efficiency_new_error_greater_than_one() {
    let eff = Efficiency::<f64>::new(1.1);
    assert!(
        matches!(
            eff.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_efficiency_into_f64() {
    let eff = Efficiency::<f64>::new(0.75).unwrap();
    let val: f64 = eff.into();
    assert!((val - 0.75).abs() < 1e-10);
}

#[test]
fn test_efficiency_default() {
    // thermodynamics/mod.rs:42-44
    let eff = Efficiency::<f64>::default();
    assert!((eff.value() - 0.0).abs() < 1e-10);
}

#[test]
fn test_entropy_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match Entropy::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("Entropy must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}

#[test]
fn test_efficiency_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            Efficiency::<f64>::new(bad).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken(_)
        ));
    }
}
