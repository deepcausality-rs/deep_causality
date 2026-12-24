/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_multivector::{Metric, MultiVector, PGA3DMultiVector};

#[test]
fn test_pga3d_new_point() {
    // Point (x, y, z) -> x*e032 + y*e013 + z*e021 + e123
    let p = PGA3DMultiVector::new_point(1.0, 2.0, 3.0);

    // Check metric
    assert_eq!(p.metric(), Metric::PGA(4));

    // Check coefficients
    // e123 (14) -> 1.0
    assert_eq!(p.data()[14], 1.0);
    // e032 (13) -> -1.0
    assert_eq!(p.data()[13], -1.0);
    // e013 (11) -> 2.0
    assert_eq!(p.data()[11], 2.0);
    // e021 (7) -> -3.0
    assert_eq!(p.data()[7], -3.0);
    assert_eq!(p.data().iter().filter(|c| **c != 0.0).count(), 4);
}

#[test]
fn test_pga3d_translator() {
    // Translator T = 1 - 0.5(x*e01 + y*e02 + z*e03)
    let t = PGA3DMultiVector::translator(2.0, 4.0, 6.0);

    // Scalar (0) -> 1.0
    assert_eq!(t.data()[0], 1.0);

    // e01 (3) -> -0.5 * 2.0 = -1.0
    assert_eq!(t.data()[3], -1.0);

    // e02 (5) -> -0.5 * 4.0 = -2.0
    assert_eq!(t.data()[5], -2.0);

    // e03 (9) -> -0.5 * 6.0 = -3.0
    assert_eq!(t.data()[9], -3.0);
    assert_eq!(t.data().iter().filter(|c| **c != 0.0).count(), 4);
    assert_eq!(t.metric(), Metric::PGA(4));
}

/// The motor action `M X ~M`.
fn sandwich(motor: &PGA3DMultiVector, x: &PGA3DMultiVector) -> PGA3DMultiVector {
    motor
        .geometric_product(x)
        .geometric_product(&motor.reversion())
}

/// The rotor `cos(a/2) - sin(a/2) e12`: a turn by `a` about the z axis, from x towards y.
fn rotor_z(angle: f64) -> PGA3DMultiVector {
    let (sin, cos) = (angle / 2.0).sin_cos();
    let mut data = vec![0.0; 16];
    data[0] = cos;
    data[6] = -sin; // e12 = 0b0110
    PGA3DMultiVector::new(data, Metric::PGA(4)).unwrap()
}

fn assert_close(got: &PGA3DMultiVector, want: &PGA3DMultiVector) {
    for (index, (g, w)) in got.data().iter().zip(want.data()).enumerate() {
        assert!((g - w).abs() < 1e-14, "blade {index}: {g} against {w}");
    }
}

/// `T P ~T` is the point moved by the vector the translator was built from.
#[test]
fn test_translator_moves_a_point_by_its_vector() {
    let t = PGA3DMultiVector::translator(2.0, -4.0, 6.0);
    let p = PGA3DMultiVector::new_point(1.0, 2.0, 3.0);
    // Halves of small integers: the arithmetic is exact.
    assert_eq!(
        sandwich(&t, &p),
        PGA3DMultiVector::new_point(3.0, -2.0, 9.0)
    );
}

/// Translators commute, compose by adding their vectors, and are inverted by reversion.
#[test]
fn test_translators_form_the_translation_group() {
    let a = PGA3DMultiVector::translator(2.0, -4.0, 6.0);
    let b = PGA3DMultiVector::translator(1.0, 3.0, -5.0);
    let sum = PGA3DMultiVector::translator(3.0, -1.0, 1.0);
    assert_eq!(a.geometric_product(&b), sum);
    assert_eq!(b.geometric_product(&a), sum);

    let one = PGA3DMultiVector::scalar(1.0, Metric::PGA(4));
    assert_eq!(a.geometric_product(&a.reversion()), one);
    assert_eq!(a.inverse().unwrap(), a.reversion());
}

/// A translator and a rotor compose in the order of the product: `T R` rotates first and `R T`
/// translates first.
#[test]
fn test_translator_and_rotor_compose_as_rigid_motions() {
    let r = rotor_z(std::f64::consts::FRAC_PI_2);
    let t = PGA3DMultiVector::translator(10.0, 0.0, 5.0);
    let p = PGA3DMultiVector::new_point(1.0, 2.0, 3.0);

    // A quarter turn maps (x, y, z) to (-y, x, z).
    assert_close(
        &sandwich(&r, &p),
        &PGA3DMultiVector::new_point(-2.0, 1.0, 3.0),
    );
    assert_close(
        &sandwich(&t.geometric_product(&r), &p),
        &PGA3DMultiVector::new_point(8.0, 1.0, 8.0),
    );
    assert_close(
        &sandwich(&r.geometric_product(&t), &p),
        &PGA3DMultiVector::new_point(-2.0, 11.0, 8.0),
    );
}
