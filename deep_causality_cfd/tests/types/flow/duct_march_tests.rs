/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The duct march against gas-dynamics closed forms: the shock-free profile against the
//! area-Mach relation, the shocked case against the analytic shock position, and the
//! loud convergence-failure path.

use deep_causality_cfd::{
    CfdConfigBuilder, CfdFlow, DuctAreaProfile, DuctConfig, FittedNormalShock,
};
use deep_causality_physics::area_mach_ratio_kernel;

const GAMMA: f64 = 1.4;

/// A converging-diverging test nozzle: throat at the strict minimum, exit twice the throat.
fn nozzle(back_pressure_ratio: f64, cells: usize, max_steps: usize) -> DuctConfig<f64> {
    let p0 = 101_325.0;
    CfdConfigBuilder::duct::<f64>("test-nozzle")
        .profile(DuctAreaProfile::ConvergingDiverging {
            inlet_area: 2.0,
            throat_area: 1.0,
            exit_area: 2.0,
            length: 1.0,
        })
        .inlet(p0, 300.0)
        .gamma(GAMMA)
        .back_pressure(p0 * back_pressure_ratio)
        .cells(cells)
        .stop(max_steps, 1.0e-10)
        .build()
        .expect("valid nozzle config")
}

/// Invert the area-Mach relation on one branch by bisection.
fn mach_from_area_ratio(area_ratio: f64, supersonic: bool) -> f64 {
    let (mut lo, mut hi) = if supersonic {
        (1.0, 10.0)
    } else {
        (1.0e-4, 1.0)
    };
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let r = area_mach_ratio_kernel(mid, GAMMA).expect("kernel");
        // A/A* decreases toward M = 1 on the subsonic branch and increases past it.
        let too_low = if supersonic {
            r < area_ratio
        } else {
            r > area_ratio
        };
        if too_low {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[test]
fn a_shock_free_expansion_matches_the_area_mach_relation() {
    // Deep expansion: supersonic exit, no shock anywhere in the duct.
    let config = nozzle(0.02, 128, 200_000);
    let report = CfdFlow::march(&config).run().expect("marches");
    assert!(
        report.series("shock_position").is_none(),
        "a shock-free run omits the shock series"
    );

    let x = report.series("x").expect("x");
    let mach = report.series("mach_profile").expect("mach");
    // Compare at interior stations away from the boundaries and the sonic throat, where the
    // first-order scheme is cleanest. Band measured at 128 cells; see the probe note below.
    let throat_x = 0.5;
    let mut worst: f64 = 0.0;
    for (xi, mi) in x.iter().zip(mach) {
        let s = (xi - throat_x).abs();
        if s < 0.1 || *xi < 0.05 || *xi > 0.95 {
            continue;
        }
        let area = area_of(*xi);
        let analytic = mach_from_area_ratio(area, *xi > throat_x);
        worst = worst.max((mi - analytic).abs() / analytic);
    }
    // Measured at 128 cells: worst interior relative deviation printed by the probe.
    assert!(
        worst < 0.05,
        "shock-free Mach profile within 5 percent of the area-Mach relation, got {worst:.4}"
    );
}

/// The test nozzle's area at x, mirroring the ConvergingDiverging profile exactly:
/// parabolic on each side with a smooth throat (A'(x_t) = 0), per `DuctAreaProfile::area_at`.
fn area_of(x: f64) -> f64 {
    let (inlet, throat, exit, len) = (2.0_f64, 1.0, 2.0, 1.0);
    let x_t = 0.5 * len;
    if x <= x_t {
        let s = (x_t - x) / x_t;
        throat + (inlet - throat) * s * s
    } else {
        let s = (x - x_t) / (len - x_t);
        throat + (exit - throat) * s * s
    }
}

#[test]
fn a_shocked_case_places_the_shock_near_the_analytic_position() {
    // Moderate back pressure: normal shock in the diverging section.
    let config = nozzle(0.7, 128, 200_000);
    let report = CfdFlow::march(&config).run().expect("marches");
    let shock = report.series("shock_position").expect("shocked run")[0];

    let analytic = analytic_shock_position(0.7);
    let h = 1.0 / 128.0;
    // Band: the scheme smears the shock over a few cells and the first-order profile shifts
    // it slightly; measured at 128 cells, the placement lands within a few cell widths.
    assert!(
        (shock - analytic).abs() < 12.0 * h,
        "shock at {shock:.4}, analytic {analytic:.4}, band {:.4}",
        12.0 * h
    );
}

/// Closed-form shock position: bisect the shock station until the exit static pressure
/// matches the back pressure (isentropic to the shock, Rankine-Hugoniot across it,
/// subsonic isentropic to the exit).
fn analytic_shock_position(back_pressure_ratio: f64) -> f64 {
    let shock = FittedNormalShock::<f64>::new(GAMMA).expect("shock model");
    let exit_pressure_for = |xs: f64| -> f64 {
        let a_shock = area_of(xs);
        let m1 = mach_from_area_ratio(a_shock, true);
        let post = shock
            .post_shock(300.0, 1.0e25, m1)
            .expect("post-shock state");
        // M2 from the jump ratios: M2 = M1 * (u2/u1) / sqrt(T2/T1), T2/T1 = (p2/p1)/(rho2/rho1).
        let t2_over_t1 = post.p_ratio / post.rho_ratio;
        let m2 = m1 * post.u_ratio / t2_over_t1.sqrt();
        // Stagnation pressure downstream of the shock, relative to upstream p0:
        // p02/p01 = (p2/p1) * (p02/p2) / (p01/p1) with both isentropic ratios at m1, m2.
        let isen = |m: f64| (1.0 + (GAMMA - 1.0) / 2.0 * m * m).powf(GAMMA / (GAMMA - 1.0));
        let p02_over_p01 = post.p_ratio * isen(m2) / isen(m1);
        // New sonic-area reference downstream: A2* = A_shock / (A/A*)(M2).
        let a_star2 = a_shock / area_mach_ratio_kernel(m2, GAMMA).expect("kernel");
        let exit_ratio = area_of(1.0) / a_star2;
        let m_exit = mach_from_area_ratio(exit_ratio, false);
        // Exit static over upstream stagnation.
        p02_over_p01 / isen(m_exit)
    };
    let (mut lo, mut hi) = (0.55, 0.99);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        // A downstream shock is stronger (larger M1), loses more stagnation pressure, and
        // recovers LESS exit static pressure: exit pressure decreases monotonically with the
        // shock station, so a too-high recovery means the shock sits further downstream.
        if exit_pressure_for(mid) > back_pressure_ratio {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[test]
fn an_expired_step_budget_is_a_loud_error() {
    let config = nozzle(0.7, 64, 3);
    let err = CfdFlow::march(&config)
        .run()
        .expect_err("three steps cannot converge");
    let msg = err.to_string();
    assert!(
        msg.contains('3') && (msg.contains("residual") || msg.contains("budget")),
        "the error names the budget and the residual: {msg}"
    );
}

#[test]
fn an_unchoked_duct_leaves_at_the_isentropic_exit_mach() {
    // p_b/p₀ = 0.97 is above the choking limit of this nozzle, so the whole duct stays subsonic and
    // the exit Mach number follows from the pressure ratio alone.
    let pb = 0.97_f64;
    let exact = (2.0 / (GAMMA - 1.0) * (pb.powf(-(GAMMA - 1.0) / GAMMA) - 1.0)).sqrt();
    let error = |cells: usize| {
        let report = CfdFlow::march(&nozzle(pb, cells, 400_000)).run().unwrap();
        let mach = report.series("mach_profile").unwrap();
        assert!(mach.iter().all(|&m| m < 1.0), "no sonic point");
        assert!(report.series("shock_position").is_none());
        (mach.last().unwrap() - exact).abs() / exact
    };
    let (coarse, fine) = (error(64), error(128));
    assert!(fine < 0.1 && fine < 0.7 * coarse, "{coarse}, then {fine}");
}

#[test]
fn the_thrust_coefficient_converges_to_the_isentropic_value() {
    // F = ṁ·u_e + (p_e − p_b)·A_e over p₀·A*, with the isentropic exit state of A_e/A* = 2:
    // ṁ·u_e = ρ_e·u_e²·A_e = γ·M_e²·p_e·A_e.
    let pb = 0.02;
    let m = mach_from_area_ratio(2.0, true);
    let pe = (1.0 + 0.5 * (GAMMA - 1.0) * m * m).powf(-GAMMA / (GAMMA - 1.0));
    let exact = 2.0 * (GAMMA * m * m * pe + pe - pb);
    let error = |cells: usize| {
        let report = CfdFlow::march(&nozzle(pb, cells, 200_000)).run().unwrap();
        (report.series("thrust_coefficient").unwrap()[0] - exact).abs() / exact
    };
    let (coarse, medium, fine) = (error(32), error(64), error(128));
    assert!(fine < 0.01, "relative error {fine} at 128 cells");
    for ratio in [coarse / medium, medium / fine] {
        assert!(
            (1.5..3.0).contains(&ratio),
            "first-order convergence: {coarse}, {medium}, {fine}"
        );
    }
}

#[test]
fn the_mass_flow_is_uniform_along_a_shocked_duct() {
    // Total enthalpy is constant through the duct and the shock, so T/T₀ follows from the Mach
    // number alone and ṁ ∝ p·M·A/√T must not vary, away from the smeared shock.
    let report = CfdFlow::march(&nozzle(0.7, 128, 200_000)).run().unwrap();
    let shock = report.series("shock_position").unwrap()[0];
    // Choked mass flow for A* = 1, in the same units.
    let choked = ((GAMMA + 1.0) / 2.0_f64).powf(-(GAMMA + 1.0) / (2.0 * (GAMMA - 1.0)));
    for ((x, m), p) in report
        .series("x")
        .unwrap()
        .iter()
        .zip(report.series("mach_profile").unwrap())
        .zip(report.series("pressure_profile").unwrap())
    {
        if (x - shock).abs() < 0.06 {
            continue;
        }
        let t = 1.0 / (1.0 + 0.5 * (GAMMA - 1.0) * m * m);
        let flow = p / 101_325.0 * m * area_of(*x) / t.sqrt();
        assert!((flow / choked - 1.0).abs() < 0.03, "{flow} at x = {x}");
    }
}
