/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{PDG_PARTICLES, ParticleData, pdg_lookup, pdg_mass};

// =============================================================================
// ParticleData::new constructor + accessor coverage
// =============================================================================

#[test]
fn test_particle_data_new_and_accessors() {
    // Exercises the const constructor body (all field assignments) plus every
    // accessor, including spin() which is otherwise unexercised.
    let p = ParticleData::new(2212, 0.938272081, 1.0, 0.5, "p");

    assert_eq!(p.pdg_id(), 2212);
    assert!((p.mass() - 0.938272081).abs() < 1e-12);
    assert!((p.charge() - 1.0).abs() < 1e-12);
    assert!((p.spin() - 0.5).abs() < 1e-12);
    assert_eq!(p.name(), "p");
}

#[test]
fn test_particle_data_new_const_context() {
    // Construct in a const context to confirm the `const fn` path compiles and
    // all fields are wired correctly for a spin-1 vector meson.
    const RHO: ParticleData = ParticleData::new(113, 0.77526, 0.0, 1.0, "rho0");

    assert_eq!(RHO.pdg_id(), 113);
    assert!((RHO.mass() - 0.77526).abs() < 1e-12);
    assert!((RHO.charge()).abs() < 1e-12);
    assert!((RHO.spin() - 1.0).abs() < 1e-12);
    assert_eq!(RHO.name(), "rho0");
}

#[test]
fn test_particle_data_spin_half_integer() {
    // Delta baryon: spin 3/2 — guards spin() returning a non-trivial value.
    let delta = ParticleData::new(2224, 1.232, 2.0, 1.5, "Delta++");
    assert!((delta.spin() - 1.5).abs() < 1e-12);
    assert!((delta.charge() - 2.0).abs() < 1e-12);
}

// =============================================================================
// The particle table against the PDG numbering scheme
// =============================================================================

/// Three times the charge of a hadron, from the quark digits n_q1 n_q2 n_q3 of its PDG id.
///
/// In a meson the heavier quark comes first; it is the quark if it is up-type (even digit) and
/// the antiquark if it is down-type (odd digit). A baryon holds three quarks.
fn three_charge(id: i32) -> i32 {
    let digits = id.abs();
    let quark = |place: i32| match digits / place % 10 {
        0 => 0,
        d if d % 2 == 0 => 2,
        _ => -1,
    };
    let positive = if digits / 1000 % 10 == 0 {
        let heavy_is_up_type = digits / 100 % 10 % 2 == 0;
        let difference = quark(100) - quark(10);
        if heavy_is_up_type {
            difference
        } else {
            -difference
        }
    } else {
        quark(1000) + quark(100) + quark(10)
    };
    positive * id.signum()
}

#[test]
fn test_pdg_table_charge_and_spin_follow_from_the_id() {
    for p in PDG_PARTICLES {
        let id = p.pdg_id();
        assert_eq!(
            p.charge() * 3.0,
            f64::from(three_charge(id)),
            "charge of {}",
            p.name()
        );
        // The last digit is 2J + 1. K0_L (130) and K0_S (310) are exceptions with J = 0.
        let spin = if matches!(id, 130 | 310) {
            0.0
        } else {
            f64::from(id.abs() % 10 - 1) / 2.0
        };
        assert_eq!(p.spin(), spin, "spin of {}", p.name());
        assert!(p.mass() > 0.0, "mass of {}", p.name());
    }
}

#[test]
fn test_pdg_table_ids_are_unique_and_antiparticles_match() {
    for p in PDG_PARTICLES {
        let same: Vec<_> = PDG_PARTICLES
            .iter()
            .filter(|q| q.pdg_id() == p.pdg_id())
            .collect();
        assert_eq!(same.len(), 1, "id {} occurs more than once", p.pdg_id());
        assert_eq!(pdg_lookup(p.pdg_id()), Some(p));
        assert_eq!(pdg_mass(p.pdg_id()), p.mass());

        if let Some(anti) = pdg_lookup(-p.pdg_id()) {
            assert_eq!(anti.mass(), p.mass(), "{} and {}", p.name(), anti.name());
            assert_eq!(
                anti.charge(),
                -p.charge(),
                "{} and {}",
                p.name(),
                anti.name()
            );
        } else {
            assert_eq!(
                p.charge(),
                0.0,
                "{} is charged and lacks an antiparticle",
                p.name()
            );
        }
    }
    assert_eq!(pdg_lookup(99_999), None);
    assert_eq!(pdg_mass(99_999), 0.0);
}

#[test]
fn test_pdg_table_masses_are_the_published_ones() {
    // Mass column in GeV of the PDG table mass_width_2024.txt (Review of Particle Physics 2024).
    let published = [
        (211, 0.13957039),
        (111, 0.1349768),
        (321, 0.493677),
        (311, 0.497611),
        (130, 0.497611),
        (310, 0.497611),
        (221, 0.547862),
        (331, 0.95778),
        (411, 1.86966),
        (421, 1.86484),
        (431, 1.96835),
        (511, 5.27972),
        (521, 5.27941),
        (113, 0.77526),
        (213, 0.77511),
        (223, 0.78266),
        (333, 1.019461),
        (313, 0.89555),
        (323, 0.89167),
        (443, 3.0969),
        (553, 9.4604),
        (2212, 0.93827208816),
        (2112, 0.9395654205),
        (3122, 1.115683),
        (3222, 1.18937),
        (3212, 1.192642),
        (3112, 1.197449),
        (3322, 1.31486),
        (3312, 1.32171),
        (2224, 1.232),
        (2214, 1.232),
        (2114, 1.232),
        (1114, 1.232),
        (3334, 1.67245),
        (4122, 2.28646),
    ];
    for (id, mass) in published {
        assert_eq!(pdg_mass(id), mass, "{id}");
    }
    // The antiparticles repeat these masses.
    let particles = PDG_PARTICLES.iter().filter(|p| p.pdg_id() > 0).count();
    assert_eq!(particles, published.len());
}
