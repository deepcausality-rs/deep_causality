/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the `MarchRun` DSL surface: the no-op readability stages (`solver`/`seed`/`march`/
//! `observe`), the per-run counterfactual overrides (`*_with*`), the `run_with` per-step hook and
//! the `StepView` it exposes, the steady-state stop, and the centerline diagnostic. The marching
//! *cases* drive `.run()` directly, so these compositional surfaces are covered here.

use deep_causality_cfd::{
    Body, CfdConfigBuilder, CfdFlow, MarchConfig, MarchStop, Mesh, Observe, Seed,
};
use deep_causality_physics::PhysicsErrorEnum;

#[test]
fn test_spectral_diffusion_on_a_nonperiodic_mesh_errors() {
    // Spectral diffusion is periodic-only; materializing it on a walled box domain is rejected.
    let config = CfdConfigBuilder::march::<2, f64>("spectral-nonperiodic")
        .mesh(Mesh::box_domain([8, 8]))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .spectral_diffusion()
                .build()
                .expect("config builds; the periodic check is at materialization"),
        )
        .seed(Seed::Rest)
        .march_for(1)
        .build()
        .expect("march config builds");
    let manifold = config.materialize().expect("geometry");
    let err = CfdFlow::march(&config)
        .on(&manifold)
        .run()
        .expect_err("spectral diffusion on a non-periodic mesh is rejected");
    assert!(matches!(err.0, PhysicsErrorEnum::TopologyError(_)));
}

/// A small at-rest cavity that stays at rest (no forcing) — cheap and deterministic.
fn cavity(steps: usize, observe: Observe<2, f64>) -> MarchConfig<2, f64, (), ()> {
    CfdConfigBuilder::march::<2, f64>("dsl")
        .mesh(Mesh::box_domain([8, 8]))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.005)
                .build()
                .expect("valid solver config"),
        )
        .seed(Seed::Rest)
        .march_for(steps)
        .observe(observe)
        .build()
        .expect("valid march config")
}

#[test]
fn test_noop_stages_compose_and_run() {
    let config = cavity(
        3,
        Observe::default().kinetic_energy().divergence().max_speed(),
    );
    let manifold = config.materialize().expect("geometry");
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .solver()
        .seed()
        .march()
        .observe()
        .run()
        .expect("march runs");

    // Seed sample + one per step.
    assert_eq!(report.series("kinetic_energy").expect("energy").len(), 4);
    assert!(report.series("divergence").is_some());
    assert!(report.series("max_speed").is_some());
    // A DEC march records the final edge cochain.
    assert!(report.final_field().is_some());
}

#[test]
fn test_per_run_overrides() {
    let config = cavity(5, Observe::default().kinetic_energy());
    let manifold = config.materialize().expect("geometry");
    let alt_solver = CfdConfigBuilder::dec_ns()
        .viscosity(0.02)
        .time_step(0.004)
        .build()
        .expect("alt solver");
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .solver_with_config(alt_solver)
        .seed_with_config(Seed::Rest)
        .march_with(MarchStop::Fixed(2))
        .observe_with_config(Observe::default().kinetic_energy())
        .run()
        .expect("march runs");
    // The march-stop override wins: seed sample + 2 steps.
    assert_eq!(report.series("kinetic_energy").expect("energy").len(), 3);
}

#[test]
fn test_run_with_hook_exposes_step_view() {
    let config = cavity(2, Observe::default().kinetic_energy());
    let manifold = config.materialize().expect("geometry");
    let mut steps_seen = 0usize;
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .run_with(|view| {
            steps_seen += 1;
            assert_eq!(view.step(), steps_seen);
            assert!(view.dt() > 0.0);
            assert!((view.time() - view.dt() * view.step() as f64).abs() < 1e-12);
            // The raw state / cochain / manifold are reachable for bespoke probes.
            let _ = view.state();
            assert!(!view.one_form().as_slice().is_empty());
            let _ = view.manifold();
            assert!(view.kinetic_energy().expect("energy").is_finite());
            assert!(view.max_speed().expect("speed").is_finite());
            assert!(view.divergence().expect("divergence").is_finite());
        })
        .expect("march runs");
    assert_eq!(steps_seen, 2);
    assert!(report.series("kinetic_energy").is_some());
}

#[test]
fn test_steady_stop_breaks_on_convergence() {
    // At rest with no forcing, the energy change is zero, so the steady stop breaks immediately.
    let config = cavity(0, Observe::default().kinetic_energy());
    let manifold = config.materialize().expect("geometry");
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .march_with(MarchStop::Steady {
            tol: 1e-9,
            max_steps: 50,
        })
        .run()
        .expect("march runs");
    let energy = report.series("kinetic_energy").expect("energy");
    // Converged well before max_steps (seed + a couple of steps at most).
    assert!(energy.len() < 50);
}

#[test]
fn test_centerline_profile_is_recorded() {
    let config = cavity(1, Observe::default().centerline(0));
    let manifold = config.materialize().expect("geometry");
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .run()
        .expect("march runs");
    assert!(report.series("centerline").is_some());
}

#[test]
fn test_centerline_axis_out_of_range_errors() {
    let config = cavity(1, Observe::default().centerline(5));
    let manifold = config.materialize().expect("geometry");
    let err = CfdFlow::march(&config)
        .on(&manifold)
        .run()
        .expect_err("axis 5 is out of range for D = 2");
    assert!(matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)));
}

/// A decaying 3-D Taylor–Green vortex on a periodic cube — the energy changes every step, so a
/// steady march does *not* converge immediately (it iterates, updating `prev_e` each step). The
/// TGV seed is 3-D only, and the steady/probe sampler branches under test are dimension-generic.
fn decaying_tgv(observe: Observe<3, f64>) -> MarchConfig<3, f64, (), ()> {
    CfdConfigBuilder::march::<3, f64>("steady-tgv")
        .mesh(Mesh::periodic_cube(8))
        .solver(
            CfdConfigBuilder::dec_ns()
                .viscosity(0.05)
                .time_step(0.01)
                .build()
                .expect("valid solver config"),
        )
        .seed(Seed::TaylorGreenVortex)
        .march_for(1)
        .observe(observe)
        .build()
        .expect("valid march config")
}

#[test]
fn test_steady_stop_iterates_until_max_steps() {
    // A decaying TGV keeps changing energy, so with an unreachable tolerance the steady loop
    // never breaks and runs the full max_steps — exercising the per-step advance + `prev_e = e`.
    let config = decaying_tgv(Observe::default().kinetic_energy());
    let manifold = config.materialize().expect("geometry");
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .march_with(MarchStop::Steady {
            tol: 0.0, // never satisfied ⇒ the loop advances every step and updates prev_e
            max_steps: 4,
        })
        .run()
        .expect("march runs");
    let energy = report.series("kinetic_energy").expect("energy");
    // Seed sample + one per step for the full max_steps.
    assert_eq!(energy.len(), 5, "seed + 4 steps: {}", energy.len());
    // The TGV decays under viscosity, so the energy drops over the run.
    assert!(*energy.last().unwrap() < energy[0], "the vortex decays");
}

#[test]
fn test_probe_series_is_recorded() {
    // An enabled probe samples the (edge-derived) velocity at a point each step, pushing into the
    // probe series — the `if let Some(point) = self.observe.probe` sampler branch.
    let config = decaying_tgv(Observe::default().probe([1.0, 1.0, 1.0]));
    let manifold = config.materialize().expect("geometry");
    let report = CfdFlow::march(&config)
        .on(&manifold)
        .run()
        .expect("march runs");
    let probe = report.series("probe").expect("probe recorded");
    // Seed sample + one per step.
    assert_eq!(probe.len(), 2);
    assert!(probe.iter().all(|v| v.is_finite()));
}

#[test]
fn test_run_owned_equals_the_explicit_geometry_form() {
    let config = cavity(3, Observe::default());
    let manifold = config.materialize().expect("geometry");
    let explicit = CfdFlow::march(&config)
        .on(&manifold)
        .run()
        .expect("explicit form runs");
    let owned = CfdFlow::march(&config)
        .run_owned()
        .expect("one-shot form runs");
    assert_eq!(
        explicit.final_field(),
        owned.final_field(),
        "run_owned reproduces the explicit materialize-and-on form"
    );
}

#[test]
fn the_centerline_runs_through_the_domain_center() {
    // An open axis of `n` vertices is `n − 1` cells long, a periodic one `n` cells. The probe reads
    // the same component at a stated point, so it locates the line independently.
    let n = 9usize;
    let h = 0.125;
    for (mesh, center) in [
        (Mesh::box_domain([n, n]).spacing(h), 4.0 * h),
        (Mesh::periodic_cube(n).spacing(h), 4.5 * h),
    ] {
        for i in [2usize, 5] {
            let config = CfdConfigBuilder::march::<2, f64>("center")
                .mesh(mesh.clone())
                .solver(
                    CfdConfigBuilder::dec_ns()
                        .viscosity(0.05)
                        .time_step(0.005)
                        .build()
                        .unwrap(),
                )
                .seed(Seed::UniformXPerturbed {
                    speed: 1.0,
                    amplitude: 0.5,
                    center: [0.4, 0.3, 0.0],
                    sigma: 0.2,
                })
                .march_for(2)
                .observe(
                    Observe::default()
                        .centerline(0)
                        .probe([i as f64 * h, center]),
                )
                .build()
                .unwrap();
            let manifold = config.materialize().unwrap();
            let report = CfdFlow::march(&config).on(&manifold).run().unwrap();
            let line = report.series("centerline").unwrap();
            let probe = *report.series("probe").unwrap().last().unwrap();
            assert_eq!(line.len(), n);
            assert!(probe.abs() > 1e-3, "the probe sees the perturbation");
            assert_eq!(line[i], probe, "station {i}, center {center}");
        }
    }
}

#[test]
fn the_force_on_a_body_does_not_depend_on_where_it_sits_on_a_torus() {
    // The same disk shifted by whole cells, once in the interior and once reaching into the last
    // column and row, whose upper cell corners are the vertices of index 0.
    let drag_lift = |cx: f64, cy: f64| {
        let config = CfdConfigBuilder::march::<2, f64>("torus")
            .mesh(Mesh::periodic_cube(12).immersed(Body::disk([cx, cy], 1.4).merge_floor(0.25)))
            .solver(
                CfdConfigBuilder::dec_ns()
                    .viscosity(0.1)
                    .time_step(0.02)
                    .build()
                    .unwrap(),
            )
            .seed(Seed::UniformX { speed: 1.0 })
            .march_for(3)
            .observe(Observe::default().drag(1.0))
            .build()
            .unwrap();
        let manifold = config.materialize().unwrap();
        let report = CfdFlow::march(&config).on(&manifold).run().unwrap();
        (
            report.series("drag").unwrap().to_vec(),
            report.series("lift").unwrap().to_vec(),
        )
    };
    let (drag, lift) = drag_lift(4.9, 5.2);
    assert!(drag[3].abs() > 1e-2, "the stream loads the disk: {drag:?}");
    let (seam_drag, seam_lift) = drag_lift(9.9, 10.2);
    for (a, b) in drag
        .iter()
        .zip(&seam_drag)
        .chain(lift.iter().zip(&seam_lift))
    {
        assert!((a - b).abs() < 1e-6, "{a} in the interior, {b} at the seam");
    }
}
