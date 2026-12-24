/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_uncertain::{SampleSession, Uncertain};

#[test]
fn test_uncertain_f64_greater_than() {
    let u = Uncertain::<f64>::point(10.0);
    assert!(u.greater_than(5.0).sample_from_entropy().unwrap());
    assert!(!u.greater_than(10.0).sample_from_entropy().unwrap());
    assert!(!u.greater_than(15.0).sample_from_entropy().unwrap());
}

#[test]
fn test_uncertain_f64_less_than() {
    let u = Uncertain::<f64>::point(10.0);
    assert!(u.less_than(15.0).sample_from_entropy().unwrap());
    assert!(!u.less_than(10.0).sample_from_entropy().unwrap());
    assert!(!u.less_than(5.0).sample_from_entropy().unwrap());
}

#[test]
fn test_uncertain_f64_equals() {
    let u = Uncertain::<f64>::point(10.0);
    assert!(u.equals(10.0).sample_from_entropy().unwrap());
    assert!(!u.equals(10.1).sample_from_entropy().unwrap());
}

#[test]
fn test_uncertain_f64_gt_uncertain() {
    let u1 = Uncertain::<f64>::point(10.0);
    let u2 = Uncertain::<f64>::point(5.0);
    let u3 = Uncertain::<f64>::point(10.0);

    assert!(u1.gt_uncertain(&u2).sample_from_entropy().unwrap());
    assert!(!u1.gt_uncertain(&u3).sample_from_entropy().unwrap());
    assert!(!u2.gt_uncertain(&u1).sample_from_entropy().unwrap());
}

#[test]
fn test_uncertain_f64_lt_uncertain() {
    let u1 = Uncertain::<f64>::point(5.0);
    let u2 = Uncertain::<f64>::point(10.0);
    let u3 = Uncertain::<f64>::point(5.0);

    assert!(u1.lt_uncertain(&u2).sample_from_entropy().unwrap());
    assert!(!u1.lt_uncertain(&u3).sample_from_entropy().unwrap());
    assert!(!u2.lt_uncertain(&u1).sample_from_entropy().unwrap());
}

#[test]
fn test_uncertain_f64_eq_uncertain() {
    let u1 = Uncertain::<f64>::point(10.0);
    let u2 = Uncertain::<f64>::point(10.0);
    let u3 = Uncertain::<f64>::point(5.0);

    assert!(u1.eq_uncertain(&u2).sample_from_entropy().unwrap());
    assert!(!u1.eq_uncertain(&u3).sample_from_entropy().unwrap());
}

#[test]
fn test_uncertain_f64_approx_eq() {
    let u = Uncertain::<f64>::point(10.0);
    let tolerance = 0.1;

    assert!(u.approx_eq(10.05, tolerance).sample_from_entropy().unwrap()); // Within tolerance
    assert!(u.approx_eq(9.95, tolerance).sample_from_entropy().unwrap()); // Within tolerance
    assert!(!u.approx_eq(10.2, tolerance).sample_from_entropy().unwrap()); // Outside tolerance
    assert!(!u.approx_eq(9.8, tolerance).sample_from_entropy().unwrap()); // Outside tolerance
}

#[test]
fn test_uncertain_f64_within_range() {
    let u = Uncertain::<f64>::point(10.0);

    assert!(u.within_range(5.0, 15.0).sample_from_entropy().unwrap());
    assert!(u.within_range(10.0, 10.0).sample_from_entropy().unwrap());
    assert!(!u.within_range(1.0, 5.0).sample_from_entropy().unwrap());
    assert!(!u.within_range(15.0, 20.0).sample_from_entropy().unwrap());
}

/// Two quantities are compared draw by draw: for independent normals
/// `P(x > y) = Φ((μx − μy)/√(σx² + σy²))`, and for one leaf against itself the answer is certain.
#[test]
fn test_uncertain_f64_comparison_of_two_quantities() {
    const N: usize = 20_000;
    let session = SampleSession::seeded(0x5EED_2026);
    let x = Uncertain::<f64>::normal(8.0, 3.0);
    let y = Uncertain::<f64>::normal(3.0, 4.0);

    // (8 − 3)/5 = 1 and Φ(1) = 0.841345.
    let standard_error = (0.841_345_f64 * 0.158_655 / N as f64).sqrt();
    let above = x
        .gt_uncertain(&y)
        .estimate_probability(&session, N)
        .unwrap();
    let below = x
        .lt_uncertain(&y)
        .estimate_probability(&session, N)
        .unwrap();
    assert!((above - 0.841_345).abs() <= 5.0 * standard_error, "{above}");
    assert!((below - 0.158_655).abs() <= 5.0 * standard_error, "{below}");

    let shifted = x.clone() + Uncertain::point(1.0);
    for index in 0..64 {
        assert!(shifted.gt_uncertain(&x).sample_at(&session, index).unwrap());
        assert!(!shifted.lt_uncertain(&x).sample_at(&session, index).unwrap());
        assert!(x.eq_uncertain(&x).sample_at(&session, index).unwrap());
    }
}
