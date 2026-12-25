/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Cordell plume-model tests. The exact printed anchors (dissertation Table 13
//! jet-edge Mach, Fig. 54 terminal-shock Mach, and the terminal-shock standoff
//! normalized by body diameter) are asserted at the printed precision. The
//! composed geometry is asserted against a second implementation of the printed
//! equations. Its radius is not a dissertation value: Fig. 56 plots a larger one.

use deep_causality_physics::{
    Area, FlowBranch, Length, PhysicsErrorEnum, Pressure, Temperature, choked_mass_flow_kernel,
    cordell_braun_plume_boundary_kernel, inverse_area_mach_kernel, prandtl_meyer_kernel,
    srp_jet_edge_mach_kernel, srp_post_bow_shock_total_pressure_kernel,
    srp_terminal_shock_mach_kernel,
};

// Single-nozzle wind-tunnel conditions (dissertation Tables 1-2, 11; §4.2).
const M_INF: f64 = 2.0;
const P_INF: f64 = 1762.3; // Pa
const GAMMA: f64 = 1.4;
const R_GAS: f64 = 287.0; // J/(kg K)
const T_T_JET: f64 = 294.0; // K
// Nozzle geometry (Fig. 13): exit diameter 0.5 in, throat diameter 0.13 in,
// 15 deg conical half-angle. The figure does not give the cone length; these
// dimensions make it (0.25 - 0.065) / tan 15 deg = 0.69 in, taken as 0.68 in.
const R_EXIT: f64 = 0.5 * 0.0254 / 2.0;
const D_THROAT: f64 = 0.13 * 0.0254;
const L_CONE: f64 = 0.68 * 0.0254;
const HALF_ANGLE: f64 = 15.0 * core::f64::consts::PI / 180.0;
const BODY_DIAMETER: f64 = 2.0 * 2.0 * 0.0254; // 60-deg sphere-cone, 2 in base radius

fn pt_jet_for(pr_over_pinf: f64) -> f64 {
    pr_over_pinf * P_INF
}

#[test]
fn test_prandtl_meyer_known_values() {
    // nu(1) = 0; nu(2) = 26.380 deg and nu(5) = 76.920 deg at gamma = 1.4 (NACA 1135 tables).
    assert!(prandtl_meyer_kernel(1.0_f64, GAMMA).unwrap().abs() < 1e-12);
    let nu2 = prandtl_meyer_kernel(2.0_f64, GAMMA).unwrap();
    assert!((nu2.to_degrees() - 26.380).abs() < 5e-4, "nu(2) = {nu2}");
    let nu5 = prandtl_meyer_kernel(5.0_f64, GAMMA).unwrap();
    assert!((nu5.to_degrees() - 76.920).abs() < 5e-4, "nu(5) = {nu5}");
    assert!(
        matches!(
            prandtl_meyer_kernel(0.9_f64, GAMMA).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_jet_edge_mach_reproduces_table_13() {
    // Dissertation Table 13, single nozzle: M_edge depends only on
    // P_T,jet/P_T,1 (the exit-Mach dependence cancels analytically), so these
    // are exact printed anchors, for C_T from 0.47 to 10.
    let pt_1 =
        srp_post_bow_shock_total_pressure_kernel(Pressure::new(P_INF).unwrap(), M_INF, GAMMA)
            .unwrap();
    // Any supersonic exit Mach works; pick the nozzle's own from its area ratio.
    let ar = (R_EXIT / (D_THROAT / 2.0)).powi(2);
    let m_exit = inverse_area_mach_kernel(ar, GAMMA, FlowBranch::Supersonic).unwrap();
    for &(pr, m_edge_expected) in &[
        (712.4, 3.86),
        (1131.8, 4.21),
        (1581.2, 4.47),
        (3004.3, 5.01),
        (4502.3, 5.36),
        (6060.2, 5.63),
        (7498.3, 5.83),
        (8996.3, 6.01),
        (10494.2, 6.16),
        (11992.2, 6.30),
        (13490.2, 6.42),
        (14988.2, 6.53),
    ] {
        let pt_jet = pt_jet_for(pr);
        let p_exit = pt_jet
            / deep_causality_physics::isentropic_pressure_ratio_kernel(m_exit, GAMMA).unwrap();
        let m_edge =
            srp_jet_edge_mach_kernel(m_exit, Pressure::new(p_exit).unwrap(), pt_1, GAMMA).unwrap();
        assert!(
            (m_edge - m_edge_expected).abs() < 0.0051,
            "PR {pr}: M_edge {m_edge} vs printed {m_edge_expected}"
        );
    }
}

#[test]
fn test_terminal_shock_mach_matches_fig_54() {
    // Fig. 54: terminal-shock Mach ~15.5 analytic at C_T = 10 (PR 14988.2).
    let pt_1 =
        srp_post_bow_shock_total_pressure_kernel(Pressure::new(P_INF).unwrap(), M_INF, GAMMA)
            .unwrap();
    let m_t =
        srp_terminal_shock_mach_kernel(Pressure::new(pt_jet_for(14988.2)).unwrap(), pt_1, GAMMA)
            .unwrap();
    assert!(
        (m_t - 15.5).abs() < 0.05,
        "terminal Mach {m_t} vs Fig. 54 ~15.5"
    );
    // The root makes the normal-shock loss equal to the pressure ratio: 15.487348560456383 and
    // 11.082577600744251 from a separate solve.
    assert!((m_t - 15.487_348_560_456_383).abs() < 1e-11, "{m_t}");
    let m_t =
        srp_terminal_shock_mach_kernel(Pressure::new(pt_jet_for(3004.3)).unwrap(), pt_1, GAMMA)
            .unwrap();
    assert!((m_t - 11.082_577_600_744_251).abs() < 1e-11, "{m_t}");
    let m_t =
        srp_terminal_shock_mach_kernel(Pressure::new(pt_jet_for(14988.2)).unwrap(), pt_1, GAMMA)
            .unwrap();
    // Monotone: higher C_T (more overpressure) -> stronger terminal shock.
    let m_t_low =
        srp_terminal_shock_mach_kernel(Pressure::new(pt_jet_for(6060.2)).unwrap(), pt_1, GAMMA)
            .unwrap();
    assert!(m_t_low < m_t);
}

#[test]
fn test_terminal_shock_rejects_low_thrust() {
    // If the jet stagnation pressure does not exceed the post-bow-shock
    // stagnation pressure, no terminal shock forms (low-thrust regime).
    let pt_1 =
        srp_post_bow_shock_total_pressure_kernel(Pressure::new(P_INF).unwrap(), M_INF, GAMMA)
            .unwrap();
    assert!(
        matches!(
            srp_terminal_shock_mach_kernel(Pressure::new(pt_1.value() * 0.5).unwrap(), pt_1, GAMMA)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // gamma <= 1 is rejected like every sibling kernel (no NaN pass-through).
    assert!(
        matches!(
            srp_terminal_shock_mach_kernel(Pressure::new(pt_jet_for(14988.2)).unwrap(), pt_1, 1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

fn plume_at(pr: f64) -> deep_causality_physics::PlumeGeometry<f64> {
    let ar = (R_EXIT / (D_THROAT / 2.0)).powi(2);
    let m_exit = inverse_area_mach_kernel(ar, GAMMA, FlowBranch::Supersonic).unwrap();
    cordell_braun_plume_boundary_kernel(
        Pressure::new(pt_jet_for(pr)).unwrap(),
        Temperature::new(T_T_JET).unwrap(),
        R_GAS,
        GAMMA,
        m_exit,
        HALF_ANGLE,
        Length::new(D_THROAT).unwrap(),
        Length::new(R_EXIT).unwrap(),
        Length::new(L_CONE).unwrap(),
        Pressure::new(P_INF).unwrap(),
        M_INF,
        GAMMA,
    )
    .unwrap()
}

#[test]
fn test_plume_geometry_standoff_matches_anchor() {
    // Terminal-shock standoff normalized by body diameter: anchor ~1.28
    // analytic at C_T = 4.04 (Fig. 55; consistently slightly underpredicted).
    let g = plume_at(6060.2);
    let standoff_norm = g.terminal_shock_standoff().value() / BODY_DIAMETER;
    assert!(
        (standoff_norm - 1.28).abs() < 0.15,
        "normalized standoff {standoff_norm} vs anchor ~1.28"
    );
    assert!(g.max_radius().value() > 0.0);
    assert!(g.penetration_length().value() >= g.terminal_shock_standoff().value());
}

#[test]
fn test_plume_geometry_responds_to_throttle() {
    // Dynamic-by-construction: two throttle settings -> two geometries, and a
    // larger jet drives a larger plume (radius, penetration, standoff all grow).
    let low = plume_at(6060.2); // C_T = 4.04
    let high = plume_at(14988.2); // C_T = 10.0
    assert!(high.max_radius().value() > low.max_radius().value());
    assert!(high.terminal_shock_standoff().value() > low.terminal_shock_standoff().value());
    assert!(high.penetration_length().value() > low.penetration_length().value());
}

#[test]
fn test_plume_rejects_outside_validity_envelope() {
    let ar = (R_EXIT / (D_THROAT / 2.0)).powi(2);
    let m_exit = inverse_area_mach_kernel(ar, GAMMA, FlowBranch::Supersonic).unwrap();
    let call = |mach_inf: f64, gamma_jet: f64, pr: f64| {
        cordell_braun_plume_boundary_kernel(
            Pressure::new(pt_jet_for(pr)).unwrap(),
            Temperature::new(T_T_JET).unwrap(),
            R_GAS,
            gamma_jet,
            m_exit,
            HALF_ANGLE,
            Length::new(D_THROAT).unwrap(),
            Length::new(R_EXIT).unwrap(),
            Length::new(L_CONE).unwrap(),
            Pressure::new(P_INF).unwrap(),
            mach_inf,
            GAMMA,
        )
    };
    // Freestream Mach outside [2, 4].
    assert!(
        matches!(
            call(5.0, GAMMA, 6060.2).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // Jet gamma outside [1.2, 1.4].
    assert!(
        matches!(
            call(M_INF, 1.5, 6060.2).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // Jet-penetration regime: exit pressure ratio below the blunt-flow
    // transition (very low thrust).
    assert!(
        matches!(
            call(M_INF, GAMMA, 50.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_plume_rejects_bad_nozzle_and_chamber_inputs() {
    // Full-parameter helper so the geometry/temperature/exit-Mach guards can be
    // exercised one at a time (all inside the validity envelope otherwise).
    let ar = (R_EXIT / (D_THROAT / 2.0)).powi(2);
    let m_exit = inverse_area_mach_kernel(ar, GAMMA, FlowBranch::Supersonic).unwrap();
    #[allow(clippy::too_many_arguments)]
    let call = |m_e: f64, half: f64, d_t: f64, r_e: f64, l_c: f64, t_t: f64, r_s: f64| {
        cordell_braun_plume_boundary_kernel(
            Pressure::new(pt_jet_for(6060.2)).unwrap(),
            Temperature::new(t_t).unwrap(),
            r_s,
            GAMMA,
            m_e,
            half,
            Length::new(d_t).unwrap(),
            Length::new(r_e).unwrap(),
            Length::new(l_c).unwrap(),
            Pressure::new(P_INF).unwrap(),
            M_INF,
            GAMMA,
        )
    };
    let ok = call(m_exit, HALF_ANGLE, D_THROAT, R_EXIT, L_CONE, T_T_JET, R_GAS);
    assert!(ok.is_ok(), "the nominal case must pass");
    // Subsonic nozzle exit.
    assert!(
        matches!(
            call(0.5, HALF_ANGLE, D_THROAT, R_EXIT, L_CONE, T_T_JET, R_GAS)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // Negative nozzle half-angle.
    assert!(
        matches!(
            call(m_exit, -0.1, D_THROAT, R_EXIT, L_CONE, T_T_JET, R_GAS)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    // Non-positive nozzle geometry.
    assert!(
        matches!(
            call(m_exit, HALF_ANGLE, 0.0, R_EXIT, L_CONE, T_T_JET, R_GAS)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            call(m_exit, HALF_ANGLE, D_THROAT, 0.0, L_CONE, T_T_JET, R_GAS)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    // Non-positive chamber temperature / gas constant.
    assert!(
        matches!(
            call(m_exit, HALF_ANGLE, D_THROAT, R_EXIT, L_CONE, 0.0, R_GAS)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            call(m_exit, HALF_ANGLE, D_THROAT, R_EXIT, L_CONE, T_T_JET, 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_plume_sub_kernels_reject_bad_inputs() {
    // Prandtl-Meyer requires gamma > 1.
    assert!(
        matches!(
            prandtl_meyer_kernel(2.0_f64, 1.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    // Choked mass flow: gamma <= 1 and non-positive throat /
    // chamber / gas-constant are rejected.
    // For air, m_dot·sqrt(T0)/(A*·p0) = 0.040418 (Anderson, Ch. 5): √(1.4/287)·(2/2.4)³.
    let mdot = choked_mass_flow_kernel(
        Area::new(1.0e-4_f64).unwrap(),
        Pressure::new(2.0e6).unwrap(),
        Temperature::new(3600.0).unwrap(),
        GAMMA,
        R_GAS,
    )
    .unwrap()
    .value();
    assert!(
        (mdot * 60.0 / 200.0 - 0.040_418_419_894_072_82).abs() < 1e-15,
        "{mdot}"
    );
    assert!(
        matches!(
            choked_mass_flow_kernel(
                Area::new(1.0e-4_f64).unwrap(),
                Pressure::new(2.0e6).unwrap(),
                Temperature::new(3000.0).unwrap(),
                1.0,
                R_GAS
            )
            .unwrap_err()
            .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            choked_mass_flow_kernel(
                Area::new(0.0_f64).unwrap(),
                Pressure::new(2.0e6).unwrap(),
                Temperature::new(3000.0).unwrap(),
                GAMMA,
                R_GAS
            )
            .unwrap_err()
            .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );

    // Terminal-shock Mach: zero jet stagnation pressure is a singularity.
    let pt_1 =
        srp_post_bow_shock_total_pressure_kernel(Pressure::new(P_INF).unwrap(), M_INF, GAMMA)
            .unwrap();
    assert!(
        matches!(
            srp_terminal_shock_mach_kernel(Pressure::new(0.0_f64).unwrap(), pt_1, GAMMA)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    // Post-bow-shock pressure requires a supersonic freestream.
    assert!(
        matches!(
            srp_post_bow_shock_total_pressure_kernel(Pressure::new(P_INF).unwrap(), 0.5, GAMMA)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    // Jet-edge Mach: gamma <= 1, non-positive exit pressure, and a backpressure
    // too high to expand the jet supersonically are all rejected.
    let p_exit = Pressure::new(pt_jet_for(6060.2) / 33.6).unwrap();
    assert!(
        matches!(
            srp_jet_edge_mach_kernel(4.0_f64, p_exit, pt_1, 1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            srp_jet_edge_mach_kernel(4.0_f64, Pressure::new(0.0).unwrap(), pt_1, GAMMA)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    // Backpressure >= a tiny exit pressure: the jet cannot expand supersonically.
    let tiny_exit = Pressure::new(1.0_f64).unwrap();
    assert!(
        matches!(
            srp_jet_edge_mach_kernel(1.0_f64, tiny_exit, pt_1, GAMMA)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_post_bow_shock_total_pressure_matches_the_rayleigh_pitot_table() {
    // P_T,1/P∞ at gamma = 1.4 is 5.640 at M = 2 and 12.06 at M = 3 (NACA 1135, Table II).
    for (mach, ratio) in [(2.0, 5.640_440_812_823_318), (3.0, 12.060_964_701_266_625)] {
        let p =
            srp_post_bow_shock_total_pressure_kernel(Pressure::new(P_INF).unwrap(), mach, GAMMA)
                .unwrap();
        assert!(
            (p.value() / P_INF - ratio).abs() < 1e-12 * ratio,
            "M = {mach}"
        );
    }
}

#[test]
fn test_plume_geometry_matches_a_second_implementation() {
    // Radius, standoff and penetration (m) from a Python transcription of the printed equations,
    // at C_T = 2, 4.04, 7 and 10.
    for (pr, radius, standoff, penetration) in [
        (
            3004.3,
            0.020_579_185_973_242,
            0.081_193_403_289_675,
            0.098_115_162_255_020,
        ),
        (
            6060.2,
            0.029_033_969_090_815,
            0.123_226_424_534_842,
            0.131_233_717_476_775,
        ),
        (
            10494.2,
            0.037_738_542_307_299,
            0.168_129_434_025_696,
            0.168_129_434_025_696,
        ),
        (
            14988.2,
            0.044_222_145_602_199,
            0.204_630_894_304_758,
            0.204_630_894_304_758,
        ),
    ] {
        let g = plume_at(pr);
        for (got, want) in [
            (g.max_radius().value(), radius),
            (g.terminal_shock_standoff().value(), standoff),
            (g.penetration_length().value(), penetration),
        ] {
            assert!(
                (got - want).abs() < 1e-10 * want,
                "PR {pr}: {got} vs {want}"
            );
        }
    }
    // Another jet gamma, freestream Mach and exit Mach.
    let g = cordell_braun_plume_boundary_kernel(
        Pressure::new(pt_jet_for(8000.0)).unwrap(),
        Temperature::new(T_T_JET).unwrap(),
        R_GAS,
        1.3,
        5.0,
        HALF_ANGLE,
        Length::new(D_THROAT).unwrap(),
        Length::new(R_EXIT).unwrap(),
        Length::new(L_CONE).unwrap(),
        Pressure::new(P_INF).unwrap(),
        3.0,
        GAMMA,
    )
    .unwrap();
    assert!((g.max_radius().value() - 0.014_877_005_096_496).abs() < 1e-11);
    assert!((g.terminal_shock_standoff().value() - 0.091_833_611_077_133).abs() < 1e-11);
}

#[test]
fn test_plume_geometry_in_f32_agrees_with_f64() {
    let wide = plume_at(6060.2);
    let g = cordell_braun_plume_boundary_kernel(
        Pressure::new(pt_jet_for(6060.2) as f32).unwrap(),
        Temperature::new(T_T_JET as f32).unwrap(),
        R_GAS as f32,
        GAMMA as f32,
        inverse_area_mach_kernel(
            ((R_EXIT / (D_THROAT / 2.0)).powi(2)) as f32,
            GAMMA as f32,
            FlowBranch::Supersonic,
        )
        .unwrap(),
        HALF_ANGLE as f32,
        Length::new(D_THROAT as f32).unwrap(),
        Length::new(R_EXIT as f32).unwrap(),
        Length::new(L_CONE as f32).unwrap(),
        Pressure::new(P_INF as f32).unwrap(),
        M_INF as f32,
        GAMMA as f32,
    )
    .unwrap();
    for (got, want) in [
        (g.max_radius().value(), wide.max_radius().value()),
        (
            g.terminal_shock_standoff().value(),
            wide.terminal_shock_standoff().value(),
        ),
        (
            g.penetration_length().value(),
            wide.penetration_length().value(),
        ),
    ] {
        assert!((got as f64 / want - 1.0).abs() < 1e-4, "{got} vs {want}");
    }
}

#[test]
fn test_plume_sub_kernels_refuse_non_finite_inputs() {
    let p = |x: f64| Pressure::new(x).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        for (err, message) in [
            (prandtl_meyer_kernel(bad, GAMMA).unwrap_err(), "Mach >= 1"),
            (
                prandtl_meyer_kernel(2.0, bad).unwrap_err(),
                "specific heats",
            ),
            (
                srp_terminal_shock_mach_kernel(p(1.0e7), p(1.0e4), bad).unwrap_err(),
                "specific heats",
            ),
            (
                srp_jet_edge_mach_kernel(bad, p(1.0e5), p(1.0e4), GAMMA).unwrap_err(),
                "supersonic",
            ),
            (
                srp_jet_edge_mach_kernel(4.0, p(1.0e5), p(1.0e4), bad).unwrap_err(),
                "specific heats",
            ),
            (
                srp_post_bow_shock_total_pressure_kernel(p(P_INF), bad, GAMMA).unwrap_err(),
                "Mach number must be finite",
            ),
            (
                choked_mass_flow_kernel(
                    Area::new(1.0e-4).unwrap(),
                    p(2.0e6),
                    Temperature::new(3000.0).unwrap(),
                    bad,
                    R_GAS,
                )
                .unwrap_err(),
                "specific heats",
            ),
            (
                choked_mass_flow_kernel(
                    Area::new(1.0e-4).unwrap(),
                    p(2.0e6),
                    Temperature::new(3000.0).unwrap(),
                    GAMMA,
                    bad,
                )
                .unwrap_err(),
                "Gas constant",
            ),
        ] {
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains(message)),
                "{message}: {err:?}"
            );
        }
    }
    let err = srp_post_bow_shock_total_pressure_kernel(p(0.0), M_INF, GAMMA).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("Freestream pressure")),
        "{err:?}"
    );
}

#[test]
fn test_jet_edge_mach_from_a_sonic_exit() {
    // At gamma = 1.4, P_T/P is 1.2^3.5 at M = 1 and 1.8^3.5 at M = 2.
    let p_exit = Pressure::new(1.0e6 / 1.2_f64.powf(3.5)).unwrap();
    let pt_1 = Pressure::new(1.0e6 / 1.8_f64.powf(3.5)).unwrap();
    let m = srp_jet_edge_mach_kernel(1.0, p_exit, pt_1, GAMMA).unwrap();
    assert!((m - 2.0).abs() < 1e-12, "{m}");
}

#[test]
fn test_terminal_shock_refuses_a_pressure_ratio_beyond_the_bracket() {
    // The stagnation-pressure ratio across a shock at M = 1000 is 3.6e-13 at gamma = 1.4.
    let err = srp_terminal_shock_mach_kernel(
        Pressure::new(1.0e13_f64).unwrap(),
        Pressure::new(1.0).unwrap(),
        GAMMA,
    )
    .unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m) if m.contains("solve bracket")),
        "{err:?}"
    );
}

#[test]
fn test_choked_mass_flow_refuses_each_zero_input() {
    for (area, p0, t0, r_specific) in [
        (0.0, 2.0e6, 3000.0, R_GAS),
        (1.0e-4, 0.0, 3000.0, R_GAS),
        (1.0e-4, 2.0e6, 0.0, R_GAS),
        (1.0e-4, 2.0e6, 3000.0, 0.0),
    ] {
        let err = choked_mass_flow_kernel(
            Area::new(area).unwrap(),
            Pressure::new(p0).unwrap(),
            Temperature::new(t0).unwrap(),
            GAMMA,
            r_specific,
        )
        .unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::Singularity(_)),
            "A* = {area}, p0 = {p0}, T0 = {t0}, R_s = {r_specific}: {err:?}"
        );
    }
}

/// The nozzle and the flow of one plume case.
struct PlumeCase {
    pr: f64,
    t0: f64,
    r_specific: f64,
    gamma_jet: f64,
    exit_mach: f64,
    half_angle: f64,
    r_exit: f64,
    l_cone: f64,
    mach_inf: f64,
}

/// A converging nozzle with a sonic, axial exit in the plane of its throat.
const SONIC_NOZZLE: PlumeCase = PlumeCase {
    pr: 1000.0,
    t0: T_T_JET,
    r_specific: R_GAS,
    gamma_jet: 1.2,
    exit_mach: 1.0,
    half_angle: 0.0,
    r_exit: 0.00165,
    l_cone: 0.0,
    mach_inf: 4.0,
};

fn plume_of(
    case: PlumeCase,
) -> Result<deep_causality_physics::PlumeGeometry<f64>, deep_causality_physics::PhysicsError> {
    cordell_braun_plume_boundary_kernel(
        Pressure::new(pt_jet_for(case.pr)).unwrap(),
        Temperature::new(case.t0).unwrap(),
        case.r_specific,
        case.gamma_jet,
        case.exit_mach,
        case.half_angle,
        Length::new(0.0033).unwrap(),
        Length::new(case.r_exit).unwrap(),
        Length::new(case.l_cone).unwrap(),
        Pressure::new(P_INF).unwrap(),
        case.mach_inf,
        GAMMA,
    )
}

#[test]
fn test_plume_at_the_corner_of_the_validity_envelope() {
    // Gamma 1.2, freestream Mach 4 and a sonic exit are all inside the envelope. The values are
    // from the Python transcription.
    let g = plume_of(SONIC_NOZZLE).unwrap();
    for (got, want) in [
        (g.max_radius().value(), 0.002_864_230_875_113),
        (g.terminal_shock_standoff().value(), 0.021_148_108_785_581),
        (g.penetration_length().value(), 0.025_312_507_771_183),
    ] {
        assert!((got - want).abs() < 1e-9 * want, "{got} vs {want}");
    }
}

#[test]
fn test_plume_names_the_condition_it_refuses() {
    for (case, message) in [
        (
            PlumeCase {
                gamma_jet: 1.19,
                ..SONIC_NOZZLE
            },
            "Jet gamma outside",
        ),
        (
            PlumeCase {
                mach_inf: 4.01,
                ..SONIC_NOZZLE
            },
            "Freestream Mach outside",
        ),
        (
            PlumeCase {
                exit_mach: 0.99,
                ..SONIC_NOZZLE
            },
            "exit flow must be supersonic",
        ),
        (
            PlumeCase {
                t0: 0.0,
                ..SONIC_NOZZLE
            },
            "Chamber temperature and gas constant",
        ),
        (
            PlumeCase {
                r_specific: 0.0,
                ..SONIC_NOZZLE
            },
            "Chamber temperature and gas constant",
        ),
        (
            PlumeCase {
                r_exit: 0.0,
                ..SONIC_NOZZLE
            },
            "Nozzle geometry",
        ),
        (
            PlumeCase {
                pr: 10.0,
                ..SONIC_NOZZLE
            },
            "blunt-flow transition",
        ),
        // The exit pressure is 8 P∞ and P_T,1 is 21 P∞, so the jet turns inward at its edge.
        (
            PlumeCase {
                pr: 293.861_774,
                gamma_jet: 1.4,
                exit_mach: 3.0,
                ..SONIC_NOZZLE
            },
            "Charwat shape parameters",
        ),
        // An exit far wider than its Mach number allows carries more than the throat flow.
        (
            PlumeCase {
                pr: 65_092.0,
                gamma_jet: 1.28,
                exit_mach: 1.2,
                half_angle: 0.03,
                r_exit: 0.008,
                l_cone: 0.03,
                mach_inf: 3.0,
                ..SONIC_NOZZLE
            },
            "Mass-flow scaling parameter",
        ),
    ] {
        let text = format!("{:?}", plume_of(case).unwrap_err());
        assert!(text.contains(message), "{message}: {text}");
    }
}

#[test]
fn test_plume_kernels_refuse_non_finite_states() {
    let p = |v: f64| Pressure::new_unchecked(v);
    for err in [
        srp_terminal_shock_mach_kernel(p(f64::NAN), p(1.0e5), 1.4).unwrap_err(),
        srp_terminal_shock_mach_kernel(p(1.0e6), p(f64::NAN), 1.4).unwrap_err(),
        srp_jet_edge_mach_kernel(3.0, p(f64::INFINITY), p(1.0e5), 1.4).unwrap_err(),
        srp_jet_edge_mach_kernel(3.0, p(1.0e5), p(f64::NAN), 1.4).unwrap_err(),
        // R_s·T₀ is infinite, and √(γ/∞) = 0 would give a mass flow of zero.
        choked_mass_flow_kernel(
            Area::new(1.0e-3).unwrap(),
            p(1.0e6),
            Temperature::new_unchecked(f64::INFINITY),
            1.4,
            287.0,
        )
        .unwrap_err(),
    ] {
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("finite")),
            "{err:?}"
        );
    }
}
