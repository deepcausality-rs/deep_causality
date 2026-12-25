/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::FourMomentum;

#[test]
fn test_four_momentum_creation_and_accessors() {
    let p = FourMomentum::<f64>::new(10.0, 1.0, 2.0, 3.0);
    assert_eq!(p.e(), 10.0);
    assert_eq!(p.px(), 1.0);
    assert_eq!(p.py(), 2.0);
    assert_eq!(p.pz(), 3.0);
}

#[test]
fn test_four_momentum_at_rest() {
    let p = FourMomentum::<f64>::at_rest(5.0);
    assert_eq!(p.e(), 5.0);
    assert_eq!(p.invariant_mass(), 5.0);
    assert_eq!(p.momentum_magnitude(), 0.0);
}

#[test]
fn test_four_momentum_from_mass_and_momentum() {
    let mass = 3.0; // m=3
    let px = 4.0; // px=4
    let py = 0.0;
    let pz = 0.0;
    // E should be sqrt(3^2 + 4^2) = sqrt(9+16) = 5
    let p = FourMomentum::<f64>::from_mass_and_momentum(mass, px, py, pz);
    assert!((p.e() - 5.0).abs() < 1e-10);
    assert!((p.invariant_mass() - 3.0).abs() < 1e-10);
}

#[test]
fn test_four_momentum_math() {
    let p1 = FourMomentum::<f64>::new(10.0, 1.0, 0.0, 0.0);
    let p2 = FourMomentum::<f64>::new(5.0, -1.0, 0.0, 0.0);

    let p_sum = p1 + p2;
    assert_eq!(p_sum.e(), 15.0);
    assert_eq!(p_sum.px(), 0.0);

    let p_diff = p1 - p2;
    assert_eq!(p_diff.e(), 5.0);
    assert_eq!(p_diff.px(), 2.0);
}

#[test]
fn test_rapidity_and_pseudorapidity() {
    // E=10, pz=0 => rapidity = 0
    let p_rest = FourMomentum::<f64>::new(10.0, 1.0, 0.0, 0.0);
    assert_eq!(p_rest.rapidity(), 0.0);
    assert!(p_rest.pseudorapidity().abs() < 1e-10); // Check magnitude near zero

    // A particle along the beam axis: E = 10, pz = 8.
    //   y = (1/2) ln((E + pz)/(E - pz)) = (1/2) ln(18/2) = (1/2) ln 9 = ln 3
    // Asserting only `> 0.0` admitted any positive value, including one from a wrong formula.
    let p_boost = FourMomentum::<f64>::new(10.0, 0.0, 0.0, 8.0);
    assert!(
        (p_boost.rapidity() - 3.0_f64.ln()).abs() < 1e-10,
        "rapidity = {}, expected ln 3",
        p_boost.rapidity()
    );
    assert!(p_boost.rapidity() > 0.0);
}

#[test]
fn test_lightcone_coordinates() {
    let p = FourMomentum::<f64>::new(10.0, 0.0, 0.0, 5.0);
    assert_eq!(p.lightcone_plus(), 15.0); // 10+5
    assert_eq!(p.lightcone_minus(), 5.0); // 10-5
}

#[test]
fn test_boost_z() {
    let p = FourMomentum::<f64>::at_rest(1.0); // m=1, E=1, p=0
    let beta = 0.6; // gamma = 1/0.8 = 1.25

    // `boost_z(beta)` transforms into a frame moving at +beta along z, so a particle at rest in
    // the old frame moves at -beta in the new one:
    //   E'  = gamma (E - beta pz) = 1.25 (1 - 0)     = 1.25
    //   pz' = gamma (pz - beta E) = 1.25 (0 - 0.6)   = -0.75
    let p_boosted = p.boost_z(beta);

    assert!((p_boosted.e() - 1.25).abs() < 1e-10);
    assert!((p_boosted.pz() - -0.75).abs() < 1e-10);
    // Mass should be invariant
    assert!((p_boosted.invariant_mass() - 1.0).abs() < 1e-10);
}

#[test]
fn test_four_momentum_default() {
    // nuclear/mod.rs:172-179
    let p = FourMomentum::<f64>::default();
    assert_eq!(p.e(), 0.0);
    assert_eq!(p.px(), 0.0);
    assert_eq!(p.py(), 0.0);
    assert_eq!(p.pz(), 0.0);
}

#[test]
fn test_four_momentum_transverse_mass() {
    // nuclear/mod.rs:255-259. m^2 = E^2 - |p|^2; pt^2 = px^2 + py^2.
    // E=10, px=3, py=4, pz=0 => m^2 = 100 - 25 = 75, pt^2 = 25 => mT = sqrt(100) = 10.
    let p = FourMomentum::<f64>::new(10.0, 3.0, 4.0, 0.0);
    assert!((p.transverse_mass() - 10.0).abs() < 1e-10);
}

#[test]
fn test_four_momentum_phi() {
    // nuclear/mod.rs:272-274. phi = atan2(py, px); px=1, py=1 => pi/4.
    let p = FourMomentum::<f64>::new(2.0, 1.0, 1.0, 0.0);
    assert!((p.phi() - std::f64::consts::FRAC_PI_4).abs() < 1e-10);
}

/// `y = asinh(pz / mT)`, odd in pz and independent of the momentum unit.
#[test]
fn test_rapidity_is_odd_and_does_not_depend_on_the_momentum_unit() {
    for unit in [1e-12_f64, 1.0, 1e9] {
        for pz in [0.0_f64, 0.5, 40.0, -0.5, -40.0] {
            let (mass, px) = (0.938 * unit, 0.3 * unit);
            let p = FourMomentum::from_mass_and_momentum(mass, px, 0.0, pz * unit);
            let expected = (pz * unit / mass.hypot(px)).asinh();
            assert!(
                (p.rapidity() - expected).abs() < 1e-11,
                "unit {unit}, pz {pz}: {} vs {expected}",
                p.rapidity()
            );
        }
    }
}

#[test]
fn test_rapidity_at_and_beyond_the_light_cone() {
    assert_eq!(FourMomentum::new(0.0, 0.0, 0.0, 0.0).rapidity(), 0.0);
    assert_eq!(
        FourMomentum::new(5.0, 0.0, 0.0, 5.0).rapidity(),
        f64::INFINITY
    );
    assert_eq!(
        FourMomentum::new(5.0, 0.0, 0.0, -5.0).rapidity(),
        f64::NEG_INFINITY
    );
    assert!(
        FourMomentum::<f64>::new(4.0, 0.0, 0.0, 5.0)
            .rapidity()
            .is_nan()
    );
}

/// The sum or difference of two physical momenta can have a negative energy.
#[test]
fn test_rapidity_of_a_negative_energy() {
    // (E + pz) / (E - pz) = 4 / 6 and, with pz reversed, 6 / 4.
    let y = 0.5 * (4.0_f64 / 6.0).ln();
    assert!((FourMomentum::new(-5.0, 0.0, 0.0, 1.0).rapidity() - y).abs() < 1e-15);
    assert!((FourMomentum::new(-5.0, 0.0, 0.0, -1.0).rapidity() + y).abs() < 1e-15);
}

/// A proton at 7 TeV: f64 resolves its mass, f32 stores E = pz.
#[test]
fn test_rapidity_of_a_beam_proton() {
    let p = FourMomentum::from_mass_and_momentum(0.938_272_f64, 0.0, 0.0, 7000.0);
    assert!((p.rapidity() - (7000.0_f64 / 0.938_272).asinh()).abs() < 1e-7);
    let p = FourMomentum::from_mass_and_momentum(0.938_272_f32, 0.0, 0.0, 7000.0);
    assert_eq!(p.rapidity(), f32::INFINITY);
}

#[test]
fn test_four_momentum_pseudorapidity_near_zero_momentum() {
    // nuclear/mod.rs:297-298. |p| near zero => early return 0.
    let p = FourMomentum::<f64>::new(1.0, 0.0, 0.0, 0.0); // at rest, |p| = 0
    assert_eq!(p.pseudorapidity(), 0.0);
}

/// A momentum whose five squared components are all different.
fn generic_momentum() -> FourMomentum<f64> {
    FourMomentum::from_mass_and_momentum(1.5, 0.7, -1.1, 2.3)
}

#[test]
fn test_from_mass_and_momentum_uses_every_component() {
    let p = generic_momentum();
    // E^2 = 1.5^2 + 0.7^2 + 1.1^2 + 2.3^2 = 2.25 + 0.49 + 1.21 + 5.29 = 9.24
    assert!((p.e() * p.e() - 9.24).abs() < 1e-14);
    assert_eq!((p.px(), p.py(), p.pz()), (0.7, -1.1, 2.3));
    assert!((p.invariant_mass_squared() - 2.25).abs() < 1e-14);
    assert!((p.invariant_mass() - 1.5).abs() < 1e-14);
    // |p|^2 = 6.99, pT^2 = 1.70, mT^2 = 2.25 + 1.70 = 3.95
    assert!((p.momentum_magnitude().powi(2) - 6.99).abs() < 1e-14);
    assert!((p.transverse_momentum().powi(2) - 1.70).abs() < 1e-14);
    assert!((p.transverse_mass().powi(2) - 3.95).abs() < 1e-14);
}

#[test]
fn test_add_and_sub_act_on_every_component() {
    let a = FourMomentum::<f64>::new(10.0, 1.0, 2.0, 3.0);
    let b = FourMomentum::<f64>::new(4.0, 0.5, -0.25, 5.0);
    assert_eq!(a + b, FourMomentum::new(14.0, 1.5, 1.75, 8.0));
    assert_eq!(a - b, FourMomentum::new(6.0, 0.5, 2.25, -2.0));
}

#[test]
fn test_invariant_mass_of_a_spacelike_vector_is_zero() {
    let p = FourMomentum::<f64>::new(1.0, 2.0, 0.0, 0.0);
    assert_eq!(p.invariant_mass_squared(), -3.0);
    assert_eq!(p.invariant_mass(), 0.0);
}

#[test]
fn test_boost_z_is_a_lorentz_transformation() {
    let p = generic_momentum();
    let beta = 0.6_f64;
    let q = p.boost_z(beta);
    assert_eq!((q.px(), q.py()), (p.px(), p.py()));
    assert!((q.invariant_mass() - p.invariant_mass()).abs() < 1e-14);
    // Rapidity is additive under a boost, and the light-cone components scale by exp(∓atanh β).
    assert!((q.rapidity() - (p.rapidity() - beta.atanh())).abs() < 1e-14);
    assert!((q.lightcone_plus() - 0.5 * p.lightcone_plus()).abs() < 1e-14);
    assert!((q.lightcone_minus() - 2.0 * p.lightcone_minus()).abs() < 1e-14);
    let back = q.boost_z(-beta);
    assert!((back.e() - p.e()).abs() < 1e-14 && (back.pz() - p.pz()).abs() < 1e-14);
}

#[test]
fn test_boost_z_at_or_above_light_speed_is_not_finite() {
    for beta in [1.0, -1.0, 1.5] {
        let q = generic_momentum().boost_z(beta);
        assert!(!q.e().is_finite() && !q.pz().is_finite(), "beta = {beta}");
    }
}

#[test]
fn test_boost_z_keeps_its_precision_near_light_speed() {
    // For beta = 1 - 1/n a unit mass at rest gets E' = gamma = n / sqrt(2 n - 1) and
    // pz' = -beta gamma.
    let n = 134217728.0_f64; // 2^27
    let gamma = n / (2.0 * n - 1.0).sqrt();
    let beta = 1.0 - 1.0 / n;
    let q = FourMomentum::<f64>::at_rest(1.0).boost_z(beta);
    assert!((q.e() / gamma - 1.0).abs() < 1e-15);
    assert!((q.pz() / (-beta * gamma) - 1.0).abs() < 1e-15);

    // 8192 / sqrt(16383) = 64.00195
    let q = FourMomentum::<f32>::at_rest(1.0).boost_z(1.0 - 1.0 / 8192.0);
    assert!((q.e() - 64.00195).abs() < 2e-5, "E' = {}", q.e());
}

#[test]
fn test_mass_below_the_energy_resolution() {
    // m = 0.938272 GeV: E^2 eps is 1e-3 at 100 GeV and 6 at 7000 GeV in f32.
    let proton = |pz: f32| FourMomentum::<f32>::from_mass_and_momentum(0.938272, 0.0, 0.0, pz);
    assert!((proton(100.0).invariant_mass_squared() - 0.880354).abs() < 5e-3);
    assert!(proton(7000.0).invariant_mass_squared().abs() < 12.0);
}

#[test]
fn test_transverse_mass_of_a_massless_particle_near_the_beam_axis() {
    // mT = pT for m = 0. E^2 - |p|^2 rounds below -pT^2 here, so mT^2 must not be formed from it.
    let p = FourMomentum::<f64>::from_mass_and_momentum(
        0.0,
        -6.58952809313287e-07,
        6.817670282730591e-07,
        70.46870105077812,
    );
    assert!(p.invariant_mass_squared() + p.transverse_momentum().powi(2) < 0.0);
    // The energy resolves pT^2 / (2 E) = 6e-15 to one ulp of 70, which is 1.4e-14.
    assert!((0.0..1e-5).contains(&p.transverse_mass()));
    assert!(
        FourMomentum::<f64>::new(1.0, 0.0, 0.0, 2.0)
            .transverse_mass()
            .is_nan()
    );
}

/// `η = asinh(pz / pT)`, checked at transverse momentum 1 in both beam directions.
fn assert_pseudorapidity<R>(etas: &[f64], tol: f64)
where
    R: deep_causality_algebra::RealField + deep_causality_num::FromPrimitive + Into<f64>,
{
    let lift = |v: f64| R::from_f64(v).expect("lifts");
    for &eta in etas {
        for sign in [1.0, -1.0] {
            let p = FourMomentum::<R>::from_mass_and_momentum(
                R::zero(),
                lift(0.6),
                lift(0.8),
                lift(sign * eta.sinh()),
            );
            let got: f64 = p.pseudorapidity().into();
            assert!(
                (got - sign * eta).abs() <= tol * eta.max(1.0),
                "eta = {got}, expected {}",
                sign * eta
            );
        }
    }
}

#[test]
fn test_pseudorapidity_matches_asinh_up_to_the_far_forward_region() {
    assert_pseudorapidity::<f64>(&[0.0, 0.1, 1.0, 5.0, 10.0, 20.0], 1e-14);
    assert_pseudorapidity::<f32>(&[0.0, 0.1, 1.0, 5.0, 10.0, 12.0], 1e-6);
}

#[test]
fn test_pseudorapidity_does_not_depend_on_the_momentum_unit() {
    // The same direction in GeV and in units of 1e12 GeV.
    let gev = FourMomentum::<f64>::from_mass_and_momentum(0.0, 0.3, 0.4, 1.2);
    let scaled = FourMomentum::<f64>::from_mass_and_momentum(0.0, 0.3e-12, 0.4e-12, 1.2e-12);
    assert!((gev.pseudorapidity() - 5.0_f64.ln()).abs() < 1e-14); // ln((1.3 + 1.2) / 0.5)
    assert!((scaled.pseudorapidity() - gev.pseudorapidity()).abs() < 1e-14);
}

#[test]
fn test_pseudorapidity_along_the_beam_axis_is_infinite() {
    let forward = FourMomentum::<f64>::from_mass_and_momentum(1.0, 0.0, 0.0, 3.0);
    let backward = FourMomentum::<f64>::from_mass_and_momentum(1.0, 0.0, 0.0, -3.0);
    assert_eq!(forward.pseudorapidity(), f64::INFINITY);
    assert_eq!(backward.pseudorapidity(), f64::NEG_INFINITY);
}

#[test]
fn test_phi_covers_all_quadrants() {
    use std::f64::consts::FRAC_PI_4;
    for (px, py, phi) in [
        (-1.0, 1.0, 3.0 * FRAC_PI_4),
        (-1.0, -1.0, -3.0 * FRAC_PI_4),
        (1.0, -1.0, -FRAC_PI_4),
    ] {
        let p = FourMomentum::<f64>::new(2.0, px, py, 0.0);
        assert!((p.phi() - phi).abs() < 1e-15, "({px}, {py})");
    }
}
