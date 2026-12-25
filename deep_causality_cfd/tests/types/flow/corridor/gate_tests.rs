/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The [`CyberneticCorrect`] bounded-correction gate on the corridor path, where the envelope
//! carries no burn axes.

use super::{ctx, field, gate};
use deep_causality_cfd::{BankCorrection, PhysicsStage};
use deep_causality_haft::LogSize;

#[test]
fn correction_clamps_bank_into_the_envelope() {
    let mut f = field();
    f.set_scalar("heat_flux", vec![1.0e5]); // within
    f.set_scalar("g_load", vec![3.0]); // within
    f.set_control_action(1.2); // desired bank beyond the 0.5 cap

    gate().apply(&ctx(0), &mut f).expect("gate applies");
    assert_eq!(f.control_action(), Some(0.5), "bank clamped to +max");
    assert_eq!(f.log().len(), 1, "the bounding is logged");
}

#[test]
fn correction_clamps_negative_bank() {
    let mut f = field();
    f.set_control_action(-3.0);
    gate().apply(&ctx(0), &mut f).expect("gate applies");
    assert_eq!(f.control_action(), Some(-0.5), "bank clamped to -max");
}

#[test]
fn in_envelope_command_passes_through_unchanged() {
    let mut f = field();
    f.set_scalar("heat_flux", vec![2.0e5]);
    f.set_control_action(0.2); // already inside [-0.5, 0.5]
    gate().apply(&ctx(0), &mut f).expect("gate applies");
    assert_eq!(f.control_action(), Some(0.2));
    assert!(f.log().is_empty(), "an unchanged command is not logged");
}

#[test]
fn heat_breach_returns_entropy_and_logs() {
    let mut f = field();
    f.set_scalar("heat_flux", vec![2.0e6]); // above the 1e6 ceiling
    f.set_control_action(0.1);
    let result = gate().apply(&ctx(0), &mut f);
    assert!(result.is_err(), "an unrecoverable breach short-circuits");
    assert_eq!(f.log().len(), 1);
}

#[test]
fn g_load_breach_returns_entropy() {
    let mut f = field();
    f.set_scalar("g_load", vec![20.0]); // above the 12 g ceiling
    f.set_control_action(0.1);
    assert!(gate().apply(&ctx(0), &mut f).is_err());
}

#[test]
fn absent_sensor_fields_are_treated_as_zero_and_safe() {
    let mut f = field();
    f.set_control_action(0.3);
    // No heat_flux / g_load fields → sensed as zero → inside envelope.
    gate().apply(&ctx(0), &mut f).expect("gate applies");
    assert_eq!(f.control_action(), Some(0.3));
}

#[test]
fn gate_is_deterministic() {
    let build = || {
        let mut f = field();
        f.set_scalar("heat_flux", vec![5.0e5]);
        f.set_scalar("g_load", vec![6.0]);
        f.set_control_action(0.9);
        f
    };
    let mut a = build();
    let mut b = build();
    gate().apply(&ctx(0), &mut a).expect("applies");
    gate().apply(&ctx(0), &mut b).expect("applies");
    assert_eq!(a.control_action(), b.control_action());
    assert_eq!(a.control_action(), Some(0.5));
}

#[test]
fn bank_correction_value_equality() {
    assert_eq!(
        BankCorrection::Clamped(0.5_f64),
        BankCorrection::Clamped(0.5)
    );
    assert_ne!(
        BankCorrection::Clamped(0.5_f64),
        BankCorrection::NoSafeAction
    );
}

#[test]
fn a_nan_reading_command_or_limit_is_a_breach() {
    use deep_causality_cfd::{CyberneticCorrect, SafetyEnvelope};
    let nan = f64::NAN;
    for name in ["heat_flux", "g_load"] {
        let mut f = field();
        f.set_scalar(name, vec![1.0, nan, 2.0]);
        assert!(gate().apply(&ctx(0), &mut f).is_err(), "{name}");
    }
    for command in [nan, f64::INFINITY, f64::NEG_INFINITY] {
        let mut f = field();
        f.set_control_action(command);
        assert!(gate().apply(&ctx(0), &mut f).is_err(), "{command}");
    }

    for envelope in [
        SafetyEnvelope::new(nan, 12.0, 0.5),
        SafetyEnvelope::new(1.0e6, nan, 0.5),
        SafetyEnvelope::new(1.0e6, 12.0, nan),
        SafetyEnvelope::new(1.0e6, 12.0, -0.5),
    ] {
        let mut f = field();
        f.set_control_action(0.1);
        let gate = CyberneticCorrect::new(envelope);
        assert!(gate.apply(&ctx(0), &mut f).is_err(), "{envelope:?}");
        assert_eq!(f.control_action(), Some(0.1), "no command is emitted");
    }
}

#[test]
fn readings_on_the_ceilings_and_infinite_ceilings_are_admitted() {
    use deep_causality_cfd::{CyberneticCorrect, SafetyEnvelope};
    let mut f = field();
    f.set_scalar("heat_flux", vec![1.0e6]);
    f.set_scalar("g_load", vec![12.0]);
    gate().apply(&ctx(0), &mut f).expect("on the ceilings");

    let inf = f64::INFINITY;
    f.set_control_action(3.0);
    CyberneticCorrect::new(SafetyEnvelope::new(inf, inf, inf))
        .apply(&ctx(0), &mut f)
        .expect("no limits");
    assert_eq!(f.control_action(), Some(3.0));
}
