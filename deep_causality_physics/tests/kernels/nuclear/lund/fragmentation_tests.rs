/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    FourMomentum, Hadron, LundParameters, PhysicsError, PhysicsErrorEnum,
    lund_string_fragmentation_kernel, pdg_lookup, pdg_mass,
};
use deep_causality_rand::Xoshiro256;

type Endpoints = ([f64; 4], [f64; 4]);

fn four_momentum<R: RealField + FromPrimitive>(p: [f64; 4]) -> FourMomentum<R> {
    let [e, px, py, pz] = p.map(|x| R::from_f64(x).unwrap());
    FourMomentum::new(e, px, py, pz)
}

fn components<R: RealField>(p: FourMomentum<R>) -> [f64; 4] {
    [p.e(), p.px(), p.py(), p.pz()].map(|x| x.to_f64().unwrap())
}

fn fragment<R: RealField + FromPrimitive>(
    (quark, antiquark): Endpoints,
    params: &LundParameters<R>,
    seed: u64,
) -> Result<Vec<Hadron<R>>, PhysicsError> {
    let string = (four_momentum(quark), four_momentum(antiquark));
    lund_string_fragmentation_kernel(&[string], params, &mut Xoshiro256::from_seed(seed))
}

/// Massless ends of the total energy `e`, back to back along the z-axis.
fn along_z(e: f64) -> Endpoints {
    let half = e / 2.0;
    ([half, 0.0, 0.0, half], [half, 0.0, 0.0, -half])
}

/// Strings at several energies: aligned, reversed, tilted, boosted along and across the axis,
/// and with ends of non-zero mass.
fn strings() -> Vec<Endpoints> {
    let mut strings: Vec<_> = [0.6, 2.0, 10.0, 100.0, 1000.0].map(along_z).into();
    strings.extend([
        ([50.0, 0.0, 0.0, -50.0], [50.0, 0.0, 0.0, 50.0]),
        ([50.0, 24.0, -32.0, 30.0], [50.0, -24.0, 32.0, -30.0]),
        ([80.0, 0.0, 0.0, 80.0], [20.0, 0.0, 0.0, -20.0]),
        ([50.0, 30.0, 0.0, 40.0], [20.0, -20.0, 0.0, 0.0]),
        ([5.0, 0.0, 3.0, -4.0], [5.0, 4.0, 3.0, 0.0]),
        ([50.0, 1.0, 0.5, 49.0], [50.0, -1.0, -0.5, -49.0]),
    ]);
    strings
}

fn check_conservation<R: RealField + FromPrimitive + Debug>() {
    let epsilon = R::epsilon().to_f64().unwrap().max(f64::EPSILON);
    let params = LundParameters::<R>::default();
    for (i, string) in strings().into_iter().enumerate() {
        let energy = string.0[0] + string.1[0];
        for seed in 0..50 {
            let hadrons = fragment(string, &params, seed).unwrap();
            assert!(hadrons.len() >= 2);
            let mut sum = [0.0; 4];
            for hadron in &hadrons {
                let p = components(hadron.momentum());
                let mass = pdg_mass(hadron.pdg_id());
                let shell = p[0] * p[0] - p[1] * p[1] - p[2] * p[2] - p[3] * p[3] - mass * mass;
                assert!(p[0] > 0.0, "string {i}, seed {seed}: {hadron:?}");
                assert!(
                    shell.abs() <= 8.0 * epsilon * p[0] * p[0],
                    "string {i}, seed {seed}: {hadron:?} is off its mass shell by {shell}"
                );
                sum = [0, 1, 2, 3].map(|k| sum[k] + p[k]);
            }
            for k in 0..4 {
                let error = sum[k] - string.0[k] - string.1[k];
                assert!(
                    error.abs() <= 16.0 * epsilon * energy,
                    "string {i}, seed {seed}, component {k}: {error} of {energy}"
                );
            }
        }
    }
}

#[test]
fn test_momentum_conservation_and_mass_shell_f64() {
    check_conservation::<f64>();
}

#[test]
fn test_momentum_conservation_and_mass_shell_f32() {
    check_conservation::<f32>();
}

#[test]
fn test_momentum_conservation_and_mass_shell_bfloat16() {
    check_conservation::<BFloat16>();
}

#[test]
fn test_momentum_conservation_and_mass_shell_float106() {
    check_conservation::<Float106>();
}

#[test]
fn test_float106_conserves_momentum_beyond_f64() {
    let params = LundParameters::<Float106>::default();
    let hadrons = fragment(along_z(100.0), &params, 4).unwrap();
    let error = hadrons.iter().fold(
        four_momentum::<Float106>([-100.0, 0.0, 0.0, 0.0]),
        |sum, h| sum + h.momentum(),
    );
    for component in components(error) {
        assert!(component.abs() < 1e-28, "{component}");
    }
}

/// Strangeness of a meson from its PDG id: +1 for K⁺ and K⁰, which hold an s̄.
fn strangeness(pdg_id: i32) -> i32 {
    match pdg_id.abs() {
        311 | 313 | 321 | 323 => pdg_id.signum(),
        _ => 0,
    }
}

#[test]
fn test_charge_strangeness_and_baryon_number_are_conserved() {
    let params = LundParameters::<f64>::default();
    let mut neutral_kaons = [0, 0];
    for seed in 0..500 {
        let hadrons = fragment(along_z(100.0), &params, seed).unwrap();
        let ids: Vec<i32> = hadrons.iter().map(|h| h.pdg_id()).collect();
        let charge: f64 = ids.iter().map(|&id| pdg_lookup(id).unwrap().charge()).sum();
        let strange: i32 = ids.iter().map(|&id| strangeness(id)).sum();
        assert_eq!(charge, 0.0, "seed {seed}: {ids:?}");
        assert_eq!(strange, 0, "seed {seed}: {ids:?}");
        assert!(ids.iter().all(|id| id.abs() < 1000), "{ids:?}");
        neutral_kaons[0] += ids.iter().filter(|&&id| id == 311).count();
        neutral_kaons[1] += ids.iter().filter(|&&id| id == -311).count();
    }
    assert!(neutral_kaons.iter().all(|&n| n > 0), "{neutral_kaons:?}");
}

#[test]
fn test_a_rotated_string_gives_the_rotated_hadrons() {
    // The axis is n = (0.48, -0.64, 0.6). Rotations keep the energy of each hadron and its
    // momentum along the quark.
    let params = LundParameters::<f64>::default();
    let tilted = ([50.0, 24.0, -32.0, 30.0], [50.0, -24.0, 32.0, -30.0]);
    for seed in 0..20 {
        let aligned = fragment(along_z(100.0), &params, seed).unwrap();
        let rotated = fragment(tilted, &params, seed).unwrap();
        assert_eq!(aligned.len(), rotated.len());
        for (a, r) in aligned.iter().zip(&rotated) {
            let [e, px, py, pz] = components(r.momentum());
            assert_eq!(a.pdg_id(), r.pdg_id());
            assert!((e - a.energy()).abs() < 1e-11);
            let along = 0.48 * px - 0.64 * py + 0.6 * pz;
            assert!((along - a.momentum().pz()).abs() < 1e-11);
        }
    }
}

#[test]
fn test_a_boosted_string_gives_the_boosted_hadrons() {
    // (80, +80) and (20, -20) are the ends (40, ±40) seen from a frame that moves at -0.6 c.
    let params = LundParameters::<f64>::default();
    let boosted = ([80.0, 0.0, 0.0, 80.0], [20.0, 0.0, 0.0, -20.0]);
    for seed in 0..20 {
        let rest = fragment(along_z(80.0), &params, seed).unwrap();
        let moving = fragment(boosted, &params, seed).unwrap();
        assert_eq!(rest.len(), moving.len());
        for (r, m) in rest.iter().zip(&moving) {
            assert_eq!(r.pdg_id(), m.pdg_id());
            let want = components(r.momentum().boost_z(-0.6));
            let got = components(m.momentum());
            for k in 0..4 {
                assert!(
                    (got[k] - want[k]).abs() < 1e-11,
                    "{got:?}, expected {want:?}"
                );
            }
        }
    }
}

#[test]
fn test_transverse_momentum_width() {
    // Every break gives each of its two mesons a kick with <kT²> = σ². The kicks of different
    // breaks are independent, so n mesons from n - 1 breaks sum to <Σ pT²> = 2 σ² (n - 1).
    let params = LundParameters::<f64>::default();
    let sigma_squared = params.sigma_pt() * params.sigma_pt();
    let (mut pt_squared, mut breaks) = (0.0, 0);
    for seed in 0..1000 {
        let hadrons = fragment(along_z(1000.0), &params, seed).unwrap();
        pt_squared += hadrons.iter().map(|h| h.pt() * h.pt()).sum::<f64>();
        breaks += hadrons.len() - 1;
    }
    let ratio = pt_squared / (2.0 * sigma_squared * breaks as f64);
    assert!((ratio - 1.0).abs() < 0.05, "{ratio}");
}

#[test]
fn test_multiplicity_grows_with_the_logarithm_of_the_energy() {
    // The rapidity range of a string grows as 2 ln W and fills with a constant density, so each
    // decade adds the same number of hadrons. The standard error of a mean is below 0.1.
    let params = LundParameters::<f64>::default();
    let mean = |energy: f64| {
        let count: usize = (0..1000)
            .map(|seed| fragment(along_z(energy), &params, seed).unwrap().len())
            .sum();
        count as f64 / 1000.0
    };
    let means = [1e2, 1e3, 1e4, 1e5].map(mean);
    let steps = [
        means[1] - means[0],
        means[2] - means[1],
        means[3] - means[2],
    ];
    for step in steps {
        assert!((step - steps[0]).abs() < 0.6, "{means:?}");
        assert!(step > 3.0, "{means:?}");
    }
}

#[test]
fn test_fragmentation_stops_at_the_minimum_invariant_mass() {
    // A string at or below the minimum mass decays into two hadrons, one far above does not.
    let params = LundParameters::new(1.0, 0.68, 0.98, 0.36, 0.3, 0.1, 0.5, 20.0);
    let mut count = 0;
    for seed in 0..100 {
        assert_eq!(fragment(along_z(20.0), &params, seed).unwrap().len(), 2);
        count += fragment(along_z(500.0), &params, seed).unwrap().len();
    }
    assert!(count > 300, "{count}");
}

#[test]
fn test_strings_are_fragmented_in_order() {
    let params = LundParameters::<f64>::default();
    let ends = |e| (four_momentum(along_z(e).0), four_momentum(along_z(e).1));
    let mut rng = Xoshiro256::from_seed(9);
    let both = lund_string_fragmentation_kernel(&[ends(10.0), ends(40.0)], &params, &mut rng);
    let mut rng = Xoshiro256::from_seed(9);
    let mut each = lund_string_fragmentation_kernel(&[ends(10.0)], &params, &mut rng).unwrap();
    each.extend(lund_string_fragmentation_kernel(&[ends(40.0)], &params, &mut rng).unwrap());
    assert_eq!(both.unwrap(), each);

    let none = lund_string_fragmentation_kernel::<f64, _>(&[], &params, &mut rng).unwrap();
    assert!(none.is_empty());
}

fn is_invariant_broken(result: Result<Vec<Hadron<f64>>, PhysicsError>) -> bool {
    matches!(
        result,
        Err(PhysicsError(PhysicsErrorEnum::PhysicalInvariantBroken(_)))
    )
}

fn is_unstable(result: Result<Vec<Hadron<f64>>, PhysicsError>) -> bool {
    matches!(
        result,
        Err(PhysicsError(PhysicsErrorEnum::NumericalInstability(_)))
    )
}

#[test]
fn test_a_string_too_light_for_two_pions_is_refused() {
    // Two π⁰ need 0.2699536 GeV.
    let params = LundParameters::default();
    for energy in [0.01, 0.2, 0.2699] {
        assert!(is_invariant_broken(fragment(along_z(energy), &params, 1)));
    }
    assert_eq!(fragment(along_z(0.29), &params, 1).unwrap().len(), 2);
}

#[test]
fn test_malformed_endpoints_are_refused() {
    let params = LundParameters::default();
    let good = [50.0, 0.0, 0.0, 50.0];
    for bad in [
        [0.0, 0.0, 0.0, 0.0],
        [-50.0, 0.0, 0.0, -50.0],
        [50.0, 0.0, 0.0, -51.0],
    ] {
        assert!(is_invariant_broken(fragment((good, bad), &params, 1)));
        assert!(is_invariant_broken(fragment((bad, good), &params, 1)));
    }
    for bad in [
        [f64::NAN, 0.0, 0.0, 0.0],
        [50.0, f64::NAN, 0.0, 0.0],
        [f64::INFINITY, 0.0, 0.0, 0.0],
        [1e200, 0.0, 0.0, -1e200],
    ] {
        assert!(is_unstable(fragment((good, bad), &params, 1)));
        assert!(is_unstable(fragment((bad, good), &params, 1)));
    }
}

#[test]
fn test_a_string_without_axis_or_resolved_mass_is_refused() {
    let params = LundParameters::default();
    // Two heavy ends at rest, and two that move together.
    for end in [[5.0, 0.0, 0.0, 0.0], [5.0, 0.0, 3.0, 0.0]] {
        assert!(is_invariant_broken(fragment((end, end), &params, 1)));
    }
    // Parallel massless ends form a string of mass zero.
    let end = [50.0, 0.0, 0.0, 50.0];
    assert!(is_unstable(fragment((end, end), &params, 1)));
}

#[test]
fn test_parameters_outside_their_range_are_refused() {
    let string = along_z(20.0);
    let good = [1.0, 0.68, 0.98, 0.36, 0.3, 0.1, 0.5, 0.5];
    let with = |index: usize, value: f64| {
        let mut p = good;
        p[index] = value;
        LundParameters::new(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7])
    };
    for index in [1, 2, 3, 4, 6, 7] {
        for value in [-0.1, f64::NAN, f64::INFINITY] {
            let params = with(index, value);
            assert!(
                is_invariant_broken(fragment(string, &params, 1)),
                "parameter {index} = {value}"
            );
        }
    }
    assert!(is_invariant_broken(fragment(string, &with(2, 0.0), 1)));
    assert!(is_invariant_broken(fragment(string, &with(6, 1.1), 1)));

    // The closed ends of the ranges are allowed.
    for (index, value) in [(1, 0.0), (3, 0.0), (4, 0.0), (6, 0.0), (6, 1.0), (7, 0.0)] {
        let hadrons = fragment(string, &with(index, value), 1).unwrap();
        let energy: f64 = hadrons.iter().map(|h| h.energy()).sum();
        assert!((energy - 20.0).abs() < 1e-12, "parameter {index} = {value}");
    }
}

#[test]
fn test_a_string_without_allowed_mesons_does_not_converge() {
    // With vector mesons only, a 1 GeV string cannot decay: two ρ need 1.55 GeV.
    let params = LundParameters::new(1.0, 0.68, 0.98, 0.36, 0.3, 0.1, 1.0, 0.5);
    assert!(matches!(
        fragment(along_z(1.0), &params, 1),
        Err(PhysicsError(PhysicsErrorEnum::NotConverged(_)))
    ));
}
