/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_cfd::{CfdConfigBuilder, MarchStop, QttObserve};
use deep_causality_physics::PhysicsError;
use deep_causality_tensor::{CausalTensor, CausalTensorTrain, Truncation};

const TAU: f64 = core::f64::consts::TAU;

#[test]
fn seed_closure_materializes_over_the_grid() {
    let lx = 3usize; // 8
    let ly = 2usize; // 4
    let (nx, ny) = (8usize, 4usize);
    let dx = TAU / nx as f64;
    let dy = TAU / ny as f64;
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();

    let cfg = CfdConfigBuilder::qtt_march::<f64>("seed_closure")
        .grid(lx, ly, dx, dy)
        .solver(0.01, 0.05, trunc)
        .seed_fn(|x, y| (-(x.cos() * y.sin()), x.sin() * y.cos()))
        .unwrap()
        .stop(MarchStop::Fixed(5))
        .observe(QttObserve::default().kinetic_energy().bond())
        .build()
        .unwrap();

    // The materialized seed is the closure evaluated at each grid node (row-major [nx, ny]).
    let us = cfg.seed_u().as_slice();
    let vs = cfg.seed_v().as_slice();
    assert_eq!(cfg.seed_u().shape(), [nx, ny]);
    for i in 0..nx {
        for j in 0..ny {
            let (x, y) = (i as f64 * dx, j as f64 * dy);
            assert!((us[i * ny + j] - (-(x.cos() * y.sin()))).abs() <= 1e-15);
            assert!((vs[i * ny + j] - (x.sin() * y.cos())).abs() <= 1e-15);
        }
    }
}

#[test]
fn taylor_green_convenience_matches_the_closure() {
    let (lx, ly) = (3usize, 2usize);
    let (nx, ny) = (8usize, 4usize);
    let dx = TAU / nx as f64;
    let dy = TAU / ny as f64;
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();

    let via_tg = CfdConfigBuilder::qtt_march::<f64>("tg_convenience")
        .grid(lx, ly, dx, dy)
        .solver(0.01, 0.05, trunc)
        .taylor_green()
        .unwrap()
        .build()
        .unwrap();
    let via_fn = CfdConfigBuilder::qtt_march::<f64>("tg_closure")
        .grid(lx, ly, dx, dy)
        .solver(0.01, 0.05, trunc)
        .seed_fn(|x, y| (-(x.cos() * y.sin()), x.sin() * y.cos()))
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(via_tg.seed_u().as_slice(), via_fn.seed_u().as_slice());
    assert_eq!(via_tg.seed_v().as_slice(), via_fn.seed_v().as_slice());
}

#[test]
fn seed_fn_requires_grid_first() {
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    let r = CfdConfigBuilder::qtt_march::<f64>("seed_fn_no_grid")
        .solver(0.01, 0.05, trunc)
        .seed_fn(|_, _| (0.0, 0.0));
    assert!(r.is_err(), "seed_fn without a grid must error");
}

#[test]
fn rejects_mismatched_seed_shape() {
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    // Grid says 8 x 4, but the supplied fields are 4 x 4.
    let u0 = CausalTensor::new(vec![0.0; 16], vec![4, 4]).unwrap();
    let v0 = CausalTensor::new(vec![0.0; 16], vec![4, 4]).unwrap();
    let r = CfdConfigBuilder::qtt_march::<f64>("mismatched_seed")
        .grid(3, 2, 0.1, 0.1)
        .solver(0.01, 0.05, trunc)
        .seed_fields(u0, v0)
        .build();
    assert!(r.is_err(), "mismatched seed shape must be rejected");
}

#[test]
fn rejects_missing_grid_or_solver() {
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    // Missing solver.
    let r = CfdConfigBuilder::qtt_march::<f64>("no_grid")
        .grid(2, 2, 0.1, 0.1)
        .seed_fields(
            CausalTensor::new(vec![0.0; 16], vec![4, 4]).unwrap(),
            CausalTensor::new(vec![0.0; 16], vec![4, 4]).unwrap(),
        )
        .build();
    assert!(r.is_err());
    // Missing grid.
    let r = CfdConfigBuilder::qtt_march::<f64>("no_solver")
        .solver(0.01, 0.05, trunc)
        .build();
    assert!(r.is_err());
}

#[test]
fn rejects_missing_seed() {
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    // Grid + solver set, but no seed supplied.
    let r = CfdConfigBuilder::qtt_march::<f64>("no_seed")
        .grid(2, 2, 0.1, 0.1)
        .solver(0.01, 0.05, trunc)
        .build();
    assert!(r.is_err(), "a missing seed must be rejected");
}

#[test]
fn config_accessors_report_name_and_modes() {
    let lx = 3usize; // 8
    let ly = 2usize; // 4
    let (nx, ny) = (8usize, 4usize);
    let dx = TAU / nx as f64;
    let dy = TAU / ny as f64;
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();

    let cfg = CfdConfigBuilder::qtt_march::<f64>("named_case")
        .grid(lx, ly, dx, dy)
        .solver(0.01, 0.05, trunc)
        .seed_fn(|_, _| (0.0, 0.0))
        .unwrap()
        .build()
        .unwrap();

    // `name()` and `modes()` accessors.
    assert_eq!(cfg.name(), "named_case");
    assert_eq!(cfg.modes(), (lx, ly));
    assert_eq!(cfg.seed_u().shape(), [nx, ny]);
}

#[test]
fn each_case_carries_its_own_name() {
    // The name is taken at the `CfdConfigBuilder` entry and is required, so two cases built the
    // same way are still distinguishable — there is no shared default name to collide on.
    let build = |name: &str| {
        let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
        CfdConfigBuilder::qtt_march::<f64>(name)
            .grid(2, 2, 0.1, 0.1)
            .solver(0.01, 0.05, trunc)
            .seed_fn(|_, _| (0.0, 0.0))
            .unwrap()
            .build()
            .unwrap()
    };
    let first = build("case_a");
    let second = build("case_b");
    assert_eq!(first.name(), "case_a");
    assert_eq!(second.name(), "case_b");
    assert_ne!(first.name(), second.name());
}

#[test]
fn blackout_observe_flags_chain_and_build() {
    // The blackout observe builders (`electron_density`/`plasma_frequency`/`blackout_dwell`) each
    // opt a series in; here we exercise the fluent chain and confirm the config still builds.
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    let observe = QttObserve::default()
        .electron_density()
        .plasma_frequency()
        .blackout_dwell();
    let cfg = CfdConfigBuilder::qtt_march::<f64>("blackout_observe")
        .grid(2, 2, 0.1, 0.1)
        .solver(0.01, 0.05, trunc)
        .seed_fn(|_, _| (0.0, 0.0))
        .unwrap()
        .observe(observe)
        .build()
        .unwrap();
    assert_eq!(cfg.modes(), (2, 2));
}

// ── Refused settings ──

/// The scalar settings of an immersed case: `[dx, dy, dt, nu, tol, seed_u, seed_v, ubx, uby, eta,
/// u_ref, d_ref, t_wall]`.
fn immersed_case_builds(a: [f64; 13]) -> bool {
    let trunc = Truncation::<f64>::by_tol(1e-9).unwrap();
    let mask = CausalTensorTrain::from_dense(
        &CausalTensor::new(vec![0.5; 16], vec![2, 2, 2, 2]).unwrap(),
        &trunc,
    )
    .unwrap();
    CfdConfigBuilder::qtt_march::<f64>("settings")
        .grid(2, 2, a[0], a[1])
        .solver(a[2], a[3], trunc)
        .stop(MarchStop::Steady {
            tol: a[4],
            max_steps: 5,
        })
        .seed_fn(|_, _| (a[5], a[6]))
        .unwrap()
        .body(mask, a[7], a[8], a[9], a[10], a[11])
        .wall_temperature(a[12])
        .build()
        .is_ok()
}

#[test]
fn build_refuses_each_unusable_setting() {
    let valid = [
        0.1, 0.1, 0.01, 0.05, 1e-8, 1.0, 0.0, 0.0, 0.0, 0.02, 1.0, 1.0, 300.0,
    ];
    assert!(immersed_case_builds(valid));
    for i in 0..valid.len() {
        for x in [f64::NAN, f64::INFINITY] {
            let mut a = valid;
            a[i] = x;
            assert!(!immersed_case_builds(a), "setting {i} = {x}");
        }
    }
    for i in [0, 1, 2, 9, 10, 11] {
        for x in [0.0, -1.0] {
            let mut a = valid;
            a[i] = x;
            assert!(!immersed_case_builds(a), "setting {i} = {x}");
        }
    }
    let mut inviscid = valid;
    inviscid[3] = 0.0;
    assert!(immersed_case_builds(inviscid));
    inviscid[3] = -0.05;
    assert!(!immersed_case_builds(inviscid));
}

#[test]
fn a_grid_beyond_the_address_space_is_refused() {
    for (lx, ly) in [(64, 2), (32, 32), (31, 31), (usize::MAX, 1)] {
        let seeded = CfdConfigBuilder::qtt_march::<f64>("huge")
            .grid(lx, ly, 0.1, 0.1)
            .seed_fn(|_, _| (0.0, 0.0));
        assert!(seeded.is_err(), "{lx}, {ly}");
    }
}

/// An immersed case on a `4 × 2` grid with the given dense mask and drag references.
fn masked_case(mask: CausalTensorTrain<f64>, u_ref: f64, d_ref: f64) -> Result<(), PhysicsError> {
    CfdConfigBuilder::qtt_march::<f64>("mask")
        .grid(2, 1, 0.1, 0.1)
        .solver(0.01, 0.05, Truncation::by_tol(1e-9).unwrap())
        .seed_fn(|_, _| (0.0, 0.0))
        .unwrap()
        .body(mask, 0.0, 0.0, 0.02, u_ref, d_ref)
        .build()
        .map(|_| ())
}

/// The rank-one mask with `chi` in the first cell and zero in every other.
fn one_cell_mask(modes: usize, chi: f64) -> CausalTensorTrain<f64> {
    let core = |x: f64| CausalTensor::new(vec![x, 0.0], vec![1, 2, 1]).unwrap();
    let mut cores = vec![core(1.0); modes];
    cores[0] = core(chi);
    CausalTensorTrain::from_cores(cores).unwrap()
}

#[test]
fn build_refuses_a_mask_that_is_no_volume_fraction_on_the_grid() {
    // The constructors of a quantized mask admit an excursion of 5 % of the range.
    for chi in [0.0, 0.5, 1.0, -0.04, 1.04] {
        assert!(
            masked_case(one_cell_mask(3, chi), 1.0, 1.0).is_ok(),
            "{chi}"
        );
    }
    for chi in [f64::NAN, f64::INFINITY, -0.06, 1.06, 2.0] {
        let err = masked_case(one_cell_mask(3, chi), 1.0, 1.0).unwrap_err();
        assert!(err.to_string().contains("volume fraction"), "{chi}: {err}");
    }
    for modes in [2, 4] {
        let err = masked_case(one_cell_mask(modes, 1.0), 1.0, 1.0).unwrap_err();
        assert!(err.to_string().contains("grid"), "{modes} modes: {err}");
    }
}

#[test]
fn build_refuses_a_drag_reference_beyond_the_scalar_range() {
    // Each reference is finite and positive; ½·u²·d overflows or rounds to zero.
    for (u_ref, d_ref) in [(1e200, 1.0), (1e100, 1e200), (1e-200, 1.0)] {
        let built = masked_case(one_cell_mask(3, 1.0), u_ref, d_ref);
        assert!(built.is_err(), "{u_ref}, {d_ref}");
    }
}
