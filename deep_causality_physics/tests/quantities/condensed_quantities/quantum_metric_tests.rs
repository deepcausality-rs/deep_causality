/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{PhysicsErrorEnum, QuantumMetric};

#[test]
fn test_quantum_metric() {
    let qm = QuantumMetric::<f64>::new(-0.5).unwrap();
    assert_eq!(qm.value(), -0.5);
    let val: f64 = qm.into();
    assert_eq!(val, -0.5);
}

#[test]
fn test_quantum_metric_default() {
    let qm: QuantumMetric<f64> = Default::default();
    assert_eq!(qm.value(), 0.0);
}

#[test]
fn test_quantum_metric_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match QuantumMetric::<f64>::new(bad).unwrap_err().0 {
            PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("QuantumMetric must be finite"), "{msg}")
            }
            other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
        }
    }
}
