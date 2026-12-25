/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{FocalLength, PhysicsErrorEnum};

#[test]
fn test_focal_length() {
    let f = FocalLength::<f64>::new(-0.5).unwrap();
    assert_eq!(f.value(), -0.5);
}

#[test]
fn test_focal_length_default() {
    let f: FocalLength<f64> = Default::default();
    assert_eq!(f.value(), 0.0);
}

#[test]
fn test_focal_length_into_f64() {
    let v: f64 = FocalLength::<f64>::new(-0.5).unwrap().into();
    assert!((v - (-0.5)).abs() < 1e-10);
}

#[test]
fn test_focal_length_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match FocalLength::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("FocalLength must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
