/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Forward relativistic clock kernels — validated against printed values of Ashby (2003), the GPS
//! relativistic split and the Gap-3 FS-3 study numbers.

use deep_causality_physics::{
    EARTH_GM, EARTH_RADIUS_EQUATORIAL, EARTH_ROTATION_RATE, PhysicsErrorEnum,
    relativistic_clock_drift_rate_kernel, relativistic_clock_offset_kernel,
};

const SECONDS_PER_DAY: f64 = 86_400.0;
const GPS_RADIUS_M: f64 = 26_560_000.0;

#[test]
fn gps_relativistic_split_matches_textbook() {
    // GPS satellite clock vs a geoid clock: +45.7 (grav) − 7.2 (vel) = +38.5 µs/day.
    // Ashby, Physics Today, May 2002, gives 45, 7 and 38 µs/day.
    let v_gps = (EARTH_GM / GPS_RADIUS_M).sqrt();

    // Gravitational-only: a clock at GPS radius vs the geoid, both at rest.
    let grav =
        relativistic_clock_offset_kernel(GPS_RADIUS_M, 0.0, EARTH_RADIUS_EQUATORIAL, 0.0, EARTH_GM)
            .unwrap();
    let grav_us_day = grav * SECONDS_PER_DAY * 1.0e6;
    assert!(
        (grav_us_day - 45.7).abs() < 1.0,
        "gravitational offset {grav_us_day} µs/day should be ≈ +45.7"
    );

    // Velocity-only: the GPS speed vs a clock at rest at the SAME radius (isolate the kinematic term).
    let vel =
        relativistic_clock_offset_kernel(GPS_RADIUS_M, v_gps, GPS_RADIUS_M, 0.0, EARTH_GM).unwrap();
    let vel_us_day = vel * SECONDS_PER_DAY * 1.0e6;
    assert!(
        (vel_us_day + 7.2).abs() < 0.5,
        "velocity offset {vel_us_day} µs/day should be ≈ −7.2"
    );

    // Net: GPS clock (moving, high) vs geoid clock (at rest).
    let net = relativistic_clock_offset_kernel(
        GPS_RADIUS_M,
        v_gps,
        EARTH_RADIUS_EQUATORIAL,
        0.0,
        EARTH_GM,
    )
    .unwrap();
    let net_us_day = net * SECONDS_PER_DAY * 1.0e6;
    assert!(
        (net_us_day - 38.5).abs() < 1.0,
        "net offset {net_us_day} µs/day should be ≈ +38.5"
    );
}

#[test]
fn equatorial_clock_matches_the_printed_geoid_potential() {
    // Ashby (2003): Φ0/c² = 6.969290134e-10 in magnitude, of which the quadrupole contributes
    // 3.76e-13. The kernel is a monopole, so it gives the rest at the equator of the rotating Earth.
    let speed = EARTH_ROTATION_RATE * EARTH_RADIUS_EQUATORIAL;
    let rate =
        relativistic_clock_drift_rate_kernel(EARTH_RADIUS_EQUATORIAL, speed, EARTH_GM).unwrap();
    assert!(
        (rate + 6.969_290_134e-10 - 3.76e-13).abs() < 2e-15,
        "{rate}"
    );
}

#[test]
fn circular_orbit_rate_has_the_printed_radius_sensitivity() {
    // Ashby (2003), "Frequency Shifts": a change da (m) of a GPS orbit of semimajor axis
    // 2.656175e7 m shifts the clock rate by 9.429e-18 da.
    let rate =
        |a: f64| relativistic_clock_drift_rate_kernel(a, (EARTH_GM / a).sqrt(), EARTH_GM).unwrap();
    let slope = (rate(2.656_175e7 + 1.0e4) - rate(2.656_175e7 - 1.0e4)) / 2.0e4;
    assert!((slope - 9.429e-18).abs() < 1e-21, "{slope}");
}

#[test]
fn drift_rate_signs_and_magnitude() {
    // A clock deeper in the well and/or faster runs slow ⇒ negative drift relative to coordinate time.
    let surface =
        relativistic_clock_drift_rate_kernel(EARTH_RADIUS_EQUATORIAL, 0.0, EARTH_GM).unwrap();
    let gps = relativistic_clock_drift_rate_kernel(GPS_RADIUS_M, 0.0, EARTH_GM).unwrap();
    assert!(surface < 0.0, "surface clock drift < 0 (deep in the well)");
    assert!(gps > surface, "higher clock runs faster (less negative)");
    // Magnitude is the tiny weak-field ratio ~1e-10.
    assert!(surface.abs() < 1e-8 && surface.abs() > 1e-11);
}

#[test]
fn offset_equals_difference_of_drift_rates() {
    let v = 3000.0;
    let r_a = 8.0e6;
    let r_b = EARTH_RADIUS_EQUATORIAL;
    let offset = relativistic_clock_offset_kernel(r_a, v, r_b, 0.0, EARTH_GM).unwrap();
    let diff = relativistic_clock_drift_rate_kernel(r_a, v, EARTH_GM).unwrap()
        - relativistic_clock_drift_rate_kernel(r_b, 0.0, EARTH_GM).unwrap();
    assert!(
        (offset - diff).abs() < 1e-18,
        "offset must equal the drift-rate difference"
    );
}

#[test]
fn reentry_blackout_carry_is_tens_of_metres() {
    // FS-3 reentry demo: 180 s GNSS-denied window at ~7.65 km/s, 71 km altitude, vs the surface.
    let r = EARTH_RADIUS_EQUATORIAL + 71_000.0;
    let rate = relativistic_clock_offset_kernel(r, 7650.0, EARTH_RADIUS_EQUATORIAL, 0.0, EARTH_GM)
        .unwrap();
    let offset_ns = rate * 180.0 * 1.0e9;
    let ranging_m = offset_ns.abs() * 0.299_792_458;
    assert!(
        (10.0..200.0).contains(&offset_ns.abs()),
        "blackout offset {offset_ns} ns should be tens of ns"
    );
    assert!(
        ranging_m > 1.0,
        "ranging drift {ranging_m} m should be metres-scale"
    );
}

#[test]
fn rejects_bad_inputs() {
    assert!(
        matches!(
            relativistic_clock_drift_rate_kernel(0.0, 0.0, EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            relativistic_clock_drift_rate_kernel(-1.0, 0.0, EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            relativistic_clock_drift_rate_kernel(7.0e6, -1.0, EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            relativistic_clock_drift_rate_kernel(7.0e6, 0.0, 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            relativistic_clock_drift_rate_kernel(7.0e6, 0.0, -1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // The offset kernel propagates either clock's error.
    assert!(
        matches!(
            relativistic_clock_offset_kernel(-1.0, 0.0, 7.0e6, 0.0, EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            relativistic_clock_offset_kernel(7.0e6, 0.0, 0.0, 0.0, EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn rejects_non_finite_inputs() {
    for slot in 0..3 {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut x = [7.0e6, 7.5e3, EARTH_GM];
            x[slot] = bad;
            let err = relativistic_clock_drift_rate_kernel(x[0], x[1], x[2]).unwrap_err();
            assert!(
                matches!(err.0, PhysicsErrorEnum::NumericalInstability { .. }),
                "slot {slot} = {bad}: {err}"
            );
        }
    }
}

#[test]
fn rejects_a_rate_that_overflows() {
    let refused = |result: Result<f64, deep_causality_physics::PhysicsError>| {
        assert!(matches!(
            result.unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability(_)
        ));
    };
    refused(relativistic_clock_drift_rate_kernel(
        7.0e6,
        f64::MAX,
        EARTH_GM,
    ));
    refused(relativistic_clock_drift_rate_kernel(1e-300, 0.0, EARTH_GM));
    // Either clock of an offset.
    refused(relativistic_clock_offset_kernel(
        7.0e6,
        f64::MAX,
        7.0e6,
        0.0,
        EARTH_GM,
    ));
    refused(relativistic_clock_offset_kernel(
        7.0e6,
        0.0,
        7.0e6,
        f64::MAX,
        EARTH_GM,
    ));
}
