/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{IndexOfRefraction, PhysicsErrorEnum};

#[test]
fn test_index_of_refraction_new_valid() {
    // Typical value for water ~ 1.33
    let n = IndexOfRefraction::<f64>::new(1.33);
    assert!(n.is_ok());
    assert!((n.unwrap().value() - 1.33).abs() < 1e-10);
}

#[test]
fn test_index_of_refraction_vacuum() {
    // Vacuum has n = 1.0
    let n = IndexOfRefraction::<f64>::new(1.0);
    assert!(n.is_ok());
    assert!((n.unwrap().value() - 1.0).abs() < 1e-10);
}

#[test]
fn test_index_of_refraction_glass() {
    // Crown glass ~ 1.52
    let n = IndexOfRefraction::<f64>::new(1.52).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (n.value() - (1.52)).abs() < 1e-10,
        "constructed value = {}",
        n.value()
    );
}

#[test]
fn test_index_of_refraction_diamond() {
    // Diamond ~ 2.42
    let n = IndexOfRefraction::<f64>::new(2.42).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (n.value() - (2.42)).abs() < 1e-10,
        "constructed value = {}",
        n.value()
    );
}

#[test]
fn test_index_of_refraction_metamaterial_negative() {
    // Metamaterials can have negative refractive index
    let n = IndexOfRefraction::<f64>::new(-1.0).unwrap();
    // The sign is the whole point of a metamaterial index, so it must survive construction.
    assert!((n.value() + 1.0).abs() < 1e-10, "n = {}", n.value());
}

#[test]
fn test_index_of_refraction_zero_error() {
    // Zero index is invalid (causes division errors)
    let n = IndexOfRefraction::<f64>::new(0.0);
    assert!(
        matches!(
            n.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_index_of_refraction_default() {
    let n = IndexOfRefraction::<f64>::default();
    // Default is 0.0, which is technically invalid per new() but allowed by Default
    assert!((n.value() - 0.0).abs() < 1e-10);
}

#[test]
fn test_index_of_refraction_into_f64() {
    let n = IndexOfRefraction::<f64>::new(1.5).unwrap();
    let val: f64 = n.into();
    assert!((val - 1.5).abs() < 1e-10);
}

#[test]
fn test_index_of_refraction_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match IndexOfRefraction::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("Index of Refraction must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
