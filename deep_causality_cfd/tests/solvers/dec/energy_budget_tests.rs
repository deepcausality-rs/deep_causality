/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the energy-budget diagnostic (dec-ns-stability): the budget
//! identity (`projected = convective + viscous + body_force` for a
//! divergence-free state on a torus, where the projector is M-orthogonal
//! and drops out of the inner product), sign sanity of the viscous term,
//! and fused-vs-generic agreement. The instability *localization* run is
//! the `#[ignore]`d probe at the bottom (release, explicit invocation).

use deep_causality_cfd::{
    BodyForceOneForm, DecNsRate, DecNsSolver, VelocityOneForm, dec_kinetic_energy,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, HodgeDecomposeOptions, LatticeComplex, Manifold,
};

const RE: f64 = 1600.0;

fn torus3(n: usize) -> Manifold<LatticeComplex<3, f64>, f64> {
    let lattice: LatticeComplex<3, f64> = LatticeComplex::cubic_torus(n);
    let total: usize = (0..=3).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<3, f64> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn tg_vertex_tensor(m: &Manifold<LatticeComplex<3, f64>, f64>, n: usize) -> CausalTensor<f64> {
    let k = 2.0 * std::f64::consts::PI / (n as f64);
    let n0 = m.complex().num_cells(0);
    let mut vertex = vec![0.0; 3 * n0];
    for (vi, v) in m.complex().iter_cells(0).enumerate() {
        let p = v.position();
        let (x, y, z) = (k * p[0] as f64, k * p[1] as f64, k * p[2] as f64);
        vertex[3 * vi] = x.sin() * y.cos() * z.cos();
        vertex[3 * vi + 1] = -x.cos() * y.sin() * z.cos();
    }
    CausalTensor::new(vertex, vec![3 * n0]).unwrap()
}

fn nu_for(n: usize) -> f64 {
    let k = 2.0 * std::f64::consts::PI / (n as f64);
    1.0 / (k * RE)
}

/// Budget identity on a divergence-free state: the projector is
/// M-orthogonal, so it drops out of `⟨u, ·⟩_M` and the projected power
/// equals the unprojected sum.
#[test]
fn budget_identity_on_divergence_free_state() {
    let n = 8usize;
    let m = torus3(n);
    let solver = DecNsSolver::new(&m, nu_for(n), 0.1, None).unwrap();
    let state = solver
        .seed_from_vertex_vectors(&tg_vertex_tensor(&m, n))
        .unwrap();
    let u = VelocityOneForm::new(state.as_one_form().clone(), &m).unwrap();

    let rate = DecNsRate::new(&m, nu_for(n), None).unwrap();
    let b = rate
        .energy_budget(&u, &HodgeDecomposeOptions::default())
        .unwrap();

    assert!(
        (b.projected() - b.unprojected_sum()).abs() < 1e-10,
        "projected {} vs unprojected sum {}",
        b.projected(),
        b.unprojected_sum()
    );
    assert!(
        b.viscous() < 0.0,
        "viscous power {} not dissipative",
        b.viscous()
    );
    assert_eq!(b.body_force(), 0.0);
}

/// The two assemblies must report the same budget to rounding. This is a
/// resolution-independent algebraic identity (fused vs generic assembly of
/// the same operators), so it runs on a small 4³ torus to keep the generic
/// Hodge solve cheap.
#[test]
fn budget_agrees_between_fused_and_generic() {
    let n = 4usize;
    let m = torus3(n);
    let solver = DecNsSolver::new(&m, nu_for(n), 0.1, None).unwrap();
    let state = solver
        .seed_from_vertex_vectors(&tg_vertex_tensor(&m, n))
        .unwrap();
    let u = VelocityOneForm::new(state.as_one_form().clone(), &m).unwrap();
    let opts = HodgeDecomposeOptions::default();

    let fused = DecNsRate::new(&m, nu_for(n), None)
        .unwrap()
        .energy_budget(&u, &opts)
        .unwrap();
    let generic = DecNsRate::new(&m, nu_for(n), None)
        .unwrap()
        .with_generic_assembly()
        .energy_budget(&u, &opts)
        .unwrap();

    for (a, b, name) in [
        (fused.convective(), generic.convective(), "convective"),
        (fused.viscous(), generic.viscous(), "viscous"),
        (fused.projected(), generic.projected(), "projected"),
    ] {
        assert!((a - b).abs() < 1e-11, "{name}: fused {a} vs generic {b}");
    }
}

/// Fast CI regression of the dec-ns-stability fix (the closure gate's
/// cheap proxy): a coarse 16³ Re-1600 TGV marched well past the former
/// energy-growth onset (t* ≈ 8 at 32³, earlier on coarser grids) stays
/// energy-non-increasing every step and the convective power stays at
/// zero to rounding — the skew-symmetrized convective term cannot inject
/// energy. The full 32³/48³/64³ → t* = 14 ladder is the example's job
/// (`dec_taylor_green_re1600`), per the tests-fast / examples-verify
/// split.
#[test]
fn skew_convection_keeps_energy_monotone() {
    let n = 16usize;
    let dt = 0.2;
    let m = torus3(n);
    let solver = DecNsSolver::new(&m, nu_for(n), dt, None).unwrap();
    let rate = DecNsRate::new(&m, nu_for(n), None).unwrap();
    let opts = HodgeDecomposeOptions::default();
    let k = 2.0 * std::f64::consts::PI / (n as f64);

    let mut state = solver
        .seed_from_vertex_vectors(&tg_vertex_tensor(&m, n))
        .unwrap();
    let steps = (10.0 / (dt * k)).ceil() as usize;
    let mut e_prev = dec_kinetic_energy(&m, state.as_one_form()).unwrap();
    for step in 0..steps {
        // The convective power is energy-neutral by construction at every
        // visited state (not just the smooth initial one).
        let u = VelocityOneForm::new(state.as_one_form().clone(), &m).unwrap();
        let b = rate.energy_budget(&u, &opts).unwrap();
        assert!(
            b.convective().abs() < 1e-9,
            "step {step}: convective power {} not energy-neutral",
            b.convective()
        );
        state = solver
            .step(&state)
            .unwrap_or_else(|e| panic!("step {step} aborted (instability regressed): {e}"))
            .into_state();
        let e = dec_kinetic_energy(&m, state.as_one_form()).unwrap();
        assert!(
            e <= e_prev + 1e-9,
            "step {step}: energy grew {e_prev} -> {e} (instability regressed)"
        );
        e_prev = e;
    }
}

/// LOCALIZATION PROBE (task 1.3): march the destabilizing 32³ Re-1600
/// TGV and log the per-term budget — the term whose cumulative
/// contribution turns positive and tracks the energy growth is the
/// defect. Run explicitly:
///
/// ```text
/// cargo test -p deep_causality_cfd --release --test mod \
///     budget_localizes -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn budget_localizes_the_instability() {
    let n = 32usize;
    let dt = 0.2;
    let m = torus3(n);
    let solver = DecNsSolver::new(&m, nu_for(n), dt, None).unwrap();
    let rate = DecNsRate::new(&m, nu_for(n), None).unwrap();
    let opts = HodgeDecomposeOptions::default();
    let k = 2.0 * std::f64::consts::PI / (n as f64);

    let mut state = solver
        .seed_from_vertex_vectors(&tg_vertex_tensor(&m, n))
        .unwrap();
    let t_star_max = 13.0;
    let steps = (t_star_max / (dt * k)).ceil() as usize;
    println!("t*,E,conv_power,visc_power,projected_power");
    for step in 0..steps {
        if step % 10 == 0 {
            let u = VelocityOneForm::new(state.as_one_form().clone(), &m).unwrap();
            let b = rate.energy_budget(&u, &opts).unwrap();
            let e = dec_kinetic_energy(&m, state.as_one_form()).unwrap();
            println!(
                "{:.3},{:.8},{:+.3e},{:+.3e},{:+.3e}",
                step as f64 * dt * k,
                e,
                b.convective(),
                b.viscous(),
                b.projected()
            );
        }
        match solver.step(&state) {
            Ok(out) => state = out.into_state(),
            Err(e) => {
                println!("# ABORT at step {step}: {e}");
                break;
            }
        }
    }
}

/// Two waves on a torus with unequal spacings, `u = (2 + sin ky, 0)` and `g = (0.5 + sin ky, 0)`, under
/// viscosity `ν`: the powers are `V(1 + ½)` for the force and `−½ V ν λ` for the viscous term, with
/// `λ = (2 − 2cos(k dy))/dy²`.
#[test]
fn budget_terms_have_their_closed_forms_on_unequal_spacings() {
    let (shape, dx) = ([4usize, 10usize], [0.5, 0.3]);
    let lattice = LatticeComplex::<2, f64>::new(shape, [true, true]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let m =
        Manifold::from_cubical_with_metric(lattice, data, CubicalReggeGeometry::per_axis(dx), 0);
    let theta = 2.0 * std::f64::consts::PI / shape[1] as f64;
    let along_x = |mean: f64| {
        let edges: Vec<f64> = m
            .complex()
            .iter_cells(1)
            .map(|c| {
                if c.orientation() == 1 {
                    dx[0] * (mean + (theta * c.position()[1] as f64).sin())
                } else {
                    0.0
                }
            })
            .collect();
        let len = edges.len();
        CausalTensor::new(edges, vec![len]).unwrap()
    };
    let force = BodyForceOneForm::new(along_x(0.5), &m).unwrap();
    let u = VelocityOneForm::new(along_x(2.0), &m).unwrap();
    let nu = 0.2;
    let volume = (4.0 * dx[0]) * (10.0 * dx[1]);
    let lambda = (2.0 - 2.0 * theta.cos()) / (dx[1] * dx[1]);
    let rate = || DecNsRate::new(&m, nu, Some(&force)).unwrap();
    for rate in [rate(), rate().with_generic_assembly()] {
        let b = rate
            .energy_budget(&u, &HodgeDecomposeOptions::default())
            .unwrap();
        assert!((b.body_force() - 1.5 * volume).abs() < 1e-11, "{b:?}");
        assert!(
            (b.viscous() + 0.5 * volume * nu * lambda).abs() < 1e-11,
            "{b:?}"
        );
        assert!(b.convective().abs() < 1e-11, "{b:?}");
        assert!((b.projected() - b.unprojected_sum()).abs() < 1e-10, "{b:?}");
        let sum = b.convective() + b.viscous() + b.body_force();
        assert_eq!(b.unprojected_sum(), sum);
    }
}
