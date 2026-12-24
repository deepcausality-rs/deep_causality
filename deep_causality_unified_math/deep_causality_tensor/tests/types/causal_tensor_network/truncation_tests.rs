/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{ConjugateScalar, RealField};
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_tensor::{CausalTensorError, RoundStrategy, Truncation};

fn v<T: FromPrimitive>(x: f64) -> T {
    T::from_f64(x).unwrap()
}

fn check_truncation<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let svals = [v::<T>(4.0), v::<T>(3.0), v::<T>(2.0), v::<T>(1.0)];

    // Pure bond cap keeps exactly the leading `max_bond` values.
    let t = Truncation::by_bond(2).unwrap();
    assert_eq!(t.retained_rank(&svals), 2);
    assert_eq!(t.max_bond(), 2);

    // A bond cap above the count is clamped to the count.
    let t = Truncation::by_bond(10).unwrap();
    assert_eq!(t.retained_rank(&svals), 4);

    // Relative tolerance keeps while σ_i ≥ rel_tol · σ_0 (0.5 · 4 = 2.0).
    let t = Truncation::by_tol(v::<T>(0.5)).unwrap();
    assert_eq!(t.retained_rank(&svals), 3);

    // Absolute floor gate.
    let t = Truncation::new(10, v::<T>(0.0), v::<T>(2.5)).unwrap();
    assert_eq!(t.retained_rank(&svals), 2);

    // Bond cap AND tolerance: the tighter of the two wins.
    let t = Truncation::new(2, v::<T>(0.0), v::<T>(2.5)).unwrap();
    assert_eq!(t.retained_rank(&svals), 2);

    // Getters round-trip.
    let t = Truncation::new(5, v::<T>(0.1), v::<T>(0.01)).unwrap();
    assert_eq!(t.max_bond(), 5);
    assert!(t.rel_tol() == v::<T>(0.1));
    assert!(t.abs_tol() == v::<T>(0.01));

    // At least one value is always retained.
    let zeros = [v::<T>(0.0), v::<T>(0.0)];
    let t = Truncation::new(4, v::<T>(0.1), v::<T>(0.1)).unwrap();
    assert_eq!(t.retained_rank(&zeros), 1);

    // Empty input retains nothing.
    let empty: [T; 0] = [];
    assert_eq!(t.retained_rank(&empty), 0);
}

#[test]
fn test_truncation_f32() {
    check_truncation::<f32>();
}

#[test]
fn test_truncation_f64() {
    check_truncation::<f64>();
}

#[test]
fn test_truncation_float106() {
    check_truncation::<Float106>();
}

#[test]
fn test_truncation_invalid_params() {
    // Zero bond cap is rejected.
    assert!(matches!(
        Truncation::<f64>::by_bond(0),
        Err(CausalTensorError::InvalidParameter(_))
    ));
    assert!(matches!(
        Truncation::<f64>::new(0, 0.0, 0.0),
        Err(CausalTensorError::InvalidParameter(_))
    ));
    // Negative tolerances are rejected.
    assert!(matches!(
        Truncation::<f64>::new(1, -1.0, 0.0),
        Err(CausalTensorError::InvalidParameter(_))
    ));
    assert!(matches!(
        Truncation::<f64>::new(1, 0.0, -1.0),
        Err(CausalTensorError::InvalidParameter(_))
    ));
    assert!(matches!(
        Truncation::<f64>::by_tol(-0.5),
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

/// A singular value equal to a threshold is kept, and the next representable one below is not.
#[test]
fn test_retained_rank_gates_are_inclusive() {
    let svals = [4.0f64, 2.0, 1.0];
    let above = |x: f64| f64::from_bits(x.to_bits() + 1);
    let kept = |rel: f64, abs: f64| {
        Truncation::new(9, rel, abs)
            .expect("valid")
            .retained_rank(&svals)
    };
    assert_eq!(kept(0.5, 0.0), 2);
    assert_eq!(kept(above(0.5), 0.0), 1);
    assert_eq!(kept(0.0, 2.0), 2);
    assert_eq!(kept(0.0, above(2.0)), 1);
    // The tolerances are independent: whichever is stricter decides.
    assert_eq!(kept(0.25, 2.0), 2);
    assert_eq!(kept(0.5, 1.0), 2);
    assert_eq!(kept(0.25, 1.0), 3);
}

/// Without a positive leading value the relative gate does not apply; the cap still does.
#[test]
fn test_retained_rank_of_a_zero_spectrum() {
    let zeros = [0.0f64; 3];
    assert_eq!(
        Truncation::by_tol(0.5)
            .expect("valid")
            .retained_rank(&zeros),
        3
    );
    assert_eq!(
        Truncation::by_bond(2).expect("valid").retained_rank(&zeros),
        2
    );
}

#[test]
fn test_truncation_constructors_and_strategy() {
    let bond = Truncation::<f64>::by_bond(3).expect("valid");
    assert_eq!((bond.rel_tol(), bond.abs_tol()), (0.0, 0.0));
    assert_eq!(bond.strategy(), RoundStrategy::Deterministic);
    let tol = Truncation::by_tol(0.25f64).expect("valid");
    assert_eq!(tol.max_bond(), usize::MAX);
    assert_eq!((tol.rel_tol(), tol.abs_tol()), (0.25, 0.0));

    let r = Truncation::new(3, 0.25f64, 0.5)
        .expect("valid")
        .randomized(6, 11);
    assert_eq!(
        r.strategy(),
        RoundStrategy::Randomized {
            oversample: 6,
            seed: 11
        }
    );
    assert_eq!((r.max_bond(), r.rel_tol(), r.abs_tol()), (3, 0.25, 0.5));
}
