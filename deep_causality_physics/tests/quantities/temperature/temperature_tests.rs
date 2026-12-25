/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{PhysicsErrorEnum, Temperature};

#[test]
fn test_temperature_new_valid() {
    let t = Temperature::<f64>::new(300.0);
    assert!(t.is_ok());
    assert!((t.unwrap().value() - 300.0).abs() < 1e-10);
}

#[test]
fn test_temperature_new_zero_kelvin() {
    let t = Temperature::<f64>::new(0.0).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (t.value() - (0.0)).abs() < 1e-10,
        "constructed value = {}",
        t.value()
    );
}

#[test]
fn test_temperature_new_negative_error() {
    let t = Temperature::<f64>::new(-1.0);
    assert!(
        matches!(
            t.as_ref().unwrap_err().0,
            PhysicsErrorEnum::ZeroKelvinViolation
        ),
        "expected a ZeroKelvinViolation refusal"
    );
}

#[test]
fn test_temperature_from_celsius() {
    // 0°C = 273.15K
    let t = Temperature::<f64>::from_celsius(0.0).unwrap();
    assert!((t.value() - 273.15).abs() < 1e-10);
}

#[test]
fn test_temperature_from_celsius_boiling() {
    // 100°C = 373.15K
    let t = Temperature::<f64>::from_celsius(100.0).unwrap();
    assert!((t.value() - 373.15).abs() < 1e-10);
}

#[test]
fn test_temperature_from_fahrenheit() {
    // 32°F = 0°C = 273.15K
    let t = Temperature::<f64>::from_fahrenheit(32.0).unwrap();
    assert!((t.value() - 273.15).abs() < 1e-10);
}

#[test]
fn test_temperature_from_fahrenheit_boiling() {
    // 212°F = 100°C = 373.15K
    let t = Temperature::<f64>::from_fahrenheit(212.0).unwrap();
    assert!((t.value() - 373.15).abs() < 1e-10);
}

#[test]
fn test_temperature_as_celsius() {
    let t = Temperature::<f64>::new(273.15).unwrap();
    assert!((t.as_celsius() - 0.0).abs() < 1e-10);
}

#[test]
fn test_temperature_as_fahrenheit() {
    let t = Temperature::<f64>::new(273.15).unwrap();
    assert!((t.as_fahrenheit() - 32.0).abs() < 1e-10);
}

#[test]
fn test_temperature_into_f64() {
    let t = Temperature::<f64>::new_unchecked(300.0);
    let val: f64 = t.into();
    assert!((val - 300.0).abs() < 1e-10);
}

#[test]
fn test_temperature_default() {
    // si_primitives/mod.rs:248-250
    let t = Temperature::<f64>::default();
    assert!((t.value() - 0.0).abs() < 1e-10);
}

// NOTE on si_primitives/mod.rs:274-275 — the `ok_or_else` closure body for
// `R::from_f64(ZERO_CELSIUS_IN_KELVIN)` in `Temperature::from_celsius`, and the
// same closures in `from_fahrenheit`. `from_f64` is infallible for f64,
// so the conversion never returns `None` and this defensive error closure can
// never run for the f64 monomorphisation. The success path of `from_celsius`
// is covered by the conversion tests above.

#[test]
fn test_temperature_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match Temperature::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("Temperature must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}

#[test]
fn test_absolute_zero_converts_from_both_scales() {
    // 0 K = -273.15 °C = -459.67 °F, all three exact by definition.
    assert_eq!(
        Temperature::<f64>::from_celsius(-273.15).unwrap().value(),
        0.0
    );
    assert_eq!(
        Temperature::<f64>::from_fahrenheit(-459.67)
            .unwrap()
            .value(),
        0.0
    );
    assert_eq!(
        Temperature::<f32>::from_celsius(-273.15).unwrap().value(),
        0.0
    );
    assert_eq!(
        Temperature::<f32>::from_fahrenheit(-459.67)
            .unwrap()
            .value(),
        0.0
    );
}

#[test]
fn test_conversions_refuse_values_below_absolute_zero_and_non_finite() {
    let zero_kelvin = |r: Result<Temperature<f64>, deep_causality_physics::PhysicsError>| {
        matches!(r.unwrap_err().0, PhysicsErrorEnum::ZeroKelvinViolation)
    };
    assert!(zero_kelvin(Temperature::from_celsius(-273.16)));
    assert!(zero_kelvin(Temperature::from_fahrenheit(-459.68)));
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(matches!(
            Temperature::<f64>::from_celsius(bad).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken(_)
        ));
        assert!(matches!(
            Temperature::<f64>::from_fahrenheit(bad).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken(_)
        ));
    }
}

#[test]
fn test_celsius_and_fahrenheit_scales_cross_at_minus_forty() {
    let c = Temperature::<f64>::from_celsius(-40.0).unwrap();
    let f = Temperature::<f64>::from_fahrenheit(-40.0).unwrap();
    assert!((c.value() - 233.15).abs() < 1e-12);
    assert!((f.value() - 233.15).abs() < 1e-12);
    assert!((c.as_celsius() + 40.0).abs() < 1e-12);
    assert!((c.as_fahrenheit() + 40.0).abs() < 1e-12);
    // 1000 K = 726.85 °C = 1340.33 °F.
    let hot = Temperature::<f64>::new(1000.0).unwrap();
    assert!((hot.as_celsius() - 726.85).abs() < 1e-12);
    assert!((hot.as_fahrenheit() - 1340.33).abs() < 1e-12);
}
