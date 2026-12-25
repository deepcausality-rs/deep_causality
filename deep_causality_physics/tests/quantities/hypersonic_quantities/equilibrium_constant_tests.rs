/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{EquilibriumConstant, PhysicsErrorEnum};

fn refusal(val: f64) -> String {
    match EquilibriumConstant::<f64>::new(val).unwrap_err().0 {
        PhysicsErrorEnum::PhysicalInvariantBroken(msg) => msg,
        other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
    }
}

#[test]
fn test_equilibrium_constant_valid() {
    assert_eq!(EquilibriumConstant::<f64>::new(0.0).unwrap().value(), 0.0);
    assert_eq!(
        EquilibriumConstant::<f64>::new(2.5e9).unwrap().value(),
        2.5e9
    );
}

#[test]
fn test_equilibrium_constant_rejects_out_of_range() {
    assert!(refusal(-0.01).contains("cannot be negative"));
}

#[test]
fn test_equilibrium_constant_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(refusal(bad).contains("must be finite"));
    }
}

#[test]
fn test_equilibrium_constant_unchecked_default_and_conversion() {
    let k = EquilibriumConstant::<f64>::new_unchecked(0.25);
    assert_eq!(k.value(), 0.25);
    assert_eq!(f64::from(k), 0.25);
    assert_eq!(EquilibriumConstant::<f64>::default().value(), 0.0);
    assert!(k < EquilibriumConstant::new_unchecked(0.5));
}
