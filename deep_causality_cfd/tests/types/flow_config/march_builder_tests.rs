/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `MarchConfigBuilder::build` validation — the required-piece error paths the marching
//! cases never hit (they always supply both a mesh and a solver).

use deep_causality_cfd::{CfdConfigBuilder, Mesh, Observe};
use deep_causality_physics::PhysicsErrorEnum;

#[test]
fn test_build_requires_a_mesh() {
    let solver = CfdConfigBuilder::dec_ns()
        .viscosity(0.1)
        .time_step(0.01)
        .build()
        .expect("valid solver config");
    // `MarchConfig` is not `Debug`, so the error is destructured directly.
    let Err(err) = CfdConfigBuilder::march::<2, f64>("no-mesh")
        .solver(solver)
        .build()
    else {
        panic!("a missing mesh must be a build error");
    };
    assert!(matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)));
}

#[test]
fn test_build_requires_a_solver() {
    let Err(err) = CfdConfigBuilder::march::<2, f64>("no-solver")
        .mesh(Mesh::box_domain([4, 4]))
        .build()
    else {
        panic!("a missing solver must be a build error");
    };
    assert!(matches!(
        err.0,
        PhysicsErrorEnum::PhysicalInvariantBroken(_)
    ));
}

#[test]
fn test_build_refuses_unusable_settings() {
    let build = |tol: f64, u_ref: f64, seeded: f64| {
        let solver = CfdConfigBuilder::dec_ns()
            .viscosity(0.1)
            .time_step(0.01)
            .build()
            .expect("valid solver config");
        CfdConfigBuilder::march::<2, f64>("settings")
            .mesh(Mesh::box_domain([4, 4]))
            .solver(solver)
            .march_until_steady(tol, 10)
            .observe(Observe::default().drag(u_ref))
            .coupled_scalar("temperature", seeded)
            .build()
            .is_ok()
    };
    let nan = f64::NAN;
    assert!(build(1e-8, 1.0, 300.0));
    assert!(build(0.0, 1.0, 300.0), "a zero tolerance runs to max_steps");
    for tol in [nan, -1e-8, f64::INFINITY] {
        assert!(!build(tol, 1.0, 300.0), "tol = {tol}");
    }
    for u_ref in [nan, 0.0, -1.0] {
        assert!(!build(1e-8, u_ref, 300.0), "u_ref = {u_ref}");
    }
    assert!(!build(1e-8, 1.0, nan));
}
