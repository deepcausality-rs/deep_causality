/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `DecIncompressible` — the DEC-native incompressible Navier–Stokes regime as a
//! `FluidTheory`. It wraps a validated `DecNsRate` with the projection options; `FluidTheory::rate`
//! reads `ν` from the ambient (between Rk4 steps) and returns the projected, divergence-free rate.

use deep_causality_cfd::{Ambient, DecIncompressible, DecNsRate, FluidTheory, VelocityOneForm};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, HodgeDecomposeOptions, LatticeComplex, Manifold,
};

const NU: f64 = 0.01;

fn unit_manifold(n: usize) -> Manifold<LatticeComplex<2, f64>, f64> {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_torus(n);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<2, f64> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn zero_velocity(manifold: &Manifold<LatticeComplex<2, f64>, f64>) -> VelocityOneForm<f64> {
    let n1 = manifold.complex().num_cells(1);
    VelocityOneForm::new(
        CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap(),
        manifold,
    )
    .unwrap()
}

#[test]
fn test_new_and_rate_getter() {
    let manifold = unit_manifold(8);
    let rate = DecNsRate::new(&manifold, NU, None).unwrap();
    let theory = DecIncompressible::new(rate, HodgeDecomposeOptions::default());
    assert_eq!(theory.rate().nu(), NU);
}

#[test]
fn test_fluid_theory_rate_reads_nu_from_ambient() {
    let manifold = unit_manifold(8);
    let rate = DecNsRate::new(&manifold, NU, None).unwrap();
    let theory = DecIncompressible::new(rate, HodgeDecomposeOptions::default());

    let u = zero_velocity(&manifold);
    let ambient = Ambient::new(0.05_f64, 0.0, None);

    let result = FluidTheory::rate(&theory, &u, &ambient).expect("projected rate evaluates");

    // The ambient viscosity is read into the underlying rate (interior mutability between steps).
    assert_eq!(theory.rate().nu(), 0.05);
    // A divergence-free projection of the zero state is again the zero rate.
    for &c in result.as_tensor().as_slice() {
        assert!(c.abs() < 1e-12, "rate of rest should be zero, got {c}");
    }
}

#[test]
fn test_debug_impl() {
    let manifold = unit_manifold(4);
    let rate = DecNsRate::new(&manifold, NU, None).unwrap();
    let theory = DecIncompressible::new(rate, HodgeDecomposeOptions::default());
    assert!(format!("{theory:?}").contains("DecIncompressible"));
}

#[test]
fn test_fluid_theory_rate_is_the_projected_rate_at_the_ambient_viscosity() {
    // A shear wave u_x = sin(2πy/8) is divergence-free with (u·∇)u = 0, and an eigenvector of the
    // lattice Laplacian, so its rate is −ν·(2 sin(π/8))²·u. The construction viscosity must not appear.
    let manifold = unit_manifold(8);
    let k = core::f64::consts::TAU / 8.0;
    let edges: Vec<f64> = manifold
        .complex()
        .iter_cells(1)
        .map(|cell| {
            if cell.orientation().trailing_zeros() == 0 {
                (k * cell.position()[1] as f64).sin()
            } else {
                0.0
            }
        })
        .collect();
    let n1 = edges.len();
    let u = VelocityOneForm::new(
        CausalTensor::new(edges.clone(), vec![n1]).unwrap(),
        &manifold,
    )
    .unwrap();
    let rate = DecNsRate::new(&manifold, NU, None).unwrap();
    let theory = DecIncompressible::new(rate, HodgeDecomposeOptions::default());
    let result = FluidTheory::rate(&theory, &u, &Ambient::new(0.05, 0.0, None)).unwrap();
    let decay = 0.05 * (2.0 * (core::f64::consts::PI / 8.0).sin()).powi(2);
    for (got, u) in result.as_tensor().as_slice().iter().zip(&edges) {
        assert!((got + decay * u).abs() < 1e-10, "{got} vs {}", -decay * u);
    }
}

#[test]
fn test_fluid_theory_rate_refuses_an_invalid_ambient_viscosity() {
    let manifold = unit_manifold(4);
    let rate = DecNsRate::new(&manifold, NU, None).unwrap();
    let theory = DecIncompressible::new(rate, HodgeDecomposeOptions::default());
    let u = zero_velocity(&manifold);
    for bad in [-1e-3, f64::NAN, f64::INFINITY] {
        assert!(FluidTheory::rate(&theory, &u, &Ambient::new(bad, 0.0, None)).is_err());
        // The refused value is not stored.
        assert_eq!(theory.rate().nu(), NU);
    }
    assert!(FluidTheory::rate(&theory, &u, &Ambient::new(0.0, 0.0, None)).is_ok());
}
