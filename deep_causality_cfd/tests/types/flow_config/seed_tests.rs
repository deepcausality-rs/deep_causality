/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the `Seed` initial conditions, driven through the public march API (the `apply`
//! lowering is crate-private). Each variant seeds a different field; the seed sample is the first
//! entry of the kinetic-energy series.

use deep_causality_cfd::{CfdConfigBuilder, CfdFlow, CfdScalar, Mesh, Observe, Seed};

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
    let result = CfdConfigBuilder::march::<2, f64>("tgv-2d")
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
        .build();
    let Err(err) = result else {
        panic!("TGV on a 2D mesh must be rejected, not panic");
    };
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
fn perturbed_seed_rejects_a_width_that_is_not_finite_and_positive() {
    // Every comparison against NaN is false, so a bare `sigma <= 0.0` admits a NaN. At 1e-200 the
    // width is positive and 2σ² is zero.
    for sigma in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.5,
        1e-200,
        1e200,
    ] {
        let seed = Seed::UniformXPerturbed {
            speed: 1.0,
            center: [1.0, 1.0, 0.0],
            sigma,
            amplitude: 0.1,
        };
        assert!(
            run_seed(Mesh::<2, f64>::periodic_cube(5), seed).is_err(),
            "sigma = {sigma} must be rejected, not divided by"
        );
    }
}

// ── Refused seeds ──

fn run_seed<const D: usize, R: CfdScalar>(mesh: Mesh<D, R>, seed: Seed) -> Result<R, String> {
    let lift = |x: f64| R::from_f64(x).unwrap();
    let config = CfdConfigBuilder::march::<D, R>("seed-refusal")
        .mesh(mesh)
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(lift(0.05))
                .time_step(lift(0.005))
                .build()
                .unwrap(),
        )
        .seed(seed)
        .march_for(0)
        .observe(Observe::default().kinetic_energy())
        .build()
        .map_err(|e| format!("{e:?}"))?;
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
    let run = |mesh| run_seed::<3, f64>(mesh, Seed::TaylorGreenVortex);
    assert!(run(Mesh::new([6, 4, 6], [true; 3])).is_err());
    assert!(run(Mesh::new([6, 6, 4], [true; 3])).is_err());
    assert!(run(Mesh::new([6; 3], [true, true, false])).is_err());
    assert!(run(Mesh::periodic_cube(6)).is_ok());
}

#[test]
fn the_perturbed_seed_is_refused_outside_two_and_three_dimensions() {
    let blob = Seed::UniformXPerturbed {
        speed: 1.0,
        center: [1.0; 3],
        sigma: 0.5,
        amplitude: 0.1,
    };
    assert!(run_seed(Mesh::<3, f64>::periodic_cube(3), blob).is_ok());
    for err in [
        run_seed(Mesh::<4, f64>::periodic_cube(3), blob).unwrap_err(),
        run_seed(Mesh::<1, f64>::periodic_cube(3), blob).unwrap_err(),
    ] {
        assert!(err.contains("2 <= D <= 3"), "{err}");
    }
}

#[test]
fn a_seed_beyond_the_range_of_the_scalar_type_is_refused() {
    let mesh = Mesh::<2, f32>::periodic_cube(6);
    let blob = |speed, x, sigma, amplitude| Seed::UniformXPerturbed {
        speed,
        center: [x, 3.0, 0.0],
        sigma,
        amplitude,
    };
    assert!(run_seed(mesh.clone(), blob(1.0, 3.0, 0.5, 0.1)).is_ok());
    // Each setting is a finite f64. As f32, the setting, 2σ² or amplitude · speed is infinite, or
    // 2σ² is zero.
    for seed in [
        Seed::UniformX { speed: 1e39 },
        blob(1e39, 3.0, 0.5, 0.1),
        blob(1.0, 1e39, 0.5, 0.1),
        blob(1.0, 3.0, 0.5, 1e39),
        blob(1.0, 3.0, 1e20, 0.1),
        blob(1.0, 3.0, 1e-30, 0.1),
        blob(1e10, 3.0, 0.5, 1e30),
    ] {
        let err = run_seed(mesh.clone(), seed).unwrap_err();
        assert!(err.contains("Seed::UniformX"), "{seed:?}: {err}");
    }
}
