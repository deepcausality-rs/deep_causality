/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{DissociationFraction, PhysicsErrorEnum};

fn refusal(val: f64) -> String {
    match DissociationFraction::<f64>::new(val).unwrap_err().0 {
        PhysicsErrorEnum::NormalizationError(msg) => msg,
        other => panic!("expected NormalizationError, got {other:?}"),
    }
}

#[test]
fn test_dissociation_fraction_valid() {
    assert_eq!(DissociationFraction::<f64>::new(0.0).unwrap().value(), 0.0);
    assert_eq!(DissociationFraction::<f64>::new(0.4).unwrap().value(), 0.4);
    assert_eq!(DissociationFraction::<f64>::new(1.0).unwrap().value(), 1.0);
}

#[test]
fn test_dissociation_fraction_rejects_out_of_range() {
    assert!(refusal(-0.01).contains("[0, 1]"));
    assert!(refusal(1.01).contains("[0, 1]"));
}

#[test]
fn test_dissociation_fraction_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(refusal(bad).contains("must be finite"));
    }
}

#[test]
fn test_dissociation_fraction_unchecked_default_and_conversion() {
    let k = DissociationFraction::<f64>::new_unchecked(0.25);
    assert_eq!(k.value(), 0.25);
    assert_eq!(f64::from(k), 0.25);
    assert_eq!(DissociationFraction::<f64>::default().value(), 0.0);
    assert!(k < DissociationFraction::new_unchecked(0.5));
}
