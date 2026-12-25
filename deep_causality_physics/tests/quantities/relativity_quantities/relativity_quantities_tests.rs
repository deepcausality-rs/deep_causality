/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_physics::{SpacetimeInterval, SpacetimeVector};

// =============================================================================
// SpacetimeInterval Tests
// =============================================================================

#[test]
fn test_spacetime_interval_new_valid() {
    let interval = SpacetimeInterval::<f64>::new(100.0);
    assert!(interval.is_ok());
    assert!((interval.unwrap().value() - 100.0).abs() < 1e-10);
}

#[test]
fn test_spacetime_interval_new_negative() {
    // Negative intervals are spacelike
    let interval = SpacetimeInterval::<f64>::new(-25.0);
    assert!(interval.is_ok());
    assert!((interval.unwrap().value() - (-25.0)).abs() < 1e-10);
}

#[test]
fn test_spacetime_interval_default() {
    let interval = SpacetimeInterval::<f64>::default();
    assert!((interval.value() - 0.0).abs() < 1e-10);
}

#[test]
fn test_spacetime_interval_into_f64() {
    let interval = SpacetimeInterval::<f64>::new_unchecked(42.0);
    let val: f64 = interval.into();
    assert!((val - 42.0).abs() < 1e-10);
}

// =============================================================================
// SpacetimeVector Tests
// =============================================================================

#[test]
fn test_spacetime_vector_default() {
    let vec = SpacetimeVector::<f64>::default();
    // Default uses 4D Minkowski spacetime (2^4 = 16 multivector components).
    assert_eq!(vec.inner().metric(), Metric::Minkowski(4));
    assert_eq!(vec.inner().data().len(), 16);
    assert!(vec.inner().data().iter().all(|&v| v == 0.0));
}

#[test]
fn test_spacetime_vector_new_and_accessors() {
    let mv = CausalMultiVector::new(
        vec![
            1.0, 2.0, 3.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();
    let sv = SpacetimeVector::new(mv.clone());

    assert_eq!(sv.inner().data(), mv.data());

    let inner = sv.into_inner();
    assert_eq!(inner.data(), mv.data());
}

#[test]
fn test_spacetime_interval_new_rejects_non_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let err = SpacetimeInterval::<f64>::new(bad).unwrap_err();
        assert!(
            err.to_string()
                .contains("Physical Invariant Broken: SpacetimeInterval must be finite"),
            "{err}"
        );
    }
}
