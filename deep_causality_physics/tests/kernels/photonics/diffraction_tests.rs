/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    Length, PhysicsErrorEnum, RayAngle, Wavelength, grating_equation_kernel,
    single_slit_irradiance_kernel,
};
use std::f64::consts::PI;

#[test]
fn test_single_slit() {
    let i0 = 1.0;
    let a = Length::<f64>::new(1.0).unwrap();
    let lambda = Wavelength::<f64>::new(1.0).unwrap();

    // Theta = 0 -> beta = 0 -> sinc(0)=1 -> I=I0
    let theta0 = RayAngle::<f64>::new(0.0).unwrap();
    let res0 = single_slit_irradiance_kernel(i0, a, theta0, lambda);
    assert!((res0.unwrap() - 1.0).abs() < 1e-10);

    // First min: a sin theta = lambda -> sin theta = 1 -> theta = pi/2
    let theta_min = RayAngle::<f64>::new(PI / 2.0).unwrap();
    let res_min = single_slit_irradiance_kernel(i0, a, theta_min, lambda);
    assert!(res_min.unwrap().abs() < 1e-10);
}

#[test]
fn test_grating() {
    // d sin theta = m lambda
    let d = Length::<f64>::new(2.0).unwrap();
    let m = 1;
    let lambda = Wavelength::<f64>::new(1.0).unwrap();
    let inc = RayAngle::<f64>::new(0.0).unwrap();

    let res = grating_equation_kernel(d, m, inc, lambda);
    assert!(res.is_ok());
    let angle = res.unwrap();

    // sin theta = 1/2 = 0.5 -> theta = 30 deg = pi/6
    assert!((angle.value() - PI / 6.0).abs() < 1e-10);
}

#[test]
fn test_single_slit_errors() {
    let a = Length::<f64>::new(1.0).unwrap();
    let theta = RayAngle::<f64>::new(0.0).unwrap();
    let lambda_valid = Wavelength::<f64>::new(1.0).unwrap();

    // i0 < 0
    assert!(
        matches!(
            single_slit_irradiance_kernel(-1.0, a, theta, lambda_valid)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    // lambda = 0
    let lambda_zero = Wavelength::<f64>::new_unchecked(0.0);
    assert!(
        matches!(
            single_slit_irradiance_kernel(1.0, a, theta, lambda_zero)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_grating_errors() {
    let pitch_valid = Length::<f64>::new(1.0).unwrap();
    let lambda = Wavelength::<f64>::new(1.0).unwrap();
    let inc = RayAngle::<f64>::new(0.0).unwrap();

    // pitch <= 0
    let pitch_invalid = Length::<f64>::new_unchecked(0.0);
    assert!(
        matches!(
            grating_equation_kernel(pitch_invalid, 1, inc, lambda)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    // sin_theta_m > 1
    // m*lambda/d = 2*1/1 = 2
    assert!(
        matches!(
            grating_equation_kernel(pitch_valid, 2, inc, lambda)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

fn check_single_slit<R: RealField + FromPrimitive + Debug>() {
    // With a = 3 lambda, sin(theta) = 1/6 gives beta = pi / 2 and I = I0 (2 / pi)^2;
    // sin(theta) = 1/2 gives beta = 3 pi / 2 and I = I0 (2 / (3 pi))^2.
    let r = |x: f64| R::from_f64(x).unwrap();
    let i0 = r(5.0);
    for (sine, order) in [(R::one() / r(6.0), 1.0), (R::one() / r(2.0), 3.0)] {
        let got = single_slit_irradiance_kernel(
            i0,
            Length::new(r(6.0)).unwrap(),
            RayAngle::new(sine.asin()).unwrap(),
            Wavelength::new(r(2.0)).unwrap(),
        )
        .unwrap();
        let root = r(2.0) / (r(order) * R::pi());
        let want = i0 * root * root;
        assert!(
            (got - want).abs() <= want * R::epsilon() * r(8.0),
            "sin(theta) = {sine:?}: {got:?}, expected {want:?}"
        );
    }
}

#[test]
fn test_single_slit_at_the_quarter_wave_points() {
    check_single_slit::<BFloat16>();
    check_single_slit::<f32>();
    check_single_slit::<f64>();
    check_single_slit::<Float106>();
}

#[test]
fn test_single_slit_refuses_a_non_finite_irradiance() {
    // At theta = 0 the kernel returns i0 itself, so the input check has to come first.
    for i0 in [f64::NAN, f64::INFINITY] {
        let res = single_slit_irradiance_kernel(
            i0,
            Length::new(1.0).unwrap(),
            RayAngle::new(0.0).unwrap(),
            Wavelength::new(1.0).unwrap(),
        );
        assert!(matches!(
            res.unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

fn diffract<R: RealField + FromPrimitive>(
    d: R,
    m: i32,
    theta: R,
    lambda: R,
) -> Result<R, PhysicsErrorEnum> {
    grating_equation_kernel(
        Length::new(d).unwrap(),
        m,
        RayAngle::new(theta).unwrap(),
        Wavelength::new(lambda).unwrap(),
    )
    .map(|t| t.value())
    .map_err(|e| e.0)
}

fn check_grating<R: RealField + FromPrimitive + Debug>() {
    // d = 2 lambda. Incidence at 30 degrees: order 1 leaves at 90 degrees, order -1 along the
    // normal, order -2 at -30 degrees, order 0 at 30 degrees.
    let r = |x: f64| R::from_f64(x).unwrap();
    let deg30 = R::pi() / r(6.0);
    for (order, want) in [(0, deg30), (-1, R::zero()), (-2, -deg30)] {
        let got = diffract(r(4.0), order, deg30, r(2.0)).unwrap();
        assert!(
            (got - want).abs() <= R::epsilon() * r(4.0),
            "order {order}: {got:?}, expected {want:?}"
        );
    }
}

#[test]
fn test_grating_with_oblique_incidence() {
    check_grating::<BFloat16>();
    check_grating::<f32>();
    check_grating::<f64>();
    check_grating::<Float106>();
}

#[test]
fn test_grating_refuses_a_nan_wavelength() {
    let res = grating_equation_kernel(
        Length::new(4.0).unwrap(),
        1,
        RayAngle::new(0.0).unwrap(),
        Wavelength::new_unchecked(f64::NAN),
    );
    assert!(matches!(
        res.unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_grating_refuses_an_angle_behind_the_grating() {
    assert!(matches!(
        diffract(4.0_f64, 0, 2.0, 1.0).unwrap_err(),
        PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("pi/2")
    ));
}

#[test]
fn test_grating_order_leaving_along_the_surface_exists() {
    // m lambda / d = 1 exactly: the order leaves at 90 degrees.
    let theta = diffract(2.0_f64, 2, 0.0, 1.0).unwrap();
    assert_eq!(theta, core::f64::consts::FRAC_PI_2);
}

#[test]
fn test_single_slit_without_light_is_dark() {
    let dark = single_slit_irradiance_kernel(
        0.0_f64,
        Length::new(1.0).unwrap(),
        RayAngle::new(0.3).unwrap(),
        Wavelength::new(1.0).unwrap(),
    );
    assert_eq!(dark.unwrap(), 0.0);
}

#[test]
fn test_single_slit_refuses_an_angle_behind_the_screen() {
    let irradiance = |theta: f64| {
        single_slit_irradiance_kernel(
            1.0,
            Length::new(1.0).unwrap(),
            RayAngle::new(theta).unwrap(),
            Wavelength::new(1.0).unwrap(),
        )
    };
    for theta in [2.5, -2.5] {
        assert!(matches!(
            irradiance(theta).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("pi/2")
        ));
    }
    assert!(irradiance(core::f64::consts::FRAC_PI_2).is_ok());
}

#[test]
fn test_single_slit_at_the_first_secondary_maximum() {
    // Ling, Sanny and Moebs, "University Physics," Vol. 3, OpenStax (2016), Example 4.2:
    // light of 550 nm through a slit of 2.00 um has I / I0 = 0.044 at 24.7 degrees.
    let ratio: f64 = single_slit_irradiance_kernel(
        1.0,
        Length::new(2.00e-6).unwrap(),
        RayAngle::new(24.7_f64.to_radians()).unwrap(),
        Wavelength::new(550e-9).unwrap(),
    )
    .unwrap();
    assert!((ratio - 0.044).abs() < 0.0015, "{ratio}");
}

#[test]
fn test_diffraction_kernels_refuse_infinite_arguments() {
    let slit = |i0: f64, width: f64, wavelength: f64| {
        single_slit_irradiance_kernel(
            i0,
            Length::new_unchecked(width),
            RayAngle::new(0.1).unwrap(),
            Wavelength::new_unchecked(wavelength),
        )
        .map(|_| ())
        .unwrap_err()
        .0
    };
    let grating = |pitch: f64, wavelength: f64| {
        grating_equation_kernel(
            Length::new_unchecked(pitch),
            1,
            RayAngle::new(0.1).unwrap(),
            Wavelength::new_unchecked(wavelength),
        )
        .map(|_| ())
        .unwrap_err()
        .0
    };
    const INF: f64 = f64::INFINITY;
    for error in [
        slit(-INF, 1.0, 1.0),
        slit(1.0, INF, 1.0),
        slit(1.0, 1.0, INF),
        grating(INF, 1.0),
        grating(1.0, INF),
        // The path difference in units of the pitch overflows.
        grating(0.1, f64::MAX),
    ] {
        assert!(
            matches!(error, PhysicsErrorEnum::NumericalInstability { .. }),
            "{error:?}"
        );
    }
}
