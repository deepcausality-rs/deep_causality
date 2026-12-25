/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    Length, Mass, PhysicsErrorEnum, SPEED_OF_LIGHT, escape_velocity_kernel,
    orbital_velocity_kernel, schwarzschild_radius_kernel,
};

// =============================================================================
// orbital_velocity_kernel Tests
// =============================================================================

/// Earth, IAU nominal: mass 5.9722e24 kg, mean radius 6371 km.
fn earth() -> (Mass<f64>, Length<f64>) {
    (Mass::new(5.9722e24).unwrap(), Length::new(6.371e6).unwrap())
}

#[test]
fn test_orbital_velocity_satisfies_keplers_third_law_for_the_geostationary_orbit() {
    // Radius 42 164 km, one sidereal day of 86 164.1 s: v = 2πr/T.
    let (mass, _) = earth();
    let r = 4.2164e7;
    let v = orbital_velocity_kernel(&mass, &Length::new(r).unwrap()).unwrap();
    let expected = std::f64::consts::TAU * r / 86_164.1;
    assert!(
        (v.value() / expected - 1.0).abs() < 1e-4,
        "got {}, expected {expected}",
        v.value()
    );
}

#[test]
fn test_orbital_velocity_kernel_zero_radius_error() {
    let mass = Mass::<f64>::new(1e24).unwrap();
    let radius = Length::<f64>::new(0.0).unwrap();

    let result = orbital_velocity_kernel(&mass, &radius);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );

    let err = result.unwrap_err();
    match &err.0 {
        PhysicsErrorEnum::MetricSingularity(msg) => {
            assert!(
                msg.contains("Non-positive radius") || msg.contains("Zero radius"),
                "Expected error about radius, got: {}",
                msg
            );
        }
        _ => panic!("Expected MetricSingularity error"),
    }
}

#[test]
fn test_orbital_velocity_kernel_zero_mass() {
    let mass = Mass::<f64>::new(0.0).unwrap();
    let radius = Length::<f64>::new(1000.0).unwrap();

    let result = orbital_velocity_kernel(&mass, &radius);
    assert!(result.is_ok());

    let speed = result.unwrap();
    // Zero mass → zero velocity
    assert!((speed.value() - 0.0).abs() < 1e-10);
}

// =============================================================================
// escape_velocity_kernel Tests
// =============================================================================

#[test]
fn test_escape_velocity_of_the_earth_is_the_published_value() {
    // NASA Earth fact sheet: 11.186 km/s.
    let (mass, radius) = earth();
    let v = escape_velocity_kernel(&mass, &radius).unwrap();
    assert!((v.value() - 11_186.0).abs() < 1.0, "got {}", v.value());
}

#[test]
fn test_escape_velocity_kernel_zero_radius_error() {
    let mass = Mass::<f64>::new(1e24).unwrap();
    let radius = Length::<f64>::new(0.0).unwrap();

    let result = escape_velocity_kernel(&mass, &radius);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );

    let err = result.unwrap_err();
    match &err.0 {
        PhysicsErrorEnum::MetricSingularity(msg) => {
            assert!(msg.contains("Zero radius"));
        }
        _ => panic!("Expected MetricSingularity error"),
    }
}

/// Physics invariant: v_escape = sqrt(2) × v_orbital for same mass and radius
#[test]
fn test_escape_vs_orbital_velocity_invariant() {
    let mass = Mass::<f64>::new(5.972e24).unwrap(); // Earth mass
    let radius = Length::<f64>::new(6.371e6).unwrap(); // Earth radius

    let v_orbital = orbital_velocity_kernel(&mass, &radius).unwrap();
    let v_escape = escape_velocity_kernel(&mass, &radius).unwrap();

    let ratio = v_escape.value() / v_orbital.value();
    let sqrt_2 = 2.0_f64.sqrt();

    assert!(
        (ratio - sqrt_2).abs() < 1e-10,
        "v_escape / v_orbital should equal sqrt(2), got {}",
        ratio
    );
}

// =============================================================================
// schwarzschild_radius_kernel Tests
// =============================================================================

#[test]
fn test_schwarzschild_radius_sun_known_value() {
    // Published value for the Sun: 2.953 km.
    let solar_mass = Mass::<f64>::new(1.989e30).unwrap();
    let r_s = schwarzschild_radius_kernel(&solar_mass).unwrap();
    assert!((r_s.value() - 2953.0).abs() < 5.0, "got {}", r_s.value());
}

#[test]
fn test_newtonian_escape_velocity_at_the_schwarzschild_radius_is_the_speed_of_light() {
    let mass = Mass::<f64>::new(1.989e30).unwrap();
    let r_s = schwarzschild_radius_kernel(&mass).unwrap();
    let v = escape_velocity_kernel(&mass, &r_s).unwrap();
    assert!((v.value() / SPEED_OF_LIGHT - 1.0).abs() < 1e-14);
}

#[test]
fn test_schwarzschild_radius_kernel_zero_mass() {
    let mass = Mass::<f64>::new(0.0).unwrap();

    let result = schwarzschild_radius_kernel(&mass);
    assert!(result.is_ok());

    let r_s = result.unwrap();
    assert!(
        (r_s.value() - 0.0).abs() < 1e-10,
        "Zero mass → zero Schwarzschild radius"
    );
}

/// Test that negative mass is rejected at the Mass type level
#[test]
fn test_negative_mass_rejected() {
    let result = Mass::<f64>::new(-1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

/// Test that negative Length is rejected at the Length type level
#[test]
fn test_negative_length_rejected() {
    let result = Length::<f64>::new(-1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}
