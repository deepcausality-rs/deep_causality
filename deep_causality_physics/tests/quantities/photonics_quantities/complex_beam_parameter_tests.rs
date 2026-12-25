/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Complex;
use deep_causality_physics::{ComplexBeamParameter, PhysicsErrorEnum};

#[test]
fn test_complex_beam_parameter() {
    let q = ComplexBeamParameter::<f64>::new(Complex::new(1.0, 2.0)).unwrap();
    assert_eq!(q.value(), Complex::new(1.0, 2.0));

    // Im(q) must be positive
    let err = ComplexBeamParameter::<f64>::new(Complex::new(1.0, -1.0));
    assert!(
        matches!(
            err.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_complex_beam_parameter_new_unchecked() {
    let q = ComplexBeamParameter::<f64>::new_unchecked(Complex::new(1.0, 2.0));
    assert_eq!(q.value(), Complex::new(1.0, 2.0));
}

#[test]
fn test_complex_beam_parameter_default() {
    let q: ComplexBeamParameter<f64> = Default::default();
    assert_eq!(q.value(), Complex::new(0.0, 0.0));
}

#[test]
fn test_complex_beam_parameter_rejects_non_finite_parts_and_zero_rayleigh_range() {
    let cases = [
        (f64::NAN, 1.0, "must be finite"),
        (f64::INFINITY, 1.0, "must be finite"),
        (0.0, f64::NAN, "must be finite"),
        (0.0, f64::INFINITY, "must be finite"),
        (1.0, 0.0, "must be positive"),
    ];
    for (re, im, expected) in cases {
        match ComplexBeamParameter::<f64>::new(Complex::new(re, im))
            .unwrap_err()
            .0
        {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains(expected), "q = {re} + {im}i: {msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
