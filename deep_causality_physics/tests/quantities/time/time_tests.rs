/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{PhysicsErrorEnum, Time};

// =============================================================================
// Time Constructor Tests
// =============================================================================

#[test]
fn test_time_new_valid() {
    let t = Time::<f64>::new(60.0);
    assert!(t.is_ok());
    assert!((t.unwrap().value() - 60.0).abs() < 1e-10);
}

#[test]
fn test_time_new_zero() {
    let t = Time::<f64>::new(0.0);
    assert!(t.is_ok());
    assert!((t.unwrap().value() - 0.0).abs() < 1e-10);
}

#[test]
fn test_time_new_negative_error() {
    let t = Time::<f64>::new(-1.0);
    assert!(
        matches!(
            t.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_time_new_unchecked() {
    let t = Time::<f64>::new_unchecked(100.0);
    assert!((t.value() - 100.0).abs() < 1e-10);
}

#[test]
fn test_time_default() {
    let t = Time::<f64>::default();
    assert!((t.value() - 0.0).abs() < 1e-10);
}

// =============================================================================
// Time Conversion Tests
// =============================================================================

#[test]
fn test_time_from_minutes() {
    // 1 minute = 60 seconds
    let t = Time::<f64>::from_minutes(1.0).unwrap();
    assert!((t.value() - 60.0).abs() < 1e-10);
}

#[test]
fn test_time_from_hours() {
    // 1 hour = 3600 seconds
    let t = Time::<f64>::from_hours(1.0).unwrap();
    assert!((t.value() - 3600.0).abs() < 1e-10);
}

#[test]
fn test_time_from_days() {
    // 1 day = 86400 seconds
    let t = Time::<f64>::from_days(1.0).unwrap();
    assert!((t.value() - 86400.0).abs() < 1e-10);
}

#[test]
fn test_time_from_years() {
    // 1 Julian year = 365.25 days = 31,557,600 seconds
    let t = Time::<f64>::from_years(1.0).unwrap();
    assert!((t.value() - 31_557_600.0).abs() < 1e-3);
}

#[test]
fn test_time_as_minutes_roundtrip() {
    let t = Time::<f64>::from_minutes(5.0).unwrap();
    assert!((t.as_minutes() - 5.0).abs() < 1e-10);
}

#[test]
fn test_time_as_hours_roundtrip() {
    let t = Time::<f64>::from_hours(2.0).unwrap();
    assert!((t.as_hours() - 2.0).abs() < 1e-10);
}

#[test]
fn test_time_as_days_roundtrip() {
    let t = Time::<f64>::from_days(7.0).unwrap();
    assert!((t.as_days() - 7.0).abs() < 1e-10);
}

#[test]
fn test_time_as_years_roundtrip() {
    let t = Time::<f64>::from_years(1.5).unwrap();
    assert!((t.as_years() - 1.5).abs() < 1e-10);
}

#[test]
fn test_time_into_f64() {
    let t = Time::<f64>::new(123.0).unwrap();
    let val: f64 = t.into();
    assert!((val - 123.0).abs() < 1e-10);
}

// NOTE on si_primitives/mod.rs:353-354 and 360-361 — the `ok_or_else` closure
// bodies for `R::from_f64(86400.0)` / `R::from_f64(31_557_600.0)` in
// `Time::from_days` and `Time::from_years`. `from_f64` is infallible for f64,
// so these conversions never return `None` and the defensive error closures are
// unreachable for the f64 monomorphisation. The success paths are covered by
// the unit-conversion tests above.

#[test]
fn test_time_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match Time::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("Time must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}

#[test]
fn test_conversions_apply_the_constructor_checks() {
    type Conversion = fn(f64) -> Result<Time<f64>, deep_causality_physics::PhysicsError>;
    let from: [Conversion; 4] = [
        Time::from_minutes,
        Time::from_hours,
        Time::from_days,
        Time::from_years,
    ];
    for convert in from {
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                convert(bad).unwrap_err().0,
                PhysicsErrorEnum::PhysicalInvariantBroken(_)
            ));
        }
    }
}
