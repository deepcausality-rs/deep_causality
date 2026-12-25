/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Additional coverage for lattice gauge field operations:
//! - smearing dimension guard (D <= 1)
//! - empty-plane average-plaquette short circuit (count == 0)

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    LatticeComplex, LatticeGaugeField, SU3, SmearingParams, TopologyErrorEnum, U1,
};
use std::collections::HashMap;
use std::sync::Arc;

// ============================================================================
// Smearing: D <= 1 must be rejected.
// ============================================================================

#[test]
fn test_smear_rejects_one_dimensional_lattice() {
    let lattice = Arc::new(LatticeComplex::new([4], [true]));
    let field = LatticeGaugeField::<U1, 1, Complex<f64>, f64>::identity(lattice, 1.0);

    let params = SmearingParams::ape_default();
    let err = field
        .try_smear(&params)
        .expect_err("smearing requires D >= 2");
    match err.0 {
        TopologyErrorEnum::LatticeGaugeError(ref msg) => {
            assert!(msg.contains("D >= 2"), "unexpected message: {msg}");
        }
        ref other => panic!("expected LatticeGaugeError, got {:?}", other),
    }
}

// ============================================================================
// try_average_plaquette: with D == 1 there are no mu < nu planes, so the
// plaquette counter stays zero and the function returns 1.0.
// ============================================================================

#[test]
fn test_average_plaquette_no_planes_returns_one() {
    let lattice = Arc::new(LatticeComplex::new([4], [true]));
    let field = LatticeGaugeField::<U1, 1, Complex<f64>, f64>::identity(lattice, 1.0);

    let avg = field.try_average_plaquette().expect("average plaquette");
    assert!((avg - 1.0).abs() < 1e-12, "expected 1.0, got {avg}");
}

#[test]
fn test_average_plaquette_empty_lattice_returns_one() {
    // No sites at all -> count stays zero -> 1.0.
    let lattice = Arc::new(LatticeComplex::<2, f64>::new([0, 0], [false, false]));
    let links: HashMap<_, deep_causality_topology::LinkVariable<U1, Complex<f64>, f64>> =
        HashMap::new();
    let field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::from_links_unchecked(lattice, links, 1.0, ());

    let avg = field.try_average_plaquette().expect("average plaquette");
    assert!((avg - 1.0).abs() < 1e-12, "expected 1.0, got {avg}");
}

// ============================================================================
// APE smearing has to carry the plaquette toward 1.
//
// Smearing averages each link with the staples around it, which damps the
// short-wavelength noise and raises the average plaquette. The staple has to
// enter in the orientation of the link it is averaged with: `try_staple`
// returns the action-convention `V`, which runs from `n+mu` back to `n`, and
// adding that to `U_mu(n)` drives the link the other way and lowers the
// plaquette instead.
// ============================================================================

#[test]
fn test_ape_smearing_raises_the_average_plaquette() {
    let lattice = Arc::new(LatticeComplex::new([2, 2, 2, 2], [true; 4]));
    let mut rng = Xoshiro256::new();
    let mut field =
        LatticeGaugeField::<SU3, 4, Complex<f64>, f64>::try_random(lattice, 6.0, &mut rng)
            .expect("random SU(3) field");

    // Smearing acts on the ordering a configuration already carries, so the field needs some
    // before the measurement discriminates: a hot start sits near zero and stays there whichever
    // orientation the staple enters in.
    for _ in 0..10 {
        field.try_metropolis_sweep(0.2, &mut rng).expect("sweep");
    }

    let rough = field.try_average_plaquette().expect("plaquette");
    let smeared = field
        .try_smear(&SmearingParams::ape_default())
        .expect("smeared field")
        .try_average_plaquette()
        .expect("smeared plaquette");

    assert!(
        smeared > rough + 0.2,
        "one APE step moved the plaquette from {rough} to {smeared}"
    );
}
