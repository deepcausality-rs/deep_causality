/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The MMS-verification CfdFlow solver kind, across every regime (the "all regimes" showcase):
//! each regime's pointwise kernel is checked against an exact manufactured reference through the
//! same `CfdFlow::verify_mms` DSL surface.

use deep_causality_cfd::{CfdFlow, Regime};

/// The regime showcase: incompressible, Euler, Stokes, and compressible are all reachable
/// through `CfdFlow::verify_mms`, and each kernel reproduces its manufactured reference to
/// machine precision.
#[test]
fn every_regime_verifies_against_its_manufactured_solution() {
    let nu = 0.1_f64;
    let rho = 1.0_f64;

    for regime in [
        Regime::Incompressible,
        Regime::Euler,
        Regime::Stokes,
        Regime::Compressible,
    ] {
        let report = CfdFlow::verify_mms::<f64>("regime-mms")
            .regime(regime)
            .viscosity(nu)
            .density(rho)
            .run()
            .unwrap_or_else(|e| panic!("{regime:?} MMS runs: {e}"));

        let err = report.series("mms_error").expect("mms_error series")[0];
        assert!(
            err < 1e-12,
            "{regime:?} kernel error {err} exceeds the manufactured tolerance"
        );
    }
}

/// The incompressible Taylor–Green decay is reproduced exactly: the kernel residual against
/// `∂u/∂t = −2ν u` is at machine zero.
#[test]
fn incompressible_taylor_green_decay_is_exact() {
    let report = CfdFlow::verify_mms::<f64>("tgv-mms")
        .regime(Regime::Incompressible)
        .viscosity(0.1)
        .density(1.0)
        .run()
        .expect("incompressible MMS runs");
    assert!(report.series("mms_error").expect("mms_error")[0] < 1e-13);
}

/// The compressible regime additionally pins the continuity residual at the divergence-free
/// manufactured state.
#[test]
fn compressible_regime_pins_continuity() {
    let report = CfdFlow::verify_mms::<f64>("compressible-mms")
        .regime(Regime::Compressible)
        .viscosity(0.05)
        .density(1.2)
        .run()
        .expect("compressible MMS runs");
    assert!(report.series("mms_error").expect("mms_error")[0] < 1e-12);
    assert!(
        report
            .series("continuity_error")
            .expect("continuity_error series")[0]
            < 1e-13,
        "the divergence-free manufactured state has zero continuity residual"
    );
}

/// Verification works at reduced precision too (the DSL is precision-generic): the f32 kernel
/// still reproduces the reference within the f32 tolerance.
#[test]
fn verification_is_precision_generic() {
    let report = CfdFlow::verify_mms::<f32>("tgv-mms-f32")
        .regime(Regime::Incompressible)
        .viscosity(0.1_f32)
        .density(1.0_f32)
        .run()
        .expect("f32 MMS runs");
    assert!(report.series("mms_error").expect("mms_error")[0] < 1e-6);
}

/// Air and water properties exercise the `1/ρ` and `μ = ρν` factors that `ρ = 1` hides.
fn every_regime_at<R: deep_causality_cfd::CfdScalar>(tolerance: f64) {
    let lift = |x: f64| R::from_f64(x).expect("lifts");
    for (rho, nu) in [(1.225, 1.48e-5), (998.0, 1.0e-6), (0.02, 3.0e-3)] {
        for regime in [
            Regime::Incompressible,
            Regime::Euler,
            Regime::Stokes,
            Regime::Compressible,
        ] {
            let report = CfdFlow::verify_mms::<R>("fluids")
                .regime(regime)
                .viscosity(lift(nu))
                .density(lift(rho))
                .run()
                .expect("runs");
            // The Stokes balance is between terms of size G/ρ = 100/ρ; the others are O(1).
            let scale = if regime == Regime::Stokes {
                100.0 / rho
            } else {
                1.0
            };
            let err = report.series("mms_error").expect("mms_error")[0];
            assert!(
                err <= lift(tolerance * scale),
                "{regime:?} at rho {rho}: {err}"
            );
        }
    }
}

#[test]
fn every_regime_verifies_for_real_fluids_at_every_scalar() {
    every_regime_at::<deep_causality_num::BFloat16>(3e-2);
    every_regime_at::<f32>(1e-6);
    every_regime_at::<f64>(1e-14);
    every_regime_at::<deep_causality_num::Float106>(1e-28);
}

#[test]
fn stokes_without_viscosity_is_refused() {
    let err = CfdFlow::verify_mms::<f64>("inviscid")
        .regime(Regime::Stokes)
        .viscosity(0.0)
        .run()
        .expect_err("Poiseuille flow needs a viscosity");
    assert!(err.to_string().contains("positive viscosity"), "{err}");
}

#[test]
fn the_residual_is_measured_and_not_a_constant_zero() {
    // Stokes subtracts `ν·G/(ρν)` from `G/ρ` and the compressible regime divides `ρν` by `ρ` again.
    // Neither round trip is exact in binary for every (ρ, ν), so over a set of fluids a measured
    // residual is non-zero somewhere, and it never exceeds a few units in the last place.
    for regime in [Regime::Stokes, Regime::Compressible] {
        let mut largest = 0.0_f64;
        for i in 1..=20 {
            let (rho, nu) = (0.1 * f64::from(i) + 0.03, 0.07 * f64::from(i) + 0.01);
            let report = CfdFlow::verify_mms::<f64>("rounding")
                .regime(regime)
                .viscosity(nu)
                .density(rho)
                .run()
                .expect("runs");
            let scale = if regime == Regime::Stokes {
                100.0 / rho
            } else {
                nu
            };
            let err = report.series("mms_error").expect("mms_error")[0] / scale;
            assert!(err < 8.0 * f64::EPSILON, "{regime:?}: {err}");
            largest = largest.max(err);
        }
        assert!(largest > 0.0, "{regime:?} reports no rounding at all");
    }
}

#[test]
fn an_inviscid_taylor_green_vortex_is_steady() {
    for regime in [Regime::Incompressible, Regime::Compressible] {
        let report = CfdFlow::verify_mms::<f64>("inviscid")
            .regime(regime)
            .viscosity(0.0)
            .run()
            .expect("runs");
        assert_eq!(report.series("mms_error").expect("mms_error")[0], 0.0);
    }
}

#[test]
fn a_fluid_outside_the_scalar_range_is_refused() {
    for (regime, rho, nu) in [
        (Regime::Stokes, 1.0e200, 1.0e200),       // rho * nu overflows
        (Regime::Compressible, 1.0e200, 1.0e200), // rho * nu overflows
        (Regime::Incompressible, 1.0, 1.0e308),   // 2 * nu overflows
    ] {
        let result = CfdFlow::verify_mms::<f64>("overflow")
            .regime(regime)
            .viscosity(nu)
            .density(rho)
            .run();
        assert!(result.is_err(), "{regime:?}");
    }
}
