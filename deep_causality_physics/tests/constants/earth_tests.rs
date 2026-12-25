/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{
    EARTH_ANGULAR_MOMENTUM, EARTH_GM, EARTH_GRAVITY_ACCELERATION, EARTH_J2, EARTH_MASS_KG,
    EARTH_RADIUS, EARTH_RADIUS_EQUATORIAL, EARTH_ROTATION_RATE, G,
    NEWTONIAN_CONSTANT_OF_GRAVITATION,
};

#[test]
fn test_geodetic_reference_values() {
    assert_eq!(EARTH_GM, 3.986004418e14); // IERS Conventions 2010, Table 1.1
    assert_eq!(EARTH_RADIUS_EQUATORIAL, 6378137.0); // WGS-84 semi-major axis
    assert_eq!(EARTH_J2, 1.08263e-3); // JGM-3
    assert_eq!(EARTH_GRAVITY_ACCELERATION, G);
}

#[test]
fn test_mass_round_trips_to_gm() {
    let gm = EARTH_MASS_KG * NEWTONIAN_CONSTANT_OF_GRAVITATION;
    assert!((gm / EARTH_GM - 1.0).abs() < 1e-15);
    assert!((EARTH_MASS_KG / 5.9722e24 - 1.0).abs() < 1e-4); // IAU 2009: 5.9722e24 kg
}

#[test]
fn test_mean_radius_follows_from_the_wgs84_ellipsoid() {
    // R_1 = (2 a + b) / 3 with flattening 1/298.257223563; the constant is rounded to 1 km.
    let polar = EARTH_RADIUS_EQUATORIAL * (1.0 - 1.0 / 298.257223563);
    let mean = (2.0 * EARTH_RADIUS_EQUATORIAL + polar) / 3.0;
    assert!((EARTH_RADIUS - mean).abs() < 500.0, "R_1 = {mean}");
}

#[test]
fn test_rotation_rate_and_angular_momentum() {
    // One rotation is 86164.0989 s of UT1, the mean sidereal day with its length relative to the
    // precessing equinox 86164.0905 s.
    let day = 2.0 * std::f64::consts::PI / EARTH_ROTATION_RATE;
    assert!((day - 86164.0989).abs() < 1e-3, "rotation period = {day}");
    // J = C omega with the polar moment of inertia C = 8.034e37 kg m^2.
    let j = 8.034e37 * EARTH_ROTATION_RATE;
    assert!((EARTH_ANGULAR_MOMENTUM / j - 1.0).abs() < 2e-3, "J = {j:e}");
}
