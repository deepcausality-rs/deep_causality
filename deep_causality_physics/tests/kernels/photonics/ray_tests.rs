/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    AbcdMatrix, IndexOfRefraction, PhysicsErrorEnum, RayAngle, RayHeight, lens_maker_kernel,
    ray_transfer_kernel, snells_law_kernel,
};
use deep_causality_tensor::CausalTensor;

#[test]
fn test_ray_transfer_applies_each_matrix_entry() {
    // (2, 3; 5, 7) (11, 13) = (61, 146).
    let matrix = AbcdMatrix::new(CausalTensor::new(vec![2.0, 3.0, 5.0, 7.0], vec![2, 2]).unwrap());
    let (h, a) = ray_transfer_kernel::<f64>(
        &matrix,
        RayHeight::new(11.0).unwrap(),
        RayAngle::new(13.0).unwrap(),
    )
    .unwrap();
    assert_eq!((h.value(), a.value()), (61.0, 146.0));
}

#[test]
fn test_ray_transfer_refuses_a_non_finite_result() {
    let (height, angle) = (RayHeight::new(10.0).unwrap(), RayAngle::new(0.1).unwrap());
    for m in [[f64::MAX, 0.0, 0.0, 1.0], [1.0, 0.0, f64::MAX, 1.0]] {
        let matrix = AbcdMatrix::new(CausalTensor::new(m.to_vec(), vec![2, 2]).unwrap());
        assert!(matches!(
            ray_transfer_kernel(&matrix, height, angle).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_ray_transfer_error() {
    let m = CausalTensor::new(vec![1.0], vec![1]).unwrap();
    let matrix = AbcdMatrix::<f64>::new(m);
    let h = RayHeight::<f64>::new(1.0).unwrap();
    let a = RayAngle::<f64>::new(0.1).unwrap();

    let res = ray_transfer_kernel(&matrix, h, a);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

fn refract<R: RealField + FromPrimitive>(n1: R, n2: R, theta: R) -> Result<R, PhysicsErrorEnum> {
    snells_law_kernel(
        IndexOfRefraction::new(n1).unwrap(),
        IndexOfRefraction::new(n2).unwrap(),
        RayAngle::new(theta).unwrap(),
    )
    .map(|t| t.value())
    .map_err(|e| e.0)
}

fn check_snells_law<R: RealField + FromPrimitive + Debug>() {
    // At n2 / n1 = sqrt(3) a ray at 60 degrees refracts to 30 degrees, and back.
    let r = |x: f64| R::from_f64(x).unwrap();
    let tolerance = R::epsilon() * r(4.0);
    let (n1, n2) = (R::one(), r(3.0).sqrt());
    let (deg60, deg30) = (R::pi() / r(3.0), R::pi() / r(6.0));
    let into = refract(n1, n2, deg60).unwrap();
    assert!((into - deg30).abs() <= tolerance, "{into:?}");
    let back = refract(n2, n1, deg30).unwrap();
    assert!((back - deg60).abs() <= tolerance, "{back:?}");
    // The refracted ray stays on the side opposite the incident one.
    assert!((refract(n1, n2, -deg60).unwrap() + deg30).abs() <= tolerance);
    // Grazing incidence is the last angle in front of the surface: sin(theta2) = 1 / sqrt(3).
    let grazing = refract(n1, n2, R::pi() / r(2.0)).unwrap();
    assert!((grazing.sin() * n2 - R::one()).abs() <= tolerance);
}

#[test]
fn test_snells_law() {
    check_snells_law::<BFloat16>();
    check_snells_law::<f32>();
    check_snells_law::<f64>();
    check_snells_law::<Float106>();
}

#[test]
fn test_snells_law_refuses_an_angle_behind_the_surface_and_a_nan_sine() {
    for theta in [2.0, -2.0] {
        assert!(matches!(
            refract(1.0_f64, 1.5, theta).unwrap_err(),
            PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("pi/2")
        ));
    }
    // MAX / 0.5 overflows, and its product with sin(0) is NaN.
    assert!(matches!(
        refract(f64::MAX, 0.5, 0.0).unwrap_err(),
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_snells_law_tir() {
    let n1 = IndexOfRefraction::<f64>::new(1.5).unwrap();
    let n2 = IndexOfRefraction::<f64>::new(1.0).unwrap();
    let theta1 = RayAngle::<f64>::new(1.0).unwrap(); // Large angle

    // sin(t2) = 1.5 * sin(1.0) = 1.5 * 0.84 = 1.26 > 1
    let res = snells_law_kernel(n1, n2, theta1);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_lens_maker() {
    let n = IndexOfRefraction::<f64>::new(1.5).unwrap();
    // A biconvex lens has R1 > 0 and R2 < 0. The kernel takes the two radii as signed `f64`
    // rather than `Length`, because a surface radius carries a sign and `Length` does not.
    let r1 = 0.5;
    let r2 = -0.5;

    let res = lens_maker_kernel(n, r1, r2);
    assert!(res.is_ok());
    let p = res.unwrap();

    // P = (1.5 - 1) * (1/0.5 - 1/-0.5) = 0.5 * (2 - (-2)) = 0.5 * 4 = 2.0
    assert!((p.value() - 2.0).abs() < 1e-10);
}

#[test]
fn test_lens_maker_with_a_plane_surface_and_a_meniscus() {
    let n = IndexOfRefraction::<f64>::new(1.5).unwrap();
    // Plano-convex: P = 0.5 / 0.5 = 1. Meniscus: P = 0.5 (4 - 2) = 1.
    for (r1, r2) in [(0.5, f64::INFINITY), (f64::INFINITY, -0.5), (0.25, 0.5)] {
        assert_eq!(lens_maker_kernel(n, r1, r2).unwrap().value(), 1.0);
    }
    assert!(matches!(
        lens_maker_kernel(n, f64::NAN, 0.5).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_lens_maker_error() {
    let n = IndexOfRefraction::<f64>::new(1.5).unwrap();
    // Zero radius
    assert!(
        matches!(
            lens_maker_kernel(n, 0.0, 0.5).unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            lens_maker_kernel(n, 0.5, 0.0).unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_snells_law_at_the_critical_angle_refracts_along_the_surface() {
    // Between equal media a grazing ray stays grazing: sin(theta2) = 1 exactly.
    let grazing = core::f64::consts::FRAC_PI_2;
    assert_eq!(refract(1.5, 1.5, grazing).unwrap(), grazing);
}

#[test]
fn test_ray_transfer_refuses_one_non_finite_component() {
    // Height overflows, angle stays finite, and the reverse.
    for m in [[1.0, 1e308, 0.0, 1.0], [1.0, 0.0, 1e308, 1.0]] {
        let matrix = AbcdMatrix::new(CausalTensor::new(m.to_vec(), vec![2, 2]).unwrap());
        let ten = (RayHeight::new(10.0).unwrap(), RayAngle::new(10.0).unwrap());
        assert!(matches!(
            ray_transfer_kernel::<f64>(&matrix, ten.0, ten.1)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_snells_law_for_air_to_diamond() {
    // Ling, Sanny and Moebs, "University Physics," Vol. 3, OpenStax (2016), Example 1.3:
    // n1 = 1.00, n2 = 2.419 and an incidence of 30.0 degrees give 11.9 degrees.
    let angle = refract(1.00, 2.419, 30.0_f64.to_radians()).unwrap();
    assert!((angle.to_degrees() - 11.9).abs() < 0.05, "{angle}");
}

#[test]
fn test_lens_maker_for_a_biconcave_lens() {
    // Ling, Sanny and Moebs, "University Physics," Vol. 3, OpenStax (2016), Example 2.3:
    // n = 1.55 and radii of 22 cm give a focal length of -20 cm.
    let power = lens_maker_kernel(IndexOfRefraction::new(1.55).unwrap(), -0.22, 0.22).unwrap();
    assert!((1.0 / power.value() + 0.20_f64).abs() < 0.005, "{power:?}");
}

#[test]
fn test_snells_law_reports_an_overflow_and_not_total_reflection() {
    // MAX / 0.5 overflows, and its product with the sine of the angle is infinite.
    for theta in [0.3, -0.3] {
        assert!(matches!(
            refract(f64::MAX, 0.5, theta).unwrap_err(),
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}
