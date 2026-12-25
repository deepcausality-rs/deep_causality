/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Exact two-body propagator (`TwoBodyPropagator`) — the constant-generator matrix-exponential Kepler core
//! validated in the Gap-3 FS-1 study. Tests cover exactness (round-off), conservation, and the rejections.

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive, ToPrimitive, lift};
use deep_causality_physics::{EARTH_GM, KsPropagator, PhysicsErrorEnum, TwoBodyPropagator};

fn leo() -> TwoBodyPropagator<f64> {
    // A bound, eccentric LEO-ish orbit (the FS-1 reference state).
    TwoBodyPropagator::from_state([7.0e6, 0.0], [1.0e3, 7.5e3], EARTH_GM).unwrap()
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

#[test]
fn elements_are_physical() {
    let orbit = leo();
    assert!(orbit.eccentricity() > 0.0 && orbit.eccentricity() < 1.0);
    assert!(orbit.semi_major_axis() > 7.0e6);
    assert!(orbit.mean_motion() > 0.0);
    assert!((orbit.gravitational_parameter() - EARTH_GM).abs() < 1.0);
    assert!(orbit.period().unwrap() > 0.0);
}

#[test]
fn epoch_state_is_recovered_at_dt_zero() {
    let orbit = leo();
    let (pos, vel) = orbit.propagate(0.0).unwrap();
    assert!(
        dist(pos, [7.0e6, 0.0]) < 1e-6,
        "position at dt=0 must be the epoch state"
    );
    assert!(
        dist(vel, [1.0e3, 7.5e3]) < 1e-9,
        "velocity at dt=0 must be the epoch state"
    );
}

#[test]
fn one_period_returns_to_start_to_round_off() {
    // The matrix-exponential core is exactly periodic: after one period the state returns to the epoch.
    let orbit = leo();
    let t = orbit.period().unwrap();
    let (pos, vel) = orbit.propagate(t).unwrap();
    let a = orbit.semi_major_axis();
    assert!(
        dist(pos, [7.0e6, 0.0]) / a < 1e-12,
        "one-period closure (position)"
    );
    assert!(
        dist(vel, [1.0e3, 7.5e3]) < 1e-6,
        "one-period closure (velocity)"
    );
}

#[test]
#[cfg_attr(miri, ignore)] // Miri's non-deterministic float emulation makes two identical propagate() calls diverge past 1e-9; test is correct under normal CI.
fn forward_then_backward_is_identity() {
    let orbit = leo();
    let dt = 1234.5;
    let (p1, _) = orbit.propagate(dt).unwrap();
    // Build a fresh orbit from the propagated state and step back; must recover the epoch.
    let (pf, vf) = orbit.propagate(dt).unwrap();
    let back = TwoBodyPropagator::from_state(pf, vf, EARTH_GM).unwrap();
    let (p0, _) = back.propagate(-dt).unwrap();
    assert!(dist(p1, pf) < 1e-9);
    assert!(
        dist(p0, [7.0e6, 0.0]) / orbit.semi_major_axis() < 1e-10,
        "round-trip identity"
    );
}

#[test]
fn energy_and_angular_momentum_conserved() {
    let orbit = leo();
    let e0 = {
        let r = 7.0e6;
        let v2 = 1.0e3 * 1.0e3 + 7.5e3 * 7.5e3;
        0.5 * v2 - EARTH_GM / r
    };
    let h0 = 7.0e6 * 7.5e3 - 0.0 * 1.0e3;
    for &dt in &[100.0, 1500.0, 3000.0, 5000.0] {
        let (p, v) = orbit.propagate(dt).unwrap();
        let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
        let v2 = v[0] * v[0] + v[1] * v[1];
        let e = 0.5 * v2 - EARTH_GM / r;
        let h = p[0] * v[1] - p[1] * v[0];
        assert!(
            (e - e0).abs() / e0.abs() < 1e-12,
            "energy conserved at dt={dt}"
        );
        assert!(
            (h - h0).abs() / h0.abs() < 1e-12,
            "angular momentum conserved at dt={dt}"
        );
    }
}

#[test]
fn period_matches_keplers_third_law() {
    let orbit = leo();
    let a = orbit.semi_major_axis();
    let t_expected = std::f64::consts::TAU * (a * a * a / EARTH_GM).sqrt();
    assert!((orbit.period().unwrap() - t_expected).abs() / t_expected < 1e-14);
}

#[test]
fn rejects_non_positive_gm() {
    assert!(
        matches!(
            TwoBodyPropagator::from_state([7.0e6, 0.0], [0.0, 7.5e3], 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            TwoBodyPropagator::from_state([7.0e6, 0.0], [0.0, 7.5e3], -1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn rejects_unbound_orbit() {
    // Escape-speed-plus state: energy ≥ 0 ⇒ not an ellipse.
    let v_esc = (2.0 * EARTH_GM / 7.0e6).sqrt();
    assert!(
        matches!(
            TwoBodyPropagator::from_state([7.0e6, 0.0], [0.0, v_esc * 1.2], EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn rejects_zero_radius() {
    assert!(
        matches!(
            TwoBodyPropagator::from_state([0.0, 0.0], [0.0, 7.5e3], EARTH_GM)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

/// A circular orbit of radius `r` and speed `√(GM/r)` moves uniformly: at angle `θ₀ ± n·t` with
/// `n = √(GM/r³)`. Starts at 60° so that neither coordinate is zero.
fn check_circular_orbit<R>(tolerance: f64)
where
    R: RealField + FromPrimitive + ToPrimitive,
{
    let (gm, r) = (4.0f64, 2.0f64);
    let speed = (gm / r).sqrt();
    let n = (gm / (r * r * r)).sqrt();
    let theta0 = std::f64::consts::FRAC_PI_3;
    for sense in [1.0f64, -1.0] {
        let state = |theta: f64| {
            (
                [r * theta.cos(), r * theta.sin()],
                [-sense * speed * theta.sin(), sense * speed * theta.cos()],
            )
        };
        let (p0, v0) = state(theta0);
        let orbit = TwoBodyPropagator::<R>::from_state(p0.map(lift), v0.map(lift), lift(gm))
            .expect("a circular orbit is bound");
        for t in [0.0f64, 0.5, 2.0, -1.25] {
            let (p, v) = orbit
                .propagate(lift(t))
                .expect("a circular orbit propagates");
            let (p_want, v_want) = state(theta0 + sense * n * t);
            for i in 0..2 {
                let (dp, dv) = (
                    p[i].to_f64().unwrap() - p_want[i],
                    v[i].to_f64().unwrap() - v_want[i],
                );
                assert!(
                    dp.abs() < tolerance * r && dv.abs() < tolerance * speed,
                    "sense {sense}, t = {t}, axis {i}: off by {dp:e}, {dv:e}"
                );
            }
        }
    }
}

#[test]
fn circular_orbit_moves_uniformly_in_both_senses() {
    check_circular_orbit::<f64>(1e-14);
    check_circular_orbit::<f32>(4e-6);
    check_circular_orbit::<Float106>(1e-14);
    check_circular_orbit::<BFloat16>(0.15);
}

#[test]
fn exactly_circular_state_has_zero_eccentricity_and_propagates() {
    let orbit = TwoBodyPropagator::from_state([1.0f64, 0.0], [0.0, 1.0], 1.0).unwrap();
    assert_eq!(orbit.eccentricity(), 0.0);
    let (p, v) = orbit.propagate(0.7).unwrap();
    assert!(dist(p, [0.7f64.cos(), 0.7f64.sin()]) < 1e-15);
    assert!(dist(v, [-(0.7f64.sin()), 0.7f64.cos()]) < 1e-15);
}

#[test]
fn clockwise_orbit_is_the_mirror_image_of_the_counter_clockwise_one() {
    // Newton's law is invariant under reflection in the x axis, which reverses the sense of motion.
    let (r0, v0) = ([6.0e6, 3.0e6], [-1.0e3, 7.5e3]);
    let ccw = TwoBodyPropagator::from_state(r0, v0, EARTH_GM).unwrap();
    let cw = TwoBodyPropagator::from_state([r0[0], -r0[1]], [v0[0], -v0[1]], EARTH_GM).unwrap();
    for dt in [0.0, 400.0, 2500.0, -900.0] {
        let (p, v) = ccw.propagate(dt).unwrap();
        let (pm, vm) = cw.propagate(dt).unwrap();
        assert!(dist(pm, [p[0], -p[1]]) < 1e-6, "position at dt = {dt}");
        assert!(dist(vm, [v[0], -v[1]]) < 1e-9, "velocity at dt = {dt}");
    }
}

#[test]
fn clockwise_orbit_agrees_with_the_ks_propagator() {
    let (r0, v0) = ([-5.0e6, 5.0e6], [4.0e3, 5.0e3]);
    assert!(r0[0] * v0[1] - r0[1] * v0[0] < 0.0, "fixture is clockwise");
    let planar = TwoBodyPropagator::from_state(r0, v0, EARTH_GM).unwrap();
    let ks = KsPropagator::from_state([r0[0], r0[1], 0.0], [v0[0], v0[1], 0.0], EARTH_GM).unwrap();
    for dt in [0.0, 300.0, 1500.0, 4000.0] {
        let (p, v) = planar.propagate(dt).unwrap();
        let (pk, vk) = ks.propagate(dt).unwrap();
        assert!(dist(p, [pk[0], pk[1]]) < 1e-5, "position at dt = {dt}");
        assert!(dist(v, [vk[0], vk[1]]) < 1e-8, "velocity at dt = {dt}");
    }
}

#[test]
fn epoch_near_an_apse_is_recovered_to_round_off() {
    // The cosine of the true anomaly is flat at both apses, so an inverse cosine keeps only half
    // the digits there.
    let (gm, a, e) = (1.0f64, 1.0f64, 0.4f64);
    for (r, tilt) in [(a * (1.0 - e), 1e-6), (a * (1.0 + e), 1e-6)] {
        let speed = (gm * (2.0 / r - 1.0 / a)).sqrt();
        let (r0, v0) = ([r, 0.0], [speed * tilt, speed]);
        let orbit = TwoBodyPropagator::from_state(r0, v0, gm).unwrap();
        let (p, v) = orbit.propagate(0.0).unwrap();
        assert!(
            dist(p, r0) < 1e-14,
            "r = {r}: position off by {}",
            dist(p, r0)
        );
        assert!(
            dist(v, v0) < 1e-14,
            "r = {r}: velocity off by {}",
            dist(v, v0)
        );
    }
}

#[test]
fn rejects_a_radial_state() {
    // Zero angular momentum is a degenerate ellipse with e = 1.
    let err = TwoBodyPropagator::from_state([7.0e6, 0.0], [-1.0e3, 0.0], EARTH_GM).unwrap_err();
    assert!(matches!(
        err.0,
        PhysicsErrorEnum::PhysicalInvariantBroken { .. }
    ));
}

#[test]
fn rejects_non_finite_inputs() {
    let state = [7.0e6, 0.0, 0.0, 7.5e3, EARTH_GM];
    for slot in 0..state.len() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut s = state;
            s[slot] = bad;
            let err = TwoBodyPropagator::from_state([s[0], s[1]], [s[2], s[3]], s[4]).unwrap_err();
            assert!(
                matches!(err.0, PhysicsErrorEnum::NumericalInstability { .. }),
                "slot {slot} = {bad}: {err}"
            );
        }
    }
    // Finite inputs whose square overflows.
    let err = TwoBodyPropagator::from_state([1.0f64, 0.0], [0.0, 1e200], 1.0).unwrap_err();
    assert!(matches!(
        err.0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

/// The root of `E - e sin E = m` for `m` in `[0, 2π)`, by bisection.
fn bisect_kepler(m: f64, e: f64) -> f64 {
    let (mut low, mut high) = (m - e, m + e);
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if mid - e * mid.sin() > m {
            high = mid;
        } else {
            low = mid;
        }
    }
    0.5 * (low + high)
}

/// Propagates unit orbits from periapsis over a dense set of phases.
fn check_eccentric_orbits<R>(tolerance: f64)
where
    R: RealField + FromPrimitive + ToPrimitive,
{
    for e in [0.98_f64, 0.99, 0.995, 0.999] {
        let start = 1.0 - e;
        let speed = ((1.0 + e) / (1.0 - e)).sqrt();
        let orbit = TwoBodyPropagator::from_state(
            [lift::<R>(start), R::zero()],
            [R::zero(), lift::<R>(speed)],
            R::one(),
        )
        .unwrap();
        // The elements the propagator uses, rounding included.
        let e = orbit.eccentricity().to_f64().unwrap();
        let a = orbit.semi_major_axis().to_f64().unwrap();
        let n = orbit.mean_motion().to_f64().unwrap();
        for i in 1..2000 {
            let dt = lift::<R>(core::f64::consts::TAU * f64::from(i) / 2000.0);
            let (p, _) = orbit
                .propagate(dt)
                .unwrap_or_else(|error| panic!("e = {e}, phase {i}: {error}"));
            let ea = bisect_kepler(n * dt.to_f64().unwrap(), e);
            let expected = [a * (ea.cos() - e), a * (1.0 - e * e).sqrt() * ea.sin()];
            let off = dist([p[0].to_f64().unwrap(), p[1].to_f64().unwrap()], expected);
            assert!(off < tolerance, "e = {e}, phase {i}: off by {off}");
        }
    }
}

#[test]
fn highly_eccentric_orbits_propagate_at_every_phase() {
    check_eccentric_orbits::<f64>(1e-11);
    check_eccentric_orbits::<f32>(5e-3);
    // The accuracy of `Float106` needs the Newton steps; bisection alone runs out of iterations.
    check_eccentric_orbits::<Float106>(1e-11);
}

#[test]
fn a_wide_orbit_moves_in_f32() {
    // The cube of the semi-major axis of Neptune and beyond is not finite in `f32`.
    let gm = 1.327_124_4e20_f64;
    let a = 7.6e12_f64;
    let speed = (gm / a).sqrt();
    let rate = speed / a;
    let quarter = core::f64::consts::FRAC_PI_2 / rate;

    let planar =
        TwoBodyPropagator::from_state([a as f32, 0.0], [0.0, speed as f32], gm as f32).unwrap();
    assert!((f64::from(planar.mean_motion()) / rate - 1.0).abs() < 1e-5);
    let (p, _) = planar.propagate(quarter as f32).unwrap();
    assert!(dist([f64::from(p[0]) / a, f64::from(p[1]) / a], [0.0, 1.0]) < 1e-4);

    let ks = KsPropagator::from_state([a as f32, 0.0, 0.0], [0.0, speed as f32, 0.0], gm as f32)
        .unwrap();
    assert!((f64::from(ks.mean_motion()) / rate - 1.0).abs() < 1e-5);
}

/// The star S2 around the black hole Sagittarius A*, of 4.3 million solar masses: `GM·a` is 8e40 and
/// overflows `f32`, while the state and the elements do not. The orbit in `f32` follows the one in `f64`.
#[test]
fn an_orbit_whose_gm_times_axis_overflows_f32_keeps_its_eccentricity() {
    let gm = 5.7e26f64;
    let (r0, v0) = ([1.0e14, 0.5e14], [-1.5e6, 1.5e6]);
    let wide = TwoBodyPropagator::from_state(r0, v0, gm).unwrap();
    let narrow =
        TwoBodyPropagator::from_state(r0.map(|x| x as f32), v0.map(|x| x as f32), gm as f32)
            .unwrap();
    assert!((gm * wide.semi_major_axis()) as f32 == f32::INFINITY);
    assert!((f64::from(narrow.eccentricity()) - wide.eccentricity()).abs() < 1e-5);
    for turn in [0.0, 0.2, 0.7] {
        let dt = turn * wide.period().unwrap();
        let (r, v) = wide.propagate(dt).unwrap();
        let (r32, v32) = narrow.propagate(dt as f32).unwrap();
        let size = wide.semi_major_axis();
        assert!(dist(r, r32.map(f64::from)) < 1e-4 * size, "turn {turn}");
        assert!(
            dist(v, v32.map(f64::from)) < 1e-4 * dist(v0, [0.0; 2]),
            "turn {turn}"
        );
    }
}

/// `a/GM` overflows, while the semi-minor axis is that of a circle.
#[test]
fn a_circular_orbit_whose_axis_over_gm_overflows_moves_uniformly() {
    let (gm, r) = (1e-155f64, 1e154f64);
    let speed = (gm / r).sqrt();
    let orbit = TwoBodyPropagator::from_state([r, 0.0], [0.0, speed], gm).unwrap();
    let dt = 1e308;
    let angle = speed / r * dt;
    let (p, _) = orbit.propagate(dt).unwrap();
    assert!((p[0] / r - angle.cos()).abs() < 1e-6, "{p:?}");
    assert!((p[1] / r - angle.sin()).abs() < 1e-6, "{p:?}");
}
