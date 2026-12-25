/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{BerryCurvature, PhysicsErrorEnum};

#[test]
fn test_berry_curvature() {
    let bc = BerryCurvature::<f64>::new(1.0).unwrap();
    assert_eq!(bc.value(), 1.0);
    let val: f64 = bc.into();
    assert_eq!(val, 1.0);
}

#[test]
fn test_berry_curvature_default() {
    let bc: BerryCurvature<f64> = Default::default();
    assert_eq!(bc.value(), 0.0);
}

#[test]
fn test_berry_curvature_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match BerryCurvature::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("BerryCurvature must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
