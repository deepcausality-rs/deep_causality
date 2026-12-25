/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{Activity, PhysicsErrorEnum};

#[test]
fn test_activity_new_valid() {
    let activity = Activity::<f64>::new(3.7e10).unwrap(); // 1 Curie in Becquerels
    assert!(
        (activity.value() - 3.7e10).abs() < 1.0,
        "one curie is 3.7e10 Bq, got {}",
        activity.value()
    );
}

#[test]
fn test_activity_new_negative_error() {
    let activity = Activity::<f64>::new(-1.0);
    assert!(
        matches!(
            activity.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_activity_new_unchecked() {
    let activity = Activity::<f64>::new_unchecked(1e6);
    assert!((activity.value() - 1e6).abs() < 1.0);
}

#[test]
fn test_activity_from_f64() {
    let activity = Activity::<f64>::new(500.0).unwrap();
    let val: f64 = activity.into();
    assert!((val - 500.0).abs() < 1e-10);
}

#[test]
fn test_activity_default() {
    let a: Activity<f64> = Activity::default();
    assert_eq!(a.value(), 0.0);
}

#[test]
fn test_activity_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match Activity::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("Activity must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
