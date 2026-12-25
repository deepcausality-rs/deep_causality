/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{Energy, PhysicsErrorEnum};

#[test]
fn test_energy_new_valid() {
    let e = Energy::<f64>::new(100.0);
    assert!(e.is_ok());
    assert!((e.unwrap().value() - 100.0).abs() < 1e-10);
}

#[test]
fn test_energy_new_negative() {
    // Energy can be negative (potential wells)
    let e = Energy::<f64>::new(-50.0).unwrap();
    // `is_ok()` alone admitted any carried value, including a constant.
    assert!(
        (e.value() - (-50.0)).abs() < 1e-10,
        "constructed value = {}",
        e.value()
    );
}

#[test]
fn test_energy_from_electron_volts() {
    let e = Energy::<f64>::from_electron_volts(1.0).unwrap();
    // 1 eV = 1.602e-19 J
    assert!((e.value() - 1.602_176_634e-19).abs() < 1e-28);
}

#[test]
fn test_energy_from_calories() {
    let e = Energy::<f64>::from_calories(1.0).unwrap();
    // 1 cal = 4.184 J
    assert!((e.value() - 4.184).abs() < 1e-10);
}

#[test]
fn test_energy_from_kilowatt_hours() {
    let e = Energy::<f64>::from_kilowatt_hours(1.0).unwrap();
    // 1 kWh = 3.6e6 J
    assert!((e.value() - 3.6e6).abs() < 1e-3);
}

#[test]
fn test_energy_as_electron_volts_roundtrip() {
    let e = Energy::<f64>::from_electron_volts(1000.0).unwrap();
    let ev = e.as_electron_volts();
    assert!((ev - 1000.0).abs() < 1e-6);
}

#[test]
fn test_energy_as_calories_roundtrip() {
    let e = Energy::<f64>::from_calories(100.0).unwrap();
    let cal = e.as_calories();
    assert!((cal - 100.0).abs() < 1e-10);
}

#[test]
fn test_energy_as_kilowatt_hours_roundtrip() {
    let e = Energy::<f64>::from_kilowatt_hours(2.0).unwrap();
    let kwh = e.as_kilowatt_hours();
    assert!((kwh - 2.0).abs() < 1e-10);
}

#[test]
fn test_energy_into_f64() {
    let e = Energy::<f64>::new_unchecked(42.0);
    let val: f64 = e.into();
    assert!((val - 42.0).abs() < 1e-10);
}

#[test]
fn test_energy_default() {
    // si_primitives/mod.rs:401-403
    let e = Energy::<f64>::default();
    assert!((e.value() - 0.0).abs() < 1e-10);
}

// NOTE on si_primitives/mod.rs:423-424, 430-431, 437-438 — the `ok_or_else`
// closure bodies for `R::from_f64(JOULES_PER_EV / JOULES_PER_CALORIE /
// JOULES_PER_KWH)` in `Energy::from_electron_volts`, `from_calories`, and
// `from_kilowatt_hours`. `from_f64` is infallible for f64, so these conversions
// never return `None` and the defensive error closures are unreachable for the
// f64 monomorphisation. The success paths are covered by the conversion tests
// above.

#[test]
fn test_energy_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match Energy::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("Energy must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}

#[test]
fn test_conversions_apply_the_constructor_checks() {
    type Conversion = fn(f64) -> Result<Energy<f64>, deep_causality_physics::PhysicsError>;
    let from: [Conversion; 3] = [
        Energy::from_electron_volts,
        Energy::from_calories,
        Energy::from_kilowatt_hours,
    ];
    for convert in from {
        for bad in [f64::NAN, f64::INFINITY] {
            assert!(matches!(
                convert(bad).unwrap_err().0,
                PhysicsErrorEnum::PhysicalInvariantBroken(_)
            ));
        }
    }
}
