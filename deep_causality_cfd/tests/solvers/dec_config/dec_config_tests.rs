/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the DEC NS type-state config builder: the optional knobs, the validated getters, and
//! every `build()` rejection branch. The marching cases only ever exercise the happy path
//! (`viscosity → time_step → build`), so the validation and the optional tuners are covered here.

use deep_causality_cfd::{CfdConfigBuilder, DecNsConfig};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, HodgeDecomposeOptions, LatticeComplex, Manifold,
};

#[test]
fn test_minimal_build_succeeds_and_getters_read_back() {
    let config = CfdConfigBuilder::dec_ns()
        .viscosity(0.1_f64)
        .time_step(0.01)
        .build()
        .expect("valid minimal config");
    assert_eq!(config.nu(), 0.1);
    assert_eq!(config.dt(), 0.01);
    // The CG options getter returns the default projection options.
    let _opts: &HodgeDecomposeOptions<f64> = config.cg_options();
}

#[test]
fn test_all_optional_knobs_build() {
    let config = CfdConfigBuilder::dec_ns()
        .viscosity(0.05_f64)
        .time_step(0.02)
        .cg_options(HodgeDecomposeOptions::default())
        .cfl_factors(0.8, 0.7)
        .warm_start()
        .staircase_noslip()
        .spectral_diffusion()
        .build()
        .expect("all optional knobs are valid");
    assert_eq!(config.nu(), 0.05);
    assert_eq!(config.dt(), 0.02);
    // The owned config is Clone + Debug.
    let cloned = config.clone();
    assert_eq!(cloned.dt(), 0.02);
    assert!(format!("{config:?}").contains("DecNsConfig"));
}

#[test]
fn test_materialize_applies_warm_start_and_staircase_flags() {
    // Materializing a config that opts into warm start and the staircase no-slip drives those
    // application branches. On a periodic torus (no immersed body) staircase is a no-op, but the
    // materialized solver still constructs and reports its configuration.
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_torus(6);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<2, f64> = CubicalReggeGeometry::unit();
    let manifold = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let config = CfdConfigBuilder::dec_ns()
        .viscosity(0.05_f64)
        .time_step(0.02)
        .warm_start()
        .staircase_noslip()
        .build()
        .expect("valid config");

    let solver = config
        .materialize_with_zones(&manifold, ())
        .expect("materialization must succeed");
    assert_eq!(solver.nu(), 0.05);
    assert_eq!(solver.dt(), 0.02);
}

#[test]
fn test_non_finite_viscosity_is_numerical_instability() {
    let err = CfdConfigBuilder::dec_ns()
        .viscosity(f64::NAN)
        .time_step(0.01)
        .build()
        .expect_err("NaN viscosity rejected");
    assert!(matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)));
}

#[test]
fn test_negative_viscosity_breaks_invariant() {
    let err = CfdConfigBuilder::dec_ns()
        .viscosity(-0.1_f64)
        .time_step(0.01)
        .build()
        .expect_err("negative viscosity rejected");
    assert!(matches!(
        err.0,
        PhysicsErrorEnum::PhysicalInvariantBroken(_)
    ));
}

#[test]
fn test_non_positive_time_step_breaks_invariant() {
    for bad_dt in [0.0_f64, -0.01, f64::INFINITY] {
        let err = CfdConfigBuilder::dec_ns()
            .viscosity(0.1_f64)
            .time_step(bad_dt)
            .build()
            .expect_err(&format!("dt {bad_dt} should be rejected"));
        assert!(matches!(
            err.0,
            PhysicsErrorEnum::PhysicalInvariantBroken(_)
        ));
    }
}

#[test]
fn test_non_positive_cfl_factor_breaks_invariant() {
    // Advective factor not positive.
    let err = CfdConfigBuilder::dec_ns()
        .viscosity(0.1_f64)
        .time_step(0.01)
        .cfl_factors(0.0, 0.9)
        .build()
        .expect_err("zero advective CFL rejected");
    assert!(matches!(
        err.0,
        PhysicsErrorEnum::PhysicalInvariantBroken(_)
    ));

    // Diffusive factor not finite.
    let err = CfdConfigBuilder::dec_ns()
        .viscosity(0.1_f64)
        .time_step(0.01)
        .cfl_factors(0.9, f64::NAN)
        .build()
        .expect_err("NaN diffusive CFL rejected");
    assert!(matches!(
        err.0,
        PhysicsErrorEnum::PhysicalInvariantBroken(_)
    ));
}

/// Every knob reaches the materialized solver: the CFL factors reject a step the defaults accept, a
/// one-iteration CG budget fails on a walled lattice, and the spectral option is refused there.
#[test]
fn the_configured_knobs_reach_the_solver() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::new([6, 6], [true, false]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let manifold =
        Manifold::from_cubical_with_metric(lattice, data, CubicalReggeGeometry::unit(), 0);
    let ready = || {
        CfdConfigBuilder::dec_ns()
            .viscosity(0.05_f64)
            .time_step(0.4)
    };
    let n0 = manifold.complex().num_cells(0);
    let vertex: Vec<f64> = (0..2 * n0).map(|i| ((i * 7) % 5) as f64 * 0.1).collect();
    let vertex = CausalTensor::new(vertex, vec![2 * n0]).unwrap();
    // One seed from the default configuration, so a failure comes from the step.
    let state = ready()
        .build()
        .unwrap()
        .materialize_with_zones(&manifold, ())
        .unwrap()
        .seed_from_vertex_vectors(&vertex)
        .unwrap();
    let step = |config: DecNsConfig<f64>| {
        let solver = config.materialize_with_zones(&manifold, ()).unwrap();
        solver.step(&state).map(|_| ())
    };
    assert!(step(ready().build().unwrap()).is_ok());
    for (advective, diffusive, limit) in [(0.01, 0.9, "advective"), (0.9, 0.01, "diffusive")] {
        let config = ready().cfl_factors(advective, diffusive).build().unwrap();
        let err = step(config).unwrap_err();
        assert!(err.to_string().contains(limit), "{err}");
    }
    let starved = HodgeDecomposeOptions {
        tolerance: None,
        max_iterations: Some(1),
    };
    let config = ready().cg_options(starved).build().unwrap();
    assert_eq!(config.cg_options().max_iterations, Some(1));
    let err = step(config).unwrap_err();
    assert!(err.to_string().contains("projection"), "{err}");
    let spectral = ready().spectral_diffusion().build().unwrap();
    assert!(spectral.materialize_with_zones(&manifold, ()).is_err());
}
