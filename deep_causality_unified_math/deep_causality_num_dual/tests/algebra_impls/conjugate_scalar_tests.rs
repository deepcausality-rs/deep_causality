/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::ConjugateScalar;
use deep_causality_num_dual::Dual;

fn assert_conjugate_scalar<T: ConjugateScalar>() {}

#[test]
fn test_dual_is_conjugate_scalar() {
    assert_conjugate_scalar::<Dual<f64>>();
}

#[test]
fn test_dual_modulus_threads_derivative() {
    // Dual conjugation is the identity; the modulus carries the derivative (its `Real` is `Dual`),
    // which is exactly what lets singular values differentiate.
    let d = Dual::new(2.0f64, 1.0); // value 2, derivative seed 1
    assert_eq!(ConjugateScalar::conjugate(&d), d);
    let m = d.modulus_squared(); // (2 + ε)² = 4 + 4ε
    assert_eq!(m.value(), 4.0);
    assert_eq!(m.derivative(), 4.0);
    assert_eq!(<Dual<f64> as ConjugateScalar>::from_real(d), d);
}

/// `Dual` is its own real type: the modulus is `|x|` with slope `sign(x)`, and the real part keeps
/// the derivative.
#[test]
fn test_dual_modulus_and_real_part() {
    for (d, modulus, squared) in [
        (
            Dual::new(3.0_f64, 2.0),
            Dual::new(3.0, 2.0),
            Dual::new(9.0, 12.0),
        ),
        (
            Dual::new(-3.0, 2.0),
            Dual::new(3.0, -2.0),
            Dual::new(9.0, -12.0),
        ),
        (
            Dual::new(-3.0, -5.0),
            Dual::new(3.0, 5.0),
            Dual::new(9.0, 30.0),
        ),
    ] {
        assert_eq!(d.modulus(), modulus);
        assert_eq!(d.modulus_squared(), squared);
        assert_eq!(d.modulus() * d.modulus(), d.modulus_squared());
        assert_eq!(d.real_part(), d);
    }
}

/// The modulus is finite wherever its argument is, including where the square overflows.
#[test]
fn test_dual_modulus_does_not_form_the_square() {
    let d = Dual::new(-1e200_f64, 2.0);
    assert_eq!(d.modulus(), Dual::new(1e200, -2.0));
    assert!(d.modulus_squared().value().is_infinite());
}
