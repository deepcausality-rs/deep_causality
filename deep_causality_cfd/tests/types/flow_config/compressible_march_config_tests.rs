/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The compressible march config: the builder's required sections, the seed conversion, and the
//! descent schedule's table validation and interpolation.

use deep_causality_cfd::{
    AtmosphereRow, CfdConfigBuilder, DescentSchedule, MarchStop, PlumeImprint, QttObserve,
};
use deep_causality_tensor::Truncation;

fn rows() -> Vec<AtmosphereRow<f64>> {
    vec![
        AtmosphereRow {
            altitude_m: 30_000.0,
            n_tot: 8.0e23,
            temperature: 226.0,
            sound_speed: 301.0,
        },
        AtmosphereRow {
            altitude_m: 61_000.0,
            n_tot: 1.3e21,
            temperature: 250.0,
            sound_speed: 317.0,
        },
        AtmosphereRow {
            altitude_m: 90_000.0,
            n_tot: 7.0e19,
            temperature: 187.0,
            sound_speed: 274.0,
        },
    ]
}

/// The corridor's dimensional anchors as the builder takes them: `(t_ref, n_ref, u_ref)`.
const REFERENCE: (f64, f64, f64) = (8_044.0, 2.645e22, 376.0);

#[test]
fn schedule_rejects_short_or_unsorted_tables() {
    assert!(DescentSchedule::new(rows()[..1].to_vec(), 1.1).is_err());
    let mut unsorted = rows();
    unsorted.swap(0, 2);
    assert!(DescentSchedule::new(unsorted, 1.1).is_err());
    assert!(DescentSchedule::new(rows(), 1.1).is_ok());
}

#[test]
fn schedule_rejects_a_non_physical_gamma() {
    // The shock jump divides by gamma_eff - 1, so gamma at or below 1 must fail at build
    // time, not mid-run when the shock model is first evaluated.
    assert!(DescentSchedule::new(rows(), 1.0).is_err());
    assert!(DescentSchedule::new(rows(), 0.9).is_err());
    assert!(DescentSchedule::new(rows(), f64::NAN).is_err());
    assert!(DescentSchedule::new(rows(), f64::INFINITY).is_err());
    assert!(DescentSchedule::new(rows(), 1.1).is_ok(), "a valid gamma");
}

#[test]
fn schedule_rejects_non_positive_or_non_finite_rows() {
    // A zero temperature row later divides to an invalid Mach input.
    let mut zero_temperature = rows();
    zero_temperature[1].temperature = 0.0;
    assert!(DescentSchedule::new(zero_temperature, 1.1).is_err());

    let mut negative_density = rows();
    negative_density[0].n_tot = -1.0e20;
    assert!(DescentSchedule::new(negative_density, 1.1).is_err());

    let mut zero_sound_speed = rows();
    zero_sound_speed[2].sound_speed = 0.0;
    assert!(DescentSchedule::new(zero_sound_speed, 1.1).is_err());

    let mut nan_altitude = rows();
    nan_altitude[2].altitude_m = f64::NAN;
    assert!(DescentSchedule::new(nan_altitude, 1.1).is_err());

    assert!(DescentSchedule::new(rows(), 1.1).is_ok(), "a valid table");
}

#[test]
fn schedule_interpolates_and_clamps() {
    let s = DescentSchedule::new(rows(), 1.1).unwrap();

    // Clamped at both ends.
    assert_eq!(s.sample(10_000.0).n_tot, 8.0e23);
    assert_eq!(s.sample(200_000.0).n_tot, 7.0e19);

    // Midpoint of the 30-61 km segment: number density interpolates in its logarithm (the
    // geometric mean of the rows), temperature linearly.
    let mid = s.sample(45_500.0);
    let expected = (8.0e23_f64 * 1.3e21).sqrt();
    assert!((mid.n_tot - expected).abs() / expected < 1e-12);
    assert!((mid.temperature - 238.0).abs() < 1e-9);
    assert!((mid.sound_speed - 309.0).abs() < 1e-9);
}

#[test]
fn schedule_reproduces_an_exponential_layer_between_rows() {
    // An isothermal hydrostatic layer: n falls as exp(-z/H). Two rows two scale heights apart
    // must sample to exactly one e-fold at their midpoint; a linear interpolant would return
    // (1 + e^-2)/2 = 0.568 n0 there, 54 % above e^-1 = 0.368 n0.
    let n0 = 2.0e25_f64;
    let s = DescentSchedule::new(
        vec![
            AtmosphereRow {
                altitude_m: 0.0,
                n_tot: n0,
                temperature: 250.0,
                sound_speed: 317.0,
            },
            AtmosphereRow {
                altitude_m: 14_000.0,
                n_tot: n0 * (-2.0_f64).exp(),
                temperature: 250.0,
                sound_speed: 317.0,
            },
        ],
        1.1,
    )
    .unwrap();
    let mid = s.sample(7_000.0);
    let expected = n0 * (-1.0_f64).exp();
    assert!((mid.n_tot - expected).abs() / expected < 1e-12);
    let quarter = s.sample(3_500.0);
    let expected_q = n0 * (-0.5_f64).exp();
    assert!((quarter.n_tot - expected_q).abs() / expected_q < 1e-12);
    assert!((mid.temperature - 250.0).abs() < 1e-12);
}

#[test]
fn builder_requires_every_section_and_converts_the_seed() {
    let trunc = Truncation::<f64>::by_bond(16).unwrap();

    // Missing flight_dt fails.
    let missing = CfdConfigBuilder::compressible_march::<f64>("x")
        .grid(3, 3, 0.125, 0.125)
        .solver(0.002, 2.0, 1.1, trunc)
        .seed_fn(|_, _| (1.0, 0.1, 0.0, 1.0))
        .unwrap()
        .stop(MarchStop::Fixed(2))
        .reference(REFERENCE.0, REFERENCE.1, REFERENCE.2)
        .build();
    assert!(missing.is_err());

    // The full build succeeds and carries the sections.
    let cfg = CfdConfigBuilder::compressible_march::<f64>("descent")
        .grid(3, 3, 0.125, 0.125)
        .solver(0.002, 2.0, 1.1, trunc)
        .flight_dt(0.05)
        .seed_fn(|_, _| (1.0, 0.1, 0.0, 1.0))
        .unwrap()
        .stop(MarchStop::Fixed(2))
        .observe(QttObserve::default().electron_density())
        .schedule(DescentSchedule::new(rows(), 1.1).unwrap())
        .reference(REFERENCE.0, REFERENCE.1, REFERENCE.2)
        .build()
        .unwrap();
    assert_eq!(cfg.name(), "descent");
    assert_eq!(cfg.modes(), (3, 3));
    assert_eq!(cfg.dt_flight(), 0.05);
    assert!(cfg.schedule().is_some());
    assert_eq!(cfg.reference().t_ref(), 8_044.0);
}

#[test]
fn seed_fn_requires_grid_and_solver_first() {
    let err = CfdConfigBuilder::compressible_march::<f64>("seed_fn_ordering")
        .seed_fn(|_, _| (1.0, 0.0, 0.0, 1.0));
    assert!(err.is_err());
}

// ── PlumeImprint construction: the imprint spec validates its own geometry ──

/// The valid imprint's arguments, so each rejection test varies exactly one of them.
fn imprint_args() -> (f64, usize, f64, f64, f64, f64, [f64; 4], f64) {
    (0.05, 4, 0.72, 0.5, 1.0, 4.0, [1.0, -0.5, 0.0, 2.0], 0.002)
}

#[test]
fn imprint_construction_accepts_a_valid_spec() {
    let a = imprint_args();
    let spec = PlumeImprint::new(a.0, a.1, a.2, a.3, a.4, a.5, a.6, a.7).expect("valid spec");
    assert_eq!(spec.throttle_tolerance(), a.0);
    assert_eq!(spec.max_refreshes(), a.1);
    assert_eq!(spec.face_x(), a.2);
    assert_eq!(spec.axis_y(), a.3);
    assert_eq!(spec.smoothing_cells(), a.4);
    assert_eq!(spec.domain_m(), a.5);
    assert_eq!(spec.target(), a.6);
    assert_eq!(spec.eta(), a.7);
}

#[test]
fn imprint_construction_refuses_a_nonpositive_scale() {
    let a = imprint_args();
    // A zero tolerance would refresh the mask on every step.
    assert!(PlumeImprint::new(0.0, a.1, a.2, a.3, a.4, a.5, a.6, a.7).is_err());
    assert!(PlumeImprint::new(f64::NAN, a.1, a.2, a.3, a.4, a.5, a.6, a.7).is_err());
    // Smoothing skirt, domain width, and penalization strength are all positive scales.
    assert!(PlumeImprint::new(a.0, a.1, a.2, a.3, 0.0, a.5, a.6, a.7).is_err());
    assert!(PlumeImprint::new(a.0, a.1, a.2, a.3, a.4, -1.0, a.6, a.7).is_err());
    assert!(PlumeImprint::new(a.0, a.1, a.2, a.3, a.4, a.5, a.6, 0.0).is_err());
}

#[test]
fn imprint_construction_refuses_a_placement_off_the_unit_square() {
    let a = imprint_args();
    // The mask is built on the unit square, so a face or axis outside it places nothing.
    assert!(PlumeImprint::new(a.0, a.1, 1.5, a.3, a.4, a.5, a.6, a.7).is_err());
    assert!(PlumeImprint::new(a.0, a.1, -0.1, a.3, a.4, a.5, a.6, a.7).is_err());
    assert!(PlumeImprint::new(a.0, a.1, a.2, 1.5, a.4, a.5, a.6, a.7).is_err());
    assert!(PlumeImprint::new(a.0, a.1, a.2, f64::NAN, a.4, a.5, a.6, a.7).is_err());
}

#[test]
fn imprint_construction_refuses_a_nonphysical_target_state() {
    let a = imprint_args();
    // The marcher refuses a non-positive density the moment it sees one.
    assert!(PlumeImprint::new(a.0, a.1, a.2, a.3, a.4, a.5, [0.0, -0.5, 0.0, 2.0], a.7).is_err());
    assert!(PlumeImprint::new(a.0, a.1, a.2, a.3, a.4, a.5, [-1.0, -0.5, 0.0, 2.0], a.7).is_err());
    // Every component must be finite.
    assert!(
        PlumeImprint::new(a.0, a.1, a.2, a.3, a.4, a.5, [1.0, f64::NAN, 0.0, 2.0], a.7).is_err()
    );
}

// ── Refused settings ──

/// The scalar settings of a descent case: `[dx, dy, dt_solver, s_ref, dt_flight, t_ref, n_ref,
/// u_ref, tol, constant, radius, rebuild_tol]`.
fn descent_case_builds(a: [f64; 12], strip_cols: usize) -> bool {
    let trunc = Truncation::<f64>::by_bond(16).unwrap();
    let schedule = DescentSchedule::new(rows(), 1.1)
        .unwrap()
        .with_reference_radius(a[10])
        .with_rebuild_tolerance(a[11])
        .with_strip_cols(strip_cols);
    CfdConfigBuilder::compressible_march::<f64>("settings")
        .grid(3, 2, a[0], a[1])
        .solver(a[2], a[3], 1.1, trunc)
        .flight_dt(a[4])
        .seed_fn(|_, _| (1.0, 0.1, 0.0, 1.0))
        .unwrap()
        .stop(MarchStop::Steady {
            tol: a[8],
            max_steps: 5,
        })
        .reference(a[5], a[6], a[7])
        .publish_constant("mass", a[9])
        .schedule(schedule)
        .build()
        .is_ok()
}

#[test]
fn build_refuses_each_unusable_setting() {
    let valid = [
        0.125, 0.25, 0.002, 2.0, 0.05, 8_044.0, 2.645e22, 376.0, 1e-8, 1_000.0, 6.371e6, 0.2,
    ];
    assert!(descent_case_builds(valid, 2));
    assert!(!descent_case_builds(valid, 0), "an empty inflow strip");
    for i in 0..valid.len() {
        for x in [f64::NAN, f64::INFINITY] {
            let mut a = valid;
            a[i] = x;
            assert!(!descent_case_builds(a, 2), "setting {i} = {x}");
        }
        // The published constant is the one setting without a sign.
        let mut a = valid;
        a[i] = -a[i];
        assert_eq!(descent_case_builds(a, 2), i == 9, "setting {i} negated");
    }
}

#[test]
fn seed_fn_refuses_a_state_that_is_no_gas() {
    let nan = f64::NAN;
    let seeded = |gamma: f64, s: (f64, f64, f64, f64)| {
        CfdConfigBuilder::compressible_march::<f64>("seed")
            .grid(2, 2, 0.25, 0.25)
            .solver(0.002, 2.0, gamma, Truncation::by_bond(16).unwrap())
            .seed_fn(|_, _| s)
            .is_ok()
    };
    assert!(seeded(1.4, (1.0, 0.1, 0.0, 1.0)));
    for gamma in [1.0, 0.5, nan, f64::INFINITY] {
        assert!(!seeded(gamma, (1.0, 0.1, 0.0, 1.0)), "gamma = {gamma}");
    }
    for s in [
        (0.0, 0.1, 0.0, 1.0),
        (nan, 0.1, 0.0, 1.0),
        (1.0, nan, 0.0, 1.0),
        (1.0, 0.1, nan, 1.0),
        (1.0, 0.1, 0.0, 0.0),
        (1.0, 0.1, 0.0, -1.0),
        // Each primitive is finite; the momentum x, the momentum y and the energy are not.
        (1e200, 1e200, 0.0, 1.0),
        (1e200, 0.0, 1e200, 1.0),
        (1.0, 1e200, 0.0, 1.0),
        (1.0, 0.1, 0.0, f64::MAX),
    ] {
        assert!(!seeded(1.4, s), "{s:?}");
    }
}

#[test]
fn a_seed_from_another_grid_or_gamma_is_refused() {
    let trunc = Truncation::<f64>::by_bond(16).unwrap();
    let seeded = || {
        CfdConfigBuilder::compressible_march::<f64>("order")
            .grid(3, 2, 0.125, 0.25)
            .solver(0.002, 2.0, 1.4, trunc)
            .flight_dt(0.05)
            .stop(MarchStop::Fixed(1))
            .reference(REFERENCE.0, REFERENCE.1, REFERENCE.2)
            .seed_fn(|_, _| (1.0, 0.1, 0.0, 1.0))
            .unwrap()
    };
    assert!(seeded().build().is_ok());
    assert!(seeded().grid(2, 3, 0.25, 0.125).build().is_err());
    assert!(seeded().solver(0.002, 2.0, 1.1, trunc).build().is_err());
    // A change that leaves the seed valid is accepted.
    assert!(seeded().solver(0.001, 3.0, 1.4, trunc).build().is_ok());
}

#[test]
fn schedule_rejects_altitudes_with_an_overflowing_difference() {
    let mut wide = rows()[..2].to_vec();
    wide[0].altitude_m = -f64::MAX;
    wide[1].altitude_m = f64::MAX;
    assert!(DescentSchedule::new(wide, 1.1).is_err());
}
