/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The cohesive `ReentryNavEngine` (B1 KS nominal + B2 error-state filter + B3 carried clock): coasting
//! follows the exact Kepler orbit and stays on the KS constraint manifold; the carried relativistic clock
//! accumulates a `τ`-offset distinct from coordinate time (the two-clock separation); and a returning
//! position fix reacquires while the trajectory stays a valid bound orbit.

use deep_causality_cfd::{InsErrorState, NavFilter, Quaternion, ReentryNavEngine};
use deep_causality_physics::{EARTH_GM, KsPropagator};

fn quat_norm(q: Quaternion<f64>) -> f64 {
    (q.w * q.w + q.x * q.x + q.y * q.y + q.z * q.z).sqrt()
}

fn vec_norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn state_3d() -> ([f64; 3], [f64; 3]) {
    ([7.0e6, 1.0e6, 2.0e6], [-1.0e3, 6.5e3, 3.0e3])
}

fn engine() -> ReentryNavEngine<f64> {
    let (r0, v0) = state_3d();
    let filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; 17]).unwrap();
    ReentryNavEngine::new(r0, v0, EARTH_GM, filter)
}

fn n3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn coast_follows_kepler_and_stays_on_manifold() {
    // Zero aero, no correction ⇒ the nominal is the exact KS drift; N steps of dt compose (semigroup)
    // to propagate(N·dt) to round-off, and the state stays a bound orbit (the B2 constraint manifold).
    let (r0, v0) = state_3d();
    let reference = KsPropagator::from_state(r0, v0, EARTH_GM).unwrap();
    let mut eng = engine();
    let dt = 5.0;
    let steps = 40usize;
    let q = [0.0; 17];
    for _ in 0..steps {
        eng.predict(dt, [0.0; 3], [0.0; 3], q).unwrap();
        assert!(
            eng.is_on_orbit_manifold(),
            "stays on the KS constraint manifold"
        );
    }
    let (rp, _vp) = reference.propagate(dt * steps as f64).unwrap();
    assert!(
        n3(eng.position(), rp) < 1e-3,
        "coast follows the exact Kepler orbit: {}",
        n3(eng.position(), rp)
    );
}

#[test]
fn carried_clock_offset_is_relativistic_and_distinct_from_coordinate_time() {
    let mut eng = engine();
    let dt = 1.0;
    for _ in 0..300 {
        eng.predict(dt, [0.0; 3], [0.0; 3], [0.0; 17]).unwrap();
    }
    let tau = eng.carried_clock_offset();
    let t = eng.elapsed_time();
    assert!((t - 300.0).abs() < 1e-9, "coordinate time accumulates: {t}");
    // The relativistic offset is non-zero but ~1e-9·t in magnitude — a different clock, not `t`.
    assert!(tau.abs() > 0.0, "a relativistic offset accumulates");
    assert!(
        tau.abs() < 1e-4 && tau.abs() < 1e-6 * t.max(1.0) * 1.0e3,
        "τ-offset is the tiny relativistic correction, not coordinate time: τ={tau}, t={t}"
    );
}

#[test]
fn velocity_and_filter_accessors_track_the_engine_state() {
    // `velocity()` returns the nominal velocity (changed by the KS drift), `filter()` exposes the
    // error-state filter whose position variance matches the engine's witness.
    let (_r0, v0) = state_3d();
    let mut eng = engine();
    assert_eq!(eng.velocity(), v0, "initial velocity mirrors the seed");
    // The filter accessor is consistent with the engine's variance witness.
    assert!(
        (eng.filter().position_variance() - eng.position_variance()).abs() < 1e-12,
        "filter() variance matches the engine witness"
    );

    let dt = 2.0;
    for _ in 0..10 {
        eng.predict(dt, [0.0; 3], [0.0; 3], [0.0; 17]).unwrap();
    }
    // Coasting on the KS orbit changes the velocity away from the seed.
    assert!(
        n3(eng.velocity(), v0) > 0.0,
        "the KS drift advanced the nominal velocity"
    );
    // After coasting, the two variance readings still agree (same underlying filter).
    assert!(
        (eng.filter().position_variance() - eng.position_variance()).abs() < 1e-12,
        "filter() stays consistent after predict"
    );
}

#[test]
fn position_fix_reacquires_and_stays_on_orbit() {
    let mut eng = engine();
    let dt = 1.0;
    let q = [1.0e-2; 17]; // inflate uncertainty during the coast
    for _ in 0..120 {
        eng.predict(dt, [0.0; 3], [0.0; 3], q).unwrap();
    }
    let var_before = eng.position_variance();
    assert!(
        var_before > 1.0,
        "uncertainty grew in the coast: {var_before}"
    );

    // A returning fix 10 m off the nominal x. With the large accumulated variance the gain is near 1,
    // so the nominal snaps toward the fix and the variance collapses.
    let p = eng.position();
    let measured = [p[0] + 10.0, p[1], p[2]];
    eng.correct_position(measured, 0.01).unwrap();

    assert!(
        (eng.position()[0] - measured[0]).abs() < 1.0,
        "the fix reacquires the nominal: {} vs {}",
        eng.position()[0],
        measured[0]
    );
    assert!(
        eng.position_variance() < var_before * 0.5,
        "the fix collapses the uncertainty: {var_before} -> {}",
        eng.position_variance()
    );
    assert!(
        eng.is_on_orbit_manifold(),
        "the corrected state is still a valid bound orbit (B2 projection holds)"
    );
}

// ── The attitude-error lifecycle (design D4, option a): estimate → inject → reset ─────────────────

#[test]
fn a_fix_injects_the_attitude_error_into_the_nominal_then_resets_it() {
    // Seed a gyro bias so the coast grows a real attitude error while the nominal (sensed rate ω̂ = 0)
    // stays at identity. A fix must inject that error into the nominal — the nominal rotates away from
    // identity — and only then zero the attitude block. This is the invariant the spec states: the
    // reset is legitimate because the estimate was transferred, not discarded.
    let (r0, v0) = state_3d();
    let seeded = InsErrorState::<f64>::from_biases([0.0; 3], [2.0e-3, -1.0e-3, 5.0e-4]);
    let filter = NavFilter::new(seeded, [1.0; 17]).unwrap();
    let mut eng = ReentryNavEngine::new(r0, v0, EARTH_GM, filter);
    let dt = 1.0;
    for _ in 0..50 {
        eng.predict(dt, [0.0; 3], [0.0; 3], [1.0e-6; 17]).unwrap();
    }
    let dpsi = eng.filter().state().attitude_error();
    assert!(
        vec_norm(dpsi) > 1.0e-3,
        "the coast grew a real attitude error: |δψ| = {}",
        vec_norm(dpsi)
    );
    assert_eq!(
        eng.attitude(),
        Quaternion::<f64>::identity(),
        "the nominal stayed at identity through the coast (ω̂ = 0)"
    );

    let p = eng.position();
    eng.correct_position([p[0] + 5.0, p[1], p[2]], 1.0).unwrap();

    assert_ne!(
        eng.attitude(),
        Quaternion::<f64>::identity(),
        "the fix injected the attitude error into the nominal"
    );
    assert_eq!(
        eng.filter().state().attitude_error(),
        [0.0; 3],
        "the attitude error was reset only after it was injected"
    );
}

#[test]
fn repeated_fixes_keep_correcting_the_nominal_rather_than_claiming_free_confidence() {
    // With a standing gyro bias, every predict grows an attitude error and every fix injects it into the
    // nominal before resetting. Over many cycles the nominal keeps being corrected (it rotates steadily
    // away from identity), so the covariance reductions the fixes take are matched by applied
    // corrections — not claimed for free, and the error never accumulates unbounded.
    let (r0, v0) = state_3d();
    let seeded = InsErrorState::<f64>::from_biases([0.0; 3], [1.0e-3, 0.0, 0.0]);
    let filter = NavFilter::new(seeded, [1.0; 17]).unwrap();
    let mut eng = ReentryNavEngine::new(r0, v0, EARTH_GM, filter);
    let dt = 1.0;
    let mut max_reset_error = 0.0f64;
    for _ in 0..100 {
        eng.predict(dt, [0.0; 3], [0.0; 3], [1.0e-6; 17]).unwrap();
        let p = eng.position();
        eng.correct_position([p[0], p[1], p[2]], 1.0).unwrap();
        // The attitude error is reset (bounded, not accumulating) after each injected fix.
        max_reset_error = max_reset_error.max(vec_norm(eng.filter().state().attitude_error()));
    }
    assert!(
        max_reset_error < 1.0e-9,
        "the attitude error is reset after each fix, never accumulating: max {max_reset_error}"
    );
    // The nominal has been steadily corrected — the injected corrections are real, not free confidence.
    assert!(
        quat_norm(eng.attitude()) > 0.0 && eng.attitude() != Quaternion::<f64>::identity(),
        "the nominal attitude was corrected by the injected fixes"
    );
    assert!(
        (quat_norm(eng.attitude()) - 1.0).abs() < 1.0e-12,
        "the corrected nominal stays a unit quaternion"
    );
}

#[test]
fn a_zero_rate_leaves_the_nominal_exactly_at_identity() {
    // No sensed rotation ⇒ the nominal attitude is exactly identity across the whole march, so C(q) = I
    // and the numbers reduce to the Tier-A model (this is why the point-mass examples are unchanged).
    let mut eng = engine();
    let dt = 0.5;
    for _ in 0..1000 {
        eng.predict(dt, [1.0, -2.0, 0.5], [0.0; 3], [1.0e-6; 17])
            .unwrap();
    }
    assert_eq!(
        eng.attitude(),
        Quaternion::<f64>::identity(),
        "a zero gyro input leaves the nominal exactly unchanged"
    );
}

#[test]
fn a_nonzero_rate_integrates_and_stays_normalised_across_a_long_march() {
    // A steady body rate rotates the nominal; over a long march the quaternion must stay unit — the one
    // integration-drift hazard option (a) introduces, guarded by the per-step normalise.
    let mut eng = engine();
    let dt = 0.01;
    let omega = [0.3, -0.1, 0.2];
    for _ in 0..5000 {
        eng.predict(dt, [0.0; 3], omega, [1.0e-9; 17]).unwrap();
    }
    assert_ne!(
        eng.attitude(),
        Quaternion::<f64>::identity(),
        "a nonzero sensed rate rotated the nominal"
    );
    assert!(
        (quat_norm(eng.attitude()) - 1.0).abs() < 1.0e-9,
        "the quaternion stays normalised across a long rotating march: {}",
        quat_norm(eng.attitude())
    );
}

// ── Predict atomicity: a failed step advances nothing ─────────────────────────────────────────────

#[test]
fn a_failed_predict_advances_no_part_of_the_engine_and_never_double_integrates() {
    // An unbound state (energy ≥ 0) makes `ks_strang_step` refuse: only ellipses lift onto the KS
    // manifold. The attitude integration runs before that refusal, so it is the field at risk — a
    // caller that retries the step would integrate the same gyro sample twice, and the nominal heading
    // would walk forward once per failed attempt while position, velocity, filter and clock stood
    // still. Every field must be exactly where it started, however many times the step is retried.
    let filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; 17]).unwrap();
    let mut eng = ReentryNavEngine::new([7.0e6, 0.0, 0.0], [0.0, 2.0e4, 0.0], EARTH_GM, filter);
    let pos_before = eng.position();
    let vel_before = eng.velocity();
    let var_before = eng.position_variance();
    let omega = [0.4, -0.2, 0.1]; // a real body rate: a leaked integration is visible in the quaternion

    for attempt in 0..5 {
        assert!(
            eng.predict(0.5, [0.0; 3], omega, [1.0e-6; 17]).is_err(),
            "an unbound nominal cannot be propagated (attempt {attempt})"
        );
        assert_eq!(
            eng.attitude(),
            Quaternion::<f64>::identity(),
            "the gyro was not integrated by the failed step (attempt {attempt})"
        );
        assert_eq!(eng.position(), pos_before, "position untouched");
        assert_eq!(eng.velocity(), vel_before, "velocity untouched");
        assert_eq!(eng.position_variance(), var_before, "covariance untouched");
        assert_eq!(eng.elapsed_time(), 0.0, "no time elapsed on a failed step");
        assert_eq!(eng.carried_clock_offset(), 0.0, "no clock accumulated");
    }
}

#[test]
fn a_predict_the_filter_refuses_leaves_the_nominal_untouched() {
    // The other refusal on the predict path: a negative process-noise spectral density. The nominal
    // and the clock must not advance behind a step the filter would not take.
    let mut eng = engine();
    eng.predict(1.0, [0.0; 3], [0.0; 3], [1.0e-6; 17]).unwrap();
    let pos_before = eng.position();
    let vel_before = eng.velocity();
    let var_before = eng.position_variance();
    let tau_before = eng.carried_clock_offset();
    let elapsed_before = eng.elapsed_time();

    let mut q = [1.0e-6f64; 17];
    q[4] = -1.0;
    assert!(
        eng.predict(1.0, [0.0; 3], [0.1, 0.0, 0.0], q).is_err(),
        "a negative spectral density must be refused"
    );
    assert_eq!(
        eng.attitude(),
        Quaternion::<f64>::identity(),
        "the gyro was not integrated by the refused step"
    );
    assert_eq!(eng.position(), pos_before);
    assert_eq!(eng.velocity(), vel_before);
    assert_eq!(eng.position_variance(), var_before);
    assert_eq!(eng.carried_clock_offset(), tau_before);
    assert_eq!(eng.elapsed_time(), elapsed_before);

    // And the engine still runs: the refusal was a rejection, not a corruption.
    eng.predict(1.0, [0.0; 3], [0.0; 3], [1.0e-6; 17]).unwrap();
    assert!(eng.elapsed_time() > elapsed_before);
}

#[test]
fn a_non_finite_fix_is_refused_and_rolls_the_engine_back() {
    // A garbage sensor fix (a NaN axis) must be refused end-to-end: correct_position propagates the
    // rejection and rolls the filter back, and the nominal position/velocity/attitude are left untouched
    // — the caller learns the fix was not folded rather than being handed a NaN-poisoned state.
    let mut eng = engine();
    let dt = 1.0;
    for _ in 0..20 {
        eng.predict(dt, [0.0; 3], [0.0; 3], [1.0e-4; 17]).unwrap();
    }
    let pos_before = eng.position();
    let vel_before = eng.velocity();
    let att_before = eng.attitude();
    let var_before = eng.position_variance();

    let p = eng.position();
    let bad = [f64::NAN, p[1], p[2]];
    assert!(
        eng.correct_position(bad, 4.0).is_err(),
        "a non-finite fix must be refused"
    );
    assert_eq!(
        eng.position(),
        pos_before,
        "position untouched after a refused fix"
    );
    assert_eq!(
        eng.velocity(),
        vel_before,
        "velocity untouched after a refused fix"
    );
    assert_eq!(
        eng.attitude(),
        att_before,
        "attitude untouched after a refused fix"
    );
    assert_eq!(
        eng.position_variance(),
        var_before,
        "covariance rolled back after a refused fix"
    );
    // A subsequent valid fix still folds — the engine was not poisoned.
    let p = eng.position();
    eng.correct_position([p[0] + 2.0, p[1], p[2]], 4.0).unwrap();
    assert!(
        eng.position_variance() < var_before,
        "a valid fix still collapses the variance"
    );
}

// ── Closed forms and conventions ──────────────────────────────────────────────────────────────────

#[test]
fn the_clock_offset_of_a_circular_orbit_is_three_halves_of_the_potential() {
    // On a circular orbit v² = GM/r, so dτ/dt − 1 = −(3/2)·GM/(r·c²).
    // For r = 7000 km that is −9.503 658e-10, or −2.851 097e-7 s in 300 s.
    let r = 7.0e6;
    let filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; 17]).unwrap();
    let v = (EARTH_GM / r).sqrt();
    let mut eng = ReentryNavEngine::new([r, 0.0, 0.0], [0.0, v, 0.0], EARTH_GM, filter);
    for _ in 0..600 {
        eng.predict(0.5, [0.0; 3], [0.0; 3], [0.0; 17]).unwrap();
    }
    let c = 299_792_458.0f64;
    let expected = -1.5 * EARTH_GM / (r * c * c) * 300.0;
    let tau = eng.carried_clock_offset();
    assert!((tau / expected - 1.0).abs() < 1e-9, "{tau} vs {expected}");
    assert!((tau + 2.851_097e-7).abs() < 1e-12, "{tau}");
}

#[test]
fn successive_body_rates_compose_in_the_body_frame() {
    // A quarter turn about body z, then one about the new body x: C = Rz·Rx, whose columns are the body
    // axes in the navigation frame. The quaternion is (½, ½, ½, ½). The reverse order would flip y.
    let quarter = core::f64::consts::FRAC_PI_2;
    let mut eng = engine();
    eng.predict(1.0, [0.0; 3], [0.0, 0.0, quarter], [0.0; 17])
        .unwrap();
    eng.predict(0.5, [0.0; 3], [2.0 * quarter, 0.0, 0.0], [0.0; 17])
        .unwrap();
    let q = eng.attitude();
    for part in [q.w, q.x, q.y, q.z] {
        assert!((part - 0.5).abs() < 1e-14, "{q:?}");
    }
}

#[test]
fn the_nominal_and_the_filter_take_the_force_in_the_navigation_frame() {
    // With a navigation-frame force f, the nominal gains f dt and the velocity error grows by
    // -(f x psi) dt, whatever the attitude. Here f = (10, 0, 0), dt = 1 s and the body is turned 90
    // degrees about z, so d(v_y)/d(psi_z) = +10 and d(v_z)/d(psi_y) = -10.
    let (r0, v0) = state_3d();
    let p0 = 1.0e-6;
    let half = core::f64::consts::FRAC_1_SQRT_2;
    let at = |force: [f64; 3]| {
        let filter = NavFilter::new(InsErrorState::<f64>::zero(), [p0; 17]).unwrap();
        let turned = Quaternion::new(half, 0.0, 0.0, half);
        let mut eng = ReentryNavEngine::restore(r0, v0, EARTH_GM, filter, turned, 0.0, 0.0);
        eng.predict(1.0, force, [0.0; 3], [0.0; 17]).unwrap();
        eng
    };
    let (coast, pushed) = (at([0.0; 3]), at([10.0, 0.0, 0.0]));

    let want_dv = [10.0, 0.0, 0.0];
    let p = pushed.filter().covariance();
    let want = [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [0.0, -10.0, 0.0]];
    for i in 0..3 {
        // The gravity gradient turns the two half kicks by about 1e-6 of their size.
        let dv = pushed.velocity()[i] - coast.velocity()[i];
        assert!((dv - want_dv[i]).abs() < 1e-4, "dv[{i}] = {dv}");
        for j in 0..3 {
            let got = p[3 + i][6 + j] / p0;
            assert!((got - want[i][j]).abs() < 1e-9, "[{i}][{j}]: {got}");
        }
    }
}

#[test]
fn a_fix_injects_position_velocity_and_attitude() {
    // The three folds are repeated on a copy of the filter, and the estimate they give is applied by
    // hand: additively to position and velocity, and as a left-multiplied rotation to the attitude.
    let mut eng = engine();
    let rate = [0.02, -0.01, 0.03];
    for _ in 0..20 {
        eng.predict(1.0, [4.0, -2.0, 1.0], rate, [1.0e-4; 17])
            .unwrap();
    }
    let (p, v, q) = (eng.position(), eng.velocity(), eng.attitude());
    let offset = [6.0, -3.0, 2.0];
    let mut filter = eng.filter().clone();
    for (i, z) in offset.into_iter().enumerate() {
        let mut h = [0.0; 17];
        h[i] = 1.0;
        filter.update_scalar(h, z, 4.0).unwrap();
    }
    let est = *filter.state();
    let fix = core::array::from_fn(|i| p[i] + offset[i]);
    eng.correct_position(fix, 4.0).unwrap();

    let dpsi = est.attitude_error();
    assert!(vec_norm(dpsi) > 1e-3, "the fix must observe a tilt");
    for i in 0..3 {
        assert!((eng.position()[i] - p[i] - est.position_error()[i]).abs() < 1e-8);
        assert!((eng.velocity()[i] - v[i] - est.velocity_error()[i]).abs() < 1e-11);
    }
    let want = Quaternion::from_axis_angle(dpsi, vec_norm(dpsi)) * q;
    let got = eng.attitude();
    for (a, b) in [
        (got.w, want.w),
        (got.x, want.x),
        (got.y, want.y),
        (got.z, want.z),
    ] {
        assert!((a - b).abs() < 1e-13, "{got:?} vs {want:?}");
    }
}

#[test]
fn a_non_finite_angular_rate_is_refused_and_leaves_the_engine_untouched() {
    for bad in [f64::NAN, f64::INFINITY] {
        let mut eng = engine();
        // One accepted step first, so that the clocks are not zero.
        eng.predict(1.0, [1.0, 0.0, 0.0], [0.0; 3], [0.0; 17])
            .unwrap();
        let before = (eng.position(), eng.velocity(), eng.attitude());
        let covariance = *eng.filter().covariance();
        let state = *eng.filter().state();
        let clocks = (eng.carried_clock_offset(), eng.elapsed_time());
        assert!(clocks.0 != 0.0 && clocks.1 == 1.0);
        let result = eng.predict(1.0, [1.0, 0.0, 0.0], [0.0, bad, 0.0], [0.0; 17]);
        assert!(result.is_err(), "ω = {bad}");
        assert_eq!((eng.position(), eng.velocity(), eng.attitude()), before);
        assert_eq!(eng.filter().covariance(), &covariance);
        assert_eq!(eng.filter().state(), &state);
        assert_eq!((eng.carried_clock_offset(), eng.elapsed_time()), clocks);
    }
}

#[test]
fn restore_reproduces_the_engine() {
    let mut eng = engine();
    for _ in 0..5 {
        eng.predict(1.0, [1.0, 2.0, 3.0], [0.01, 0.02, 0.03], [1e-6; 17])
            .unwrap();
    }
    let mut copy = ReentryNavEngine::restore(
        eng.position(),
        eng.velocity(),
        eng.gm(),
        eng.filter().clone(),
        eng.attitude(),
        eng.carried_clock_offset(),
        eng.elapsed_time(),
    );
    for e in [&mut eng, &mut copy] {
        e.predict(1.0, [1.0, 2.0, 3.0], [0.01, 0.02, 0.03], [1e-6; 17])
            .unwrap();
    }
    assert_eq!(copy.position(), eng.position());
    assert_eq!(copy.velocity(), eng.velocity());
    assert_eq!(copy.attitude(), eng.attitude());
    assert_eq!(copy.filter().covariance(), eng.filter().covariance());
    assert_eq!(copy.carried_clock_offset(), eng.carried_clock_offset());
    assert_eq!(copy.elapsed_time(), 6.0);
}

#[test]
fn a_nominal_above_escape_speed_is_not_on_the_orbit_manifold() {
    // At r = 7000 km the escape speed √(2GM/r) is 10 672 m/s.
    let filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; 17]).unwrap();
    let at = |v| ReentryNavEngine::new([7.0e6, 0.0, 0.0], [0.0, v, 0.0], EARTH_GM, filter.clone());
    assert!(at(10_600.0).is_on_orbit_manifold());
    assert!(!at(10_750.0).is_on_orbit_manifold());
}
