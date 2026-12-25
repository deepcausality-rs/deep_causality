/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `MarchConfigBuilder::build` validation — the required-piece error paths the marching
//! cases never hit (they always supply both a mesh and a solver).

use deep_causality_cfd::{Body, CfdConfigBuilder, Mesh, Observe, Seed};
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

/// The error text of a 2D case with the given pieces, or `None` when it builds.
fn refusal(mesh: Mesh<2, f64>, wall: Option<(usize, [f64; 2])>, seed: Seed) -> Option<String> {
    let solver = CfdConfigBuilder::dec_ns()
        .viscosity(0.1)
        .time_step(0.01)
        .build()
        .expect("valid solver config");
    let mut builder = CfdConfigBuilder::march::<2, f64>("refusal")
        .mesh(mesh)
        .solver(solver)
        .seed(seed);
    if let Some((axis, velocity)) = wall {
        builder = builder.moving_wall(axis, true, velocity);
    }
    builder.build().err().map(|e| e.to_string())
}

#[test]
fn test_build_refuses_an_invalid_wall_seed_or_mesh() {
    let nan = f64::NAN;
    let channel = || Mesh::<2, f64>::channel([4, 4]);
    let wall = |axis, velocity| refusal(channel(), Some((axis, velocity)), Seed::Rest);
    assert_eq!(wall(1, [1.0, 0.0]), None);
    for (axis, velocity, what) in [
        (1, [nan, 0.0], "finite"),
        (1, [f64::INFINITY, 0.0], "finite"),
        (1, [1.0, 0.5], "wall-normal"),
        (0, [0.0, 1.0], "periodic"),
        (2, [1.0, 0.0], "out of range"),
    ] {
        let err = wall(axis, velocity).expect("the wall must be refused");
        assert!(err.contains(what), "{axis}, {velocity:?}: {err}");
    }
    for seed in [Seed::UniformX { speed: nan }, Seed::TaylorGreenVortex] {
        assert!(refusal(channel(), None, seed).is_some(), "{seed:?}");
    }
    assert!(refusal(channel().spacing(nan), None, Seed::Rest).is_some());
}

#[test]
fn test_build_refuses_a_drag_reference_beyond_the_scalar_range() {
    let build = |u_ref: f64| {
        let solver = CfdConfigBuilder::dec_ns()
            .viscosity(0.1)
            .time_step(0.01)
            .build()
            .expect("valid solver config");
        CfdConfigBuilder::march::<2, f64>("drag")
            .mesh(Mesh::box_domain([8, 8]).immersed(Body::disk([4.0, 4.0], 1.5)))
            .solver(solver)
            .observe(Observe::default().drag(u_ref))
            .build()
            .is_ok()
    };
    assert!(build(1.0));
    // ½·u²·2r overflows, or rounds to zero.
    assert!(!build(1e200));
    assert!(!build(1e-200));
}
