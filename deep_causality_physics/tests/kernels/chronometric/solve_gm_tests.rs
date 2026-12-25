/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for [`solve_gm_analytical_kernel`].
//!
//! Strategy: forward-model two `SpaceTimeCoordinate` samples whose `clock_drift_rate`
//! values are constructed from a chosen target `GM`, then verify the kernel inverts
//! them back to that target.
//!
//! A round trip against a forward model written in this file would only assert that the two
//! expressions agree, so `test_the_forward_model_agrees_with_the_shipped_drift_rate_kernel` ties
//! that model to `relativistic_clock_drift_rate_kernel`, which `forward_clock_tests.rs` validates
//! against printed values of Ashby (2003). `test_published_geoid_potential_recovers_earth_gm` pins
//! the J2 term with the published geoid potential, and `test_j2_sensitivity_changes_result` shows
//! that inverting with the wrong J2 biases the recovered GM.

use deep_causality_num_dual::Dual;
use deep_causality_physics::utils_tests::{
    chronometric_build_coord as build_coord, chronometric_forward_drift_rate as forward_drift_rate,
};
use deep_causality_physics::{
    CentralBody, EARTH_GM, EARTH_ROTATION_RATE, PhysicsErrorEnum, SPEED_OF_LIGHT,
    SpaceTimeCoordinate, relativistic_clock_drift_rate_kernel, solve_gm_analytical_kernel,
};

/// Inverse-relative tolerance for the round-trip GM recovery.
/// Float64 arithmetic across the inversion accumulates ~1e-10 relative error
/// from the differences of nearly-equal numbers in the redshift / kinetic
/// terms; a tolerance of 1e-8 leaves ample headroom for environmental noise.
const RELATIVE_TOLERANCE: f64 = 1e-8;

fn assert_relative(actual: f64, expected: f64, tol: f64) {
    let rel_err = (actual - expected).abs() / expected.abs();
    assert!(
        rel_err < tol,
        "relative error {} exceeds tolerance {} (actual={}, expected={})",
        rel_err,
        tol,
        actual,
        expected
    );
}

// =============================================================================
// The forward model, tied to externally validated truth
// =============================================================================

#[test]
fn test_the_forward_model_agrees_with_the_shipped_drift_rate_kernel() {
    // `forward_drift_rate` is what every round trip below builds its input from, so on its own
    // the round trip asserts only that one expression inverts another written in the same file.
    //
    // At J2 = 0 the model reduces to Φ/c² − v²/(2c²) with Φ = −GM/r, which is exactly
    // `relativistic_clock_drift_rate_kernel`. That kernel is checked against printed values of
    // Ashby (2003) in `forward_clock_tests.rs`, so agreeing with it puts the spherical half of the
    // oracle on published ground.
    let body = CentralBody::<f64>::new(EARTH_GM, 6.378e6, 0.0); // J2 = 0
    for (r, v) in [
        (6.378e6_f64, 0.0_f64),
        (2.6561e7, 3.874e3),
        (2.93e7, 3650.0),
        (4.2164e7, 3.075e3),
    ] {
        let ours = forward_drift_rate(EARTH_GM, r, v, 0.0, &body);
        let shipped = relativistic_clock_drift_rate_kernel(r, v, EARTH_GM)
            .expect("a positive radius and GM are well formed");
        assert!(
            (ours - shipped).abs() <= 1e-15 * shipped.abs().max(1e-18),
            "r = {r:e}, v = {v:e}: the test's forward model gives {ours:e}, \
             the shipped kernel gives {shipped:e}"
        );
    }
}

// =============================================================================
// Round-trip recovery — spherical body (J2 = 0)
// =============================================================================

#[test]
fn test_published_geoid_potential_recovers_earth_gm() {
    // Ashby (2003) prints Φ0/c² = 6.969290134e-10 for a clock at rest on the rotating geoid, with
    // a1 = 6.3781370e6 m, J2 = 1.0826300e-3 and GM = 3.986004418e14 m³/s². An equatorial clock
    // and a clock at rest far away return that GM. J2 is 5.4e-4 of the potential there, so a
    // missing or reversed quadrupole term misses the tolerance by a factor of 100 and more.
    let a1 = 6.378_137_0e6;
    let body = CentralBody::<f64>::new(EARTH_GM, a1, 1.082_63e-3);
    let coord = |r: f64, v: f64, rate: f64| SpaceTimeCoordinate::<f64> {
        timestamp: 0,
        sat_id: 0,
        r_m: r,
        v_ms: v,
        clock_bias_s: 0.0,
        position: [r, 0.0, 0.0],
        velocity: [0.0, v, 0.0],
        clock_drift_rate: rate,
    };
    let geoid = coord(a1, EARTH_ROTATION_RATE * a1, -6.969_290_134e-10);
    let far = coord(1.0e15, 0.0, 0.0);
    let gm = solve_gm_analytical_kernel(&geoid, &far, &body).unwrap();
    assert_relative(gm, 3.986_004_418e14, 5e-6);
}

#[test]
fn test_round_trip_recovery_spherical_earth_equatorial() {
    let body = CentralBody::<f64>::new(EARTH_GM, 6.378e6, 0.0); // J2 = 0
    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [2.93e7, 0.0, 0.0],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [2.95e7, 0.0, 0.0],
        [0.0, 3640.0, 0.0],
        &body,
    );

    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, EARTH_GM, RELATIVE_TOLERANCE);
}

#[test]
fn test_round_trip_recovery_spherical_earth_polar() {
    // Polar coordinates (z != 0). Without J2 the result is unaffected by colatitude,
    // so the round trip should still recover GM cleanly.
    let body = CentralBody::<f64>::new(EARTH_GM, 6.378e6, 0.0);
    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [0.0, 0.0, 2.93e7],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [0.0, 0.0, 2.95e7],
        [0.0, 3640.0, 0.0],
        &body,
    );

    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, EARTH_GM, RELATIVE_TOLERANCE);
}

#[test]
fn test_round_trip_recovery_spherical_mars_like() {
    // Body-agnostic property of the kernel: with consistent forward modelling,
    // any GM in the weak-field regime is recovered to the same precision.
    let target_gm = 4.28e13; // Mars-like
    let body = CentralBody::<f64>::new(target_gm, 3.396e6, 0.0);
    let coord_a = build_coord(
        target_gm,
        6.0e6,
        3500.0,
        [6.0e6, 0.0, 0.0],
        [0.0, 3500.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        target_gm,
        7.0e6,
        3300.0,
        [7.0e6, 0.0, 0.0],
        [0.0, 3300.0, 0.0],
        &body,
    );

    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, target_gm, RELATIVE_TOLERANCE);
}

// =============================================================================
// Round-trip recovery — with J2 oblateness
// =============================================================================

#[test]
fn test_round_trip_recovery_with_j2_equatorial() {
    let body = CentralBody::EARTH_JGM3;
    // Equatorial pair (z = 0): P₂(cos θ) = -1/2 maximum J2 effect.
    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [2.93e7, 0.0, 0.0],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [2.95e7, 0.0, 0.0],
        [0.0, 3640.0, 0.0],
        &body,
    );

    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, EARTH_GM, RELATIVE_TOLERANCE);
}

#[test]
fn test_round_trip_recovery_with_j2_polar() {
    let body = CentralBody::EARTH_JGM3;
    // Polar pair (z = r): P₂(cos θ) = +1 maximum opposite-sign J2 effect.
    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [0.0, 0.0, 2.93e7],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [0.0, 0.0, 2.95e7],
        [0.0, 3640.0, 0.0],
        &body,
    );

    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, EARTH_GM, RELATIVE_TOLERANCE);
}

#[test]
fn test_round_trip_recovery_with_j2_mid_latitude() {
    let body = CentralBody::EARTH_JGM3;
    // Mid-latitude pair near the magic angle θ ≈ 54.7° where 3cos²θ = 1.
    let r = 2.93e7;
    let z = r * (1.0_f64 / 3.0_f64).sqrt(); // cos θ = 1/√3
    let coord_a = build_coord(
        EARTH_GM,
        r,
        3650.0,
        [r * 0.5, 0.0, z],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let r_b = 2.95e7;
    let z_b = r_b * (1.0_f64 / 3.0_f64).sqrt();
    let coord_b = build_coord(
        EARTH_GM,
        r_b,
        3640.0,
        [r_b * 0.5, 0.0, z_b],
        [0.0, 3640.0, 0.0],
        &body,
    );

    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, EARTH_GM, RELATIVE_TOLERANCE);
}

// =============================================================================
// J2 sensitivity: same coords, different body J2 → different recovered GM
// =============================================================================

#[test]
fn test_j2_sensitivity_changes_result() {
    // Forward-model with J2 = EARTH_J2, but invert with J2 = 0 — the recovered
    // GM should differ from EARTH_GM, demonstrating that the J2 term matters.
    let body_with_j2 = CentralBody::EARTH_JGM3;
    let body_no_j2 = CentralBody::<f64>::new(EARTH_GM, EARTH_RADIUS_EQUATORIAL, 0.0);

    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [2.93e7, 0.0, 0.0],
        [0.0, 3650.0, 0.0],
        &body_with_j2,
    );
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [2.95e7, 0.0, 0.0],
        [0.0, 3640.0, 0.0],
        &body_with_j2,
    );

    // Inverting with the wrong (J2=0) body gives a measurably wrong GM.
    let recovered_wrong = solve_gm_analytical_kernel(&coord_a, &coord_b, &body_no_j2).unwrap();
    let recovered_right = solve_gm_analytical_kernel(&coord_a, &coord_b, &body_with_j2).unwrap();

    // Right inversion is at round-trip precision; wrong one is biased.
    assert_relative(recovered_right, EARTH_GM, RELATIVE_TOLERANCE);
    let bias_relative = (recovered_wrong - EARTH_GM).abs() / EARTH_GM;
    assert!(
        bias_relative > 1e-9,
        "expected J2-omission to introduce a measurable bias; got {} relative",
        bias_relative
    );
}

// We need EARTH_RADIUS_EQUATORIAL in scope for the test above.
use deep_causality_physics::EARTH_RADIUS_EQUATORIAL;

// =============================================================================
// Error: non-positive radius
// =============================================================================

#[test]
fn test_error_zero_radius_on_first_coord() {
    let body = CentralBody::EARTH_JGM3;
    let coord_a = SpaceTimeCoordinate::<f64> {
        timestamp: 0,
        sat_id: 0,
        r_m: 0.0,
        v_ms: 3650.0,
        clock_bias_s: 0.0,
        position: [0.0, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
        clock_drift_rate: 0.0,
    };
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [2.95e7, 0.0, 0.0],
        [0.0, 3640.0, 0.0],
        &body,
    );
    let result = solve_gm_analytical_kernel(&coord_a, &coord_b, &body);
    match result.unwrap_err().0 {
        PhysicsErrorEnum::TopologyError(msg) => {
            assert!(msg.contains("Non-positive radial distance"));
        }
        e => panic!("expected TopologyError, got {:?}", e),
    }
}

#[test]
fn test_error_negative_radius_on_first_coord() {
    let body = CentralBody::EARTH_JGM3;
    let coord_a = SpaceTimeCoordinate::<f64> {
        timestamp: 0,
        sat_id: 0,
        r_m: -1.0e6, // negative radius
        v_ms: 3650.0,
        clock_bias_s: 0.0,
        position: [-1.0e6, 0.0, 0.0],
        velocity: [0.0, 3650.0, 0.0],
        clock_drift_rate: 0.0,
    };
    let coord_b = build_coord(
        EARTH_GM,
        2.95e7,
        3640.0,
        [2.95e7, 0.0, 0.0],
        [0.0, 3640.0, 0.0],
        &body,
    );
    let result = solve_gm_analytical_kernel(&coord_a, &coord_b, &body);
    match result.unwrap_err().0 {
        PhysicsErrorEnum::TopologyError(msg) => {
            assert!(msg.contains("Non-positive radial distance"));
        }
        e => panic!("expected TopologyError, got {:?}", e),
    }
}

#[test]
fn test_error_zero_radius_on_second_coord() {
    let body = CentralBody::EARTH_JGM3;
    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [2.93e7, 0.0, 0.0],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let coord_b = SpaceTimeCoordinate::<f64> {
        timestamp: 0,
        sat_id: 0,
        r_m: 0.0,
        v_ms: 3650.0,
        clock_bias_s: 0.0,
        position: [0.0, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
        clock_drift_rate: 0.0,
    };
    let result = solve_gm_analytical_kernel(&coord_a, &coord_b, &body);
    match result.unwrap_err().0 {
        PhysicsErrorEnum::TopologyError(msg) => {
            assert!(msg.contains("Non-positive radial distance"));
        }
        e => panic!("expected TopologyError, got {:?}", e),
    }
}

// =============================================================================
// Error: insufficient effective radial separation (epsilon guard)
// =============================================================================

#[test]
fn test_error_insufficient_radial_separation() {
    let body = CentralBody::<f64>::new(EARTH_GM, EARTH_RADIUS_EQUATORIAL, 0.0);
    // Two coords at *identical* radius and same colatitude — the denominator
    // (1/r_eff_a − 1/r_eff_b) vanishes and the epsilon guard fires.
    let coord_a = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [2.93e7, 0.0, 0.0],
        [0.0, 3650.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        EARTH_GM,
        2.93e7,
        3650.0,
        [2.93e7, 0.0, 0.0],
        [0.0, 3650.0, 0.0],
        &body,
    );

    let result = solve_gm_analytical_kernel(&coord_a, &coord_b, &body);
    match result.unwrap_err().0 {
        PhysicsErrorEnum::TopologyError(msg) => {
            assert!(msg.contains("Insufficient"));
        }
        e => panic!("expected TopologyError, got {:?}", e),
    }
}

// =============================================================================
// Sign convention check
// =============================================================================

#[test]
fn test_higher_altitude_clock_drifts_higher() {
    // Forward-modelled drift_b at higher altitude (b) should be MORE positive
    // (less-negative) than drift_a deep in the well. This confirms the kernel's
    // sign convention: clock_drift_rate ≡ dτ/dt − 1, negative deeper in the well.
    let body = CentralBody::<f64>::new(EARTH_GM, EARTH_RADIUS_EQUATORIAL, 0.0);
    let coord_a = build_coord(
        EARTH_GM,
        2.0e7,
        4000.0,
        [2.0e7, 0.0, 0.0],
        [0.0, 4000.0, 0.0],
        &body,
    );
    let coord_b = build_coord(
        EARTH_GM,
        4.0e7,
        3000.0,
        [4.0e7, 0.0, 0.0],
        [0.0, 3000.0, 0.0],
        &body,
    );

    assert!(coord_b.clock_drift_rate > coord_a.clock_drift_rate);
    // And the round-trip still recovers GM cleanly.
    let recovered = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();
    assert_relative(recovered, EARTH_GM, RELATIVE_TOLERANCE);
}

// =============================================================================
// The separation guard is relative to the resolution of the scalar type
// =============================================================================

#[test]
fn test_laboratory_height_difference_is_accepted() {
    // Two clocks 1 mm apart at the Earth's surface: 1/r differs by 1.6e-10 relative, far above
    // rounding. The drift difference is g*h/c^2.
    let body = CentralBody::<f64>::new(EARTH_GM, 6.378e6, 0.0);
    let (r, h) = (6.378e6, 1.0e-3);
    let low = build_coord(EARTH_GM, r, 0.0, [r, 0.0, 0.0], [0.0; 3], &body);
    let mut high = build_coord(EARTH_GM, r + h, 0.0, [r + h, 0.0, 0.0], [0.0; 3], &body);
    let g = EARTH_GM / (r * r);
    high.clock_drift_rate = low.clock_drift_rate + g * h / SPEED_OF_LIGHT.powi(2);
    let gm = solve_gm_analytical_kernel(&low, &high, &body).unwrap();
    assert_relative(gm, EARTH_GM, 1e-5);
}

#[test]
fn test_separation_is_judged_relative_to_the_radius() {
    // Radii a factor of two apart are well separated whatever the length unit: at 1e21 m the
    // difference of 1/r is 5e-22.
    let body = CentralBody::<f64>::new(1e30, 1.0, 0.0);
    let (ra, rb) = (1.0e21, 2.0e21);
    let a = build_coord(1e30, ra, 0.0, [ra, 0.0, 0.0], [0.0; 3], &body);
    let b = build_coord(1e30, rb, 0.0, [rb, 0.0, 0.0], [0.0; 3], &body);
    assert_relative(
        solve_gm_analytical_kernel(&a, &b, &body).unwrap(),
        1e30,
        1e-12,
    );

    // Neighbouring f32 radii differ by rounding only, though 1/r_a - 1/r_b is 2e-15.
    let body = CentralBody::<f32>::new(EARTH_GM as f32, 6.378e6, 0.0);
    let coord = |r: f32| SpaceTimeCoordinate::<f32> {
        timestamp: 0,
        sat_id: 0,
        r_m: r,
        v_ms: 0.0,
        clock_bias_s: 0.0,
        position: [r, 0.0, 0.0],
        velocity: [0.0; 3],
        clock_drift_rate: 0.0,
    };
    let r = 7.0e6f32;
    let err = solve_gm_analytical_kernel(&coord(r), &coord(r.next_up()), &body).unwrap_err();
    assert!(matches!(err.0, PhysicsErrorEnum::TopologyError(_)), "{err}");
}

#[test]
fn test_error_non_finite_inputs() {
    let body = CentralBody::<f64>::new(EARTH_GM, 6.378e6, 0.0);
    let a = build_coord(EARTH_GM, 2.0e7, 4e3, [2.0e7, 0.0, 0.0], [0.0; 3], &body);
    let b = build_coord(EARTH_GM, 4.0e7, 3e3, [4.0e7, 0.0, 0.0], [0.0; 3], &body);
    // The clocks at a finite distance and at infinity give a finite quotient.
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for slot in 0..6 {
            let (mut bad, mut bad_body) = (b, body);
            match slot {
                0 => bad.r_m = value,
                1 => bad.v_ms = value,
                2 => bad.clock_drift_rate = value,
                3 => bad.position[2] = value,
                4 => bad_body.j2 = value,
                _ => bad_body.equatorial_radius_m = value,
            }
            for (first, second) in [(&a, &bad), (&bad, &a)] {
                let err = solve_gm_analytical_kernel(first, second, &bad_body).unwrap_err();
                assert!(
                    matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)),
                    "slot {slot} = {value}: {err}"
                );
            }
        }
    }
}

// =============================================================================
// Forward-mode autodiff sensitivity — the kernel runs over `Dual<f64>`
// =============================================================================
//
// Because `solve_gm_analytical_kernel` and its `CentralBody` / `SpaceTimeCoordinate`
// inputs are bounded on `Real + Div` rather than `RealField`, the dual number flows
// straight through and carries `∂GM/∂input` in its `ε` channel. We seed one input as
// `Dual::variable`, run the kernel once, and check the derivative against a central
// finite difference of the plain-`f64` kernel.

/// Build a `SpaceTimeCoordinate<Dual<f64>>` whose real fields are constant duals,
/// except `clock_drift_rate`, which becomes the differentiation seed when `seed_drift`.
fn dual_coord(
    r: f64,
    v: f64,
    z: f64,
    drift: f64,
    seed_drift: bool,
) -> SpaceTimeCoordinate<Dual<f64>> {
    SpaceTimeCoordinate {
        timestamp: 0,
        sat_id: 0,
        r_m: Dual::constant(r),
        v_ms: Dual::constant(v),
        clock_bias_s: Dual::constant(0.0),
        position: [Dual::constant(0.0), Dual::constant(0.0), Dual::constant(z)],
        velocity: [
            Dual::constant(0.0),
            Dual::constant(0.0),
            Dual::constant(0.0),
        ],
        clock_drift_rate: if seed_drift {
            Dual::variable(drift)
        } else {
            Dual::constant(drift)
        },
    }
}

/// Plain-`f64` GM recovery for a fixed spherical scenario (J2 = 0), parameterised by
/// `coord_b.clock_drift_rate` — the finite-difference oracle for the sensitivity test.
fn gm_f64_vs_drift_b(drift_b: f64) -> f64 {
    let body = CentralBody::<f64>::new(EARTH_GM, 6.378e6, 0.0);
    let coord_a = SpaceTimeCoordinate::<f64> {
        timestamp: 0,
        sat_id: 0,
        r_m: 7.0e6,
        v_ms: 7500.0,
        clock_bias_s: 0.0,
        position: [0.0, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
        clock_drift_rate: -5.0e-10,
    };
    let coord_b = SpaceTimeCoordinate::<f64> {
        timestamp: 0,
        sat_id: 0,
        r_m: 2.6e7,
        v_ms: 3900.0,
        clock_bias_s: 0.0,
        position: [0.0, 0.0, 0.0],
        velocity: [0.0, 0.0, 0.0],
        clock_drift_rate: drift_b,
    };
    solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap()
}

#[test]
fn test_dual_recovers_value_and_clock_drift_sensitivity() {
    let drift_b = -1.5e-10;
    let body = CentralBody::<Dual<f64>>::new(
        Dual::constant(EARTH_GM),
        Dual::constant(6.378e6),
        Dual::constant(0.0),
    );
    let coord_a = dual_coord(7.0e6, 7500.0, 0.0, -5.0e-10, false);
    let coord_b = dual_coord(2.6e7, 3900.0, 0.0, drift_b, true); // seed ∂/∂drift_b

    let gm = solve_gm_analytical_kernel(&coord_a, &coord_b, &body).unwrap();

    // Real part equals the plain-f64 recovery — behavior is preserved.
    let expected = gm_f64_vs_drift_b(drift_b);
    assert!((gm.value() - expected).abs() / expected.abs() < 1e-12);

    // ε part equals ∂GM/∂drift_b, checked against a central finite difference.
    let h = 1.0e-15;
    let fd = (gm_f64_vs_drift_b(drift_b + h) - gm_f64_vs_drift_b(drift_b - h)) / (2.0 * h);
    let ad = gm.derivative();
    assert!(
        (ad - fd).abs() / fd.abs() < 1e-6,
        "autodiff sensitivity {ad} disagrees with finite difference {fd}"
    );
}
