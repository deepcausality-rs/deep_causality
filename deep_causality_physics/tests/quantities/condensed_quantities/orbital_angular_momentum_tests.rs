/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{OrbitalAngularMomentum, PhysicsErrorEnum};

#[test]
fn test_orbital_angular_momentum() {
    let oam = OrbitalAngularMomentum::<f64>::new(-3.0).unwrap();
    assert_eq!(oam.value(), -3.0);
    let val: f64 = oam.into();
    assert_eq!(val, -3.0);
}

#[test]
fn test_orbital_angular_momentum_default() {
    let oam: OrbitalAngularMomentum<f64> = Default::default();
    assert_eq!(oam.value(), 0.0);
}

#[test]
fn test_orbital_angular_momentum_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match OrbitalAngularMomentum::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(
                    msg.contains("OrbitalAngularMomentum must be finite"),
                    "{msg}"
                )
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
