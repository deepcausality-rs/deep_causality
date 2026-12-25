/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    Frequency, Length, PhysicsErrorEnum, Speed, doppler_effect_kernel, wave_speed_kernel,
};

// =============================================================================
// wave_speed_kernel Tests
// =============================================================================

#[test]
fn test_wave_speed_kernel_valid() {
    // v = f * λ
    let f = Frequency::<f64>::new(440.0).unwrap(); // 440 Hz
    let lambda = Length::<f64>::new(0.775).unwrap(); // ~0.775m for 440Hz in air

    let result = wave_speed_kernel(&f, &lambda);
    assert!(result.is_ok());

    let v = result.unwrap();
    // v = 440 * 0.775 = 341 m/s (approx speed of sound)
    assert!((v.value() - 341.0).abs() < 1e-10);
}

#[test]
fn test_wave_speed_kernel_zero_frequency() {
    let f = Frequency::<f64>::new(0.0).unwrap();
    let lambda = Length::<f64>::new(1.0).unwrap();

    let result = wave_speed_kernel(&f, &lambda);
    assert!(result.is_ok());

    let v = result.unwrap();
    assert!((v.value() - 0.0).abs() < 1e-10);
}

// =============================================================================
// doppler_effect_kernel Tests
// =============================================================================

#[test]
fn test_doppler_effect_kernel_approaching() {
    // Approaching: f_obs = f_src * (v + vo) / (v - vs)
    let f_src = Frequency::<f64>::new(1000.0).unwrap();
    let v = Speed::<f64>::new(340.0).unwrap(); // Speed of sound
    let vo = Speed::<f64>::new(10.0).unwrap(); // Observer moving towards
    let vs = Speed::<f64>::new(10.0).unwrap(); // Source moving towards

    let result = doppler_effect_kernel(&f_src, &v, &vo, &vs);
    assert!(result.is_ok());

    let f_obs = result.unwrap();
    // f_obs = 1000 * (340 + 10) / (340 - 10) = 1000 * 350/330 = 1060.606... Hz. The ratio is
    // written from the physical speeds, not from the kernel's expression.
    assert!(
        (f_obs.value() - 1_000.0 * 350.0 / 330.0).abs() < 1e-9,
        "f_obs = {} Hz, expected 1060.606 Hz",
        f_obs.value()
    );
    assert!(f_obs.value() > 1000.0, "Observed frequency should increase");
}

#[test]
fn test_doppler_effect_kernel_stationary() {
    // No relative motion
    let f_src = Frequency::<f64>::new(1000.0).unwrap();
    let v = Speed::<f64>::new(340.0).unwrap();
    let vo = Speed::<f64>::new(0.0).unwrap();
    let vs = Speed::<f64>::new(0.0).unwrap();

    let result = doppler_effect_kernel(&f_src, &v, &vo, &vs);
    assert!(result.is_ok());

    let f_obs = result.unwrap();
    assert!((f_obs.value() - 1000.0).abs() < 1e-10);
}

#[test]
fn test_doppler_effect_kernel_sonic_singularity() {
    // Source speed = wave speed => sonic boom
    let f_src = Frequency::<f64>::new(1000.0).unwrap();
    let v = Speed::<f64>::new(340.0).unwrap();
    let vo = Speed::<f64>::new(0.0).unwrap();
    let vs = Speed::<f64>::new(340.0).unwrap(); // Source at Mach 1

    let result = doppler_effect_kernel(&f_src, &v, &vo, &vs);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );
}

#[test]
fn test_doppler_effect_kernel_supersonic_error() {
    // Source speed > wave speed
    let f_src = Frequency::<f64>::new(1000.0).unwrap();
    let v = Speed::<f64>::new(340.0).unwrap();
    let vo = Speed::<f64>::new(0.0).unwrap();
    let vs = Speed::<f64>::new(400.0).unwrap(); // Supersonic

    let result = doppler_effect_kernel(&f_src, &v, &vo, &vs);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );
}

#[test]
fn test_doppler_effect_distinguishes_a_moving_observer_from_a_moving_source() {
    // At half the wave speed: observer 1.5 f, source 2 f, both 3 f. The values are exact at every
    // scalar type.
    fn check<R: RealField + FromPrimitive + Debug>() {
        let r = |x: f64| R::from_f64(x).unwrap();
        for (vo, vs, want) in [(32.0, 0.0, 150.0), (0.0, 32.0, 200.0), (32.0, 32.0, 300.0)] {
            let f = doppler_effect_kernel(
                &Frequency::new(r(100.0)).unwrap(),
                &Speed::new(r(64.0)).unwrap(),
                &Speed::new(r(vo)).unwrap(),
                &Speed::new(r(vs)).unwrap(),
            );
            assert_eq!(f.unwrap().value(), r(want), "vo = {vo}, vs = {vs}");
        }
    }
    check::<BFloat16>();
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

#[test]
fn test_doppler_effect_refuses_a_source_within_the_sonic_tolerance() {
    // The refusal reaches v - v_s = sqrt(epsilon) v, here 2^-26 * 1024 = 2^-16.
    let observed = |margin: f64| {
        doppler_effect_kernel(
            &Frequency::new(1.0).unwrap(),
            &Speed::new(1024.0).unwrap(),
            &Speed::new(0.0).unwrap(),
            &Speed::new(1024.0 - margin).unwrap(),
        )
    };
    let limit = 2.0_f64.powi(-16);
    assert!(matches!(
        observed(limit / 2.0).unwrap_err().0,
        PhysicsErrorEnum::MetricSingularity { .. }
    ));
    assert_eq!(
        observed(2.0 * limit).unwrap().value(),
        1024.0 / (2.0 * limit)
    );
}

#[test]
fn test_doppler_effect_openstax_example_17_8() {
    // University Physics, Volume 1 (OpenStax), Example 17.8: a 150 Hz horn on a train that approaches
    // at 35.0 m/s, with sound at 340 m/s, is heard at 167 Hz.
    let f_obs = doppler_effect_kernel(
        &Frequency::<f64>::new(150.0).unwrap(),
        &Speed::<f64>::new(340.0).unwrap(),
        &Speed::<f64>::new(0.0).unwrap(),
        &Speed::<f64>::new(35.0).unwrap(),
    )
    .unwrap();
    assert!((f_obs.value() - 167.0).abs() < 0.5, "{}", f_obs.value());
}

#[test]
fn test_doppler_refuses_an_infinite_divisor() {
    for source_speed in [f64::NEG_INFINITY, f64::INFINITY] {
        let err = doppler_effect_kernel(
            &Frequency::new(440.0).unwrap(),
            &Speed::new(343.0).unwrap(),
            &Speed::new(0.0).unwrap(),
            &Speed::new_unchecked(source_speed),
        )
        .unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("not finite")),
            "{err:?}"
        );
    }
}
