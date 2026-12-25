/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the `Seed` initial conditions, driven through the public march API (the `apply`
//! lowering is crate-private). Each variant seeds a different field; the seed sample is the first
//! entry of the kinetic-energy series.

use deep_causality_cfd::{CfdConfigBuilder, CfdFlow, Mesh, Observe, Seed};

fn seed_energy_2d(seed: Seed) -> f64 {
    let config = CfdConfigBuilder::march::<2, f64>("seed")
        .mesh(Mesh::periodic_cube(6))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .unwrap(),
        )
        .seed(seed)
        .march_for(0)
        .observe(Observe::default().kinetic_energy())
        .build()
        .unwrap();
    let manifold = config.materialize().unwrap();
    let report = CfdFlow::march(&config).on(&manifold).run().unwrap();
    report.series("kinetic_energy").expect("energy")[0]
}

#[test]
fn rest_seed_has_zero_kinetic_energy() {
    assert_eq!(seed_energy_2d(Seed::Rest), 0.0);
}

#[test]
fn uniform_x_seed_carries_streamwise_momentum() {
    // A uniform free-stream projects onto a nonzero divergence-free field on the periodic torus.
    let energy = seed_energy_2d(Seed::UniformX { speed: 1.5 });
    assert!(
        energy > 0.0,
        "a uniform-x seed has kinetic energy, got {energy}"
    );
}

#[test]
fn taylor_green_vortex_seed_is_nonzero_in_3d() {
    let config = CfdConfigBuilder::march::<3, f64>("tgv-seed")
        .mesh(Mesh::periodic_cube(6))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .unwrap(),
        )
        .seed(Seed::TaylorGreenVortex)
        .march_for(0)
        .observe(Observe::default().kinetic_energy())
        .build()
        .unwrap();
    let manifold = config.materialize().unwrap();
    let report = CfdFlow::march(&config).on(&manifold).run().unwrap();
    assert!(report.series("kinetic_energy").expect("energy")[0] > 0.0);
}

#[test]
fn taylor_green_vortex_seed_on_a_2d_mesh_errors_cleanly() {
    // The Taylor–Green vortex is a 3D field; on a 2D mesh it must return a clean
    // DimensionMismatch rather than panicking on the missing z-position.
    let config = CfdConfigBuilder::march::<2, f64>("tgv-2d")
        .mesh(Mesh::periodic_cube(6))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .unwrap(),
        )
        .seed(Seed::TaylorGreenVortex)
        .march_for(0)
        .observe(Observe::default().kinetic_energy())
        .build()
        .unwrap();
    let manifold = config.materialize().unwrap();
    let err = CfdFlow::march(&config)
        .on(&manifold)
        .run()
        .expect_err("TGV on a 2D mesh must be rejected, not panic");
    assert!(
        matches!(
            err.0,
            deep_causality_physics::PhysicsErrorEnum::DimensionMismatch(_)
        ),
        "expected DimensionMismatch, got {err:?}"
    );
}

#[test]
fn seed_is_debug_clone_copy() {
    let seed = Seed::UniformX { speed: 2.0 };
    let copied = seed;
    let _cloned = seed;
    assert!(format!("{copied:?}").contains("UniformX"));
    assert!(format!("{:?}", Seed::Rest).contains("Rest"));
    assert!(format!("{:?}", Seed::TaylorGreenVortex).contains("TaylorGreenVortex"));
}

// ── The symmetry-breaking perturbed free-stream ──

/// The perturbed seed's divergence residual after the seed projection, on the same periodic mesh
/// the other variants use.
fn seed_divergence_2d(seed: Seed) -> f64 {
    let config = CfdConfigBuilder::march::<2, f64>("seed-divergence")
        .mesh(Mesh::periodic_cube(6))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .unwrap(),
        )
        .seed(seed)
        .march_for(0)
        .observe(Observe::default().divergence())
        .build()
        .unwrap();
    let manifold = config.materialize().unwrap();
    let report = CfdFlow::march(&config).on(&manifold).run().unwrap();
    report.series("divergence").expect("divergence")[0]
}

fn perturbed(amplitude: f64) -> Seed {
    Seed::UniformXPerturbed {
        speed: 1.0,
        center: [3.0, 3.0, 0.0],
        sigma: 0.5,
        amplitude,
    }
}

#[test]
fn perturbed_seed_is_divergence_free_like_the_uniform_seed() {
    // The perturbation rides the same seed projection, so it cannot cost incompressibility.
    let uniform = seed_divergence_2d(Seed::UniformX { speed: 1.0 });
    let blob = seed_divergence_2d(perturbed(0.05));
    assert!(
        blob <= uniform.max(1e-10) * 10.0,
        "perturbed seed divergence {blob:e} must sit at the uniform seed's floor {uniform:e}"
    );
}

#[test]
fn perturbed_seed_adds_transverse_energy_to_the_uniform_stream() {
    // A zero-amplitude blob is exactly the uniform seed; a finite one carries strictly more.
    let uniform = seed_energy_2d(Seed::UniformX { speed: 1.0 });
    let none = seed_energy_2d(perturbed(0.0));
    let some = seed_energy_2d(perturbed(0.2));
    assert!(
        (none - uniform).abs() < 1e-12,
        "a zero-amplitude blob is the uniform seed: {none} vs {uniform}"
    );
    assert!(
        some > uniform,
        "the transverse blob adds energy: {some} vs {uniform}"
    );
}

#[test]
fn perturbed_seed_rejects_a_non_finite_width() {
    // Every comparison against NaN is false, so a `sigma <= 0.0` guard lets NaN through to divide
    // the Gaussian exponent — poisoning the seed and the projection after it instead of reporting
    // the documented error.
    for sigma in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let config = CfdConfigBuilder::march::<2, f64>("bad-sigma")
            .mesh(Mesh::periodic_cube(5))
            .solver(
                CfdConfigBuilder::dec_ns()
                    .viscosity(0.05)
                    .time_step(0.005)
                    .build()
                    .unwrap(),
            )
            .seed(Seed::UniformXPerturbed {
                speed: 1.0,
                center: [1.0, 1.0, 0.0],
                sigma,
                amplitude: 0.1,
            })
            .march_for(0)
            .build()
            .unwrap();
        let manifold = config.materialize().unwrap();
        assert!(
            CfdFlow::march(&config).on(&manifold).run().is_err(),
            "sigma = {sigma} must be rejected, not divided by"
        );
    }
}

#[test]
fn perturbed_seed_rejects_a_nonpositive_width() {
    let config = CfdConfigBuilder::march::<2, f64>("bad-sigma")
        .mesh(Mesh::periodic_cube(5))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .unwrap(),
        )
        .seed(Seed::UniformXPerturbed {
            speed: 1.0,
            center: [1.0, 1.0, 0.0],
            sigma: 0.0,
            amplitude: 0.1,
        })
        .march_for(0)
        .build()
        .unwrap();
    let manifold = config.materialize().unwrap();
    assert!(
        CfdFlow::march(&config).on(&manifold).run().is_err(),
        "a zero-width blob must be rejected, not silently divided by"
    );
}

// ── Refused seeds ──

fn run_seed<const D: usize>(mesh: Mesh<D, f64>, seed: Seed) -> Result<f64, String> {
    let config = CfdConfigBuilder::march::<D, f64>("seed-refusal")
        .mesh(mesh)
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .unwrap(),
        )
        .seed(seed)
        .march_for(0)
        .observe(Observe::default().kinetic_energy())
        .build()
        .unwrap();
    CfdFlow::march(&config)
        .run_owned()
        .map(|report| report.series("kinetic_energy").expect("energy")[0])
        .map_err(|e| format!("{e:?}"))
}

#[test]
fn uniform_seed_energy_is_half_the_speed_squared_per_area() {
    let energy = run_seed(
        Mesh::<2, f64>::periodic_cube(6),
        Seed::UniformX { speed: 1.5 },
    );
    assert!((energy.unwrap() - 0.5 * 1.5 * 1.5 * 36.0).abs() < 1e-9);
}

#[test]
fn a_seed_that_is_not_finite_is_refused_by_name() {
    let nan = f64::NAN;
    let blob = |speed: f64, x: f64, amplitude: f64| Seed::UniformXPerturbed {
        speed,
        center: [x, 3.0, nan], // the third entry is unused in two dimensions
        sigma: 0.5,
        amplitude,
    };
    for seed in [
        Seed::UniformX { speed: nan },
        Seed::UniformX {
            speed: f64::INFINITY,
        },
        blob(nan, 3.0, 0.1),
        blob(1.0, nan, 0.1),
        blob(1.0, 3.0, nan),
    ] {
        let err = run_seed(Mesh::<2, f64>::periodic_cube(6), seed).unwrap_err();
        assert!(err.contains("must be finite"), "{seed:?}: {err}");
    }
    assert!(run_seed(Mesh::<2, f64>::periodic_cube(6), blob(1.0, 3.0, 0.1)).is_ok());
}

#[test]
fn taylor_green_vortex_requires_a_periodic_cube() {
    let run = |mesh| run_seed::<3>(mesh, Seed::TaylorGreenVortex);
    assert!(run(Mesh::new([6, 4, 6], [true; 3])).is_err());
    assert!(run(Mesh::new([6, 6, 4], [true; 3])).is_err());
    assert!(run(Mesh::new([6; 3], [true, true, false])).is_err());
    assert!(run(Mesh::periodic_cube(6)).is_ok());
}
