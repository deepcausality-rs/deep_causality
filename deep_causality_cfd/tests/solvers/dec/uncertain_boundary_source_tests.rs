/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Group U — the cross-domain `UncertainBoundarySource` (`add-boundary-zone-abstraction`).
//!
//! The source is exercised **standalone** — only `MaybeUncertain<R>` and an `EffectLog`, no
//! fluid-dynamics type — to pin its domain-agnostic contract: a present sample resolves to its
//! collapsed value and updates the last-good; a dropout returns the last-good and (at the default
//! verbosity) records a dropout entry. The fluid `UncertainInflowZone` is one application of it,
//! and its Group-C tests pass bit-for-bit through this source.

use deep_causality_cfd::{DropoutVerbosity, UncertainBoundarySource};
use deep_causality_core::EffectLog;
use deep_causality_haft::LogSize;
use deep_causality_uncertain::{MaybeUncertain, Uncertain, UncertainBool};

fn fast_source(default_value: f64) -> UncertainBoundarySource<f64> {
    UncertainBoundarySource::new(default_value)
        .with_presence_gate(0.5, 0.9, 0.1, 64)
        .with_collapse_samples(16)
}

#[test]
fn present_sample_resolves_to_its_value_and_updates_last_good() {
    let source = fast_source(0.0);
    let mut last_good = 0.0;
    let sample = MaybeUncertain::<f64>::from_uncertain(Uncertain::normal(3.0, 0.01));

    let (value, dropout) = source.resolve(&sample, &mut last_good, 0).unwrap();
    assert!(!dropout, "a present sample must not be a dropout");
    assert!(
        (value - 3.0).abs() < 0.1,
        "resolved value {value} far from 3.0"
    );
    assert!(
        (last_good - value).abs() < 1e-12,
        "last-good must update to the resolved value"
    );
}

#[test]
fn dropout_returns_last_good_and_records_at_default_verbosity() {
    let source = fast_source(0.0);
    let mut last_good = 2.5; // a prior present value.
    let absent = MaybeUncertain::<f64>::always_none();

    let (value, dropout) = source.resolve(&absent, &mut last_good, 0).unwrap();
    assert!(dropout, "an absent sample must be a dropout");
    assert_eq!(value, 2.5, "a dropout returns the last-good value");
    assert_eq!(last_good, 2.5, "a dropout must not change the last-good");

    let mut logs = EffectLog::new();
    source.record(&mut logs, 7, dropout, false, last_good);
    assert_eq!(logs.len(), 1, "EachDropout records each dropout");
    assert!(
        format!("{logs}").contains("dropout"),
        "the dropout is recorded in the log"
    );
}

#[test]
fn transition_verbosity_records_only_onset_and_recovery() {
    let source = fast_source(0.0).with_verbosity(DropoutVerbosity::Transitions);
    let mut logs = EffectLog::new();

    // onset (dropout after present), continued dropout, recovery (present after dropout).
    source.record(&mut logs, 1, true, false, 1.0); // ONSET
    source.record(&mut logs, 2, true, true, 1.0); // continued — no record
    source.record(&mut logs, 3, false, true, 1.0); // RECOVERY
    assert_eq!(logs.len(), 2, "only the two transitions are recorded");
    let log = format!("{logs}");
    assert!(
        log.contains("ONSET") && log.contains("RECOVERY"),
        "log: {log}"
    );
}

#[test]
fn verbosity_getter_reports_configured_level() {
    let default_src = UncertainBoundarySource::new(0.0);
    assert_eq!(default_src.verbosity(), DropoutVerbosity::EachDropout);

    let transitions =
        UncertainBoundarySource::new(0.0).with_verbosity(DropoutVerbosity::Transitions);
    assert_eq!(transitions.verbosity(), DropoutVerbosity::Transitions);
}

/// A *present* sample whose collapsed mean is non-finite (a point mass at
/// NaN) is treated as a dropout: the source returns the last-good value and
/// leaves it unchanged. Drives the `Ok(_)` non-finite arm of `resolve`.
#[test]
fn present_but_non_finite_mean_is_a_dropout() {
    let source = fast_source(0.0);
    let mut last_good = 4.0; // a prior present value.
    let nan_sample = MaybeUncertain::<f64>::from_uncertain(Uncertain::<f64>::point(f64::NAN));

    let (value, dropout) = source.resolve(&nan_sample, &mut last_good, 0).unwrap();
    assert!(dropout, "a non-finite mean must be treated as a dropout");
    assert_eq!(value, 4.0, "a dropout returns the last-good value");
    assert_eq!(last_good, 4.0, "a dropout must not change the last-good");
}

// Opt-in QMC collapse: a present sample resolves to its (variance-reduced) mean, and the collapse
// is reproducible: the Sobol shift is `base + step`.
#[test]
fn qmc_collapse_resolves_present_sample_reproducibly() {
    let source = UncertainBoundarySource::new(0.0)
        .with_presence_gate(0.5, 0.9, 0.1, 64)
        .with_collapse_samples(64)
        .with_qmc_collapse(0x1234_5678);
    let sample = MaybeUncertain::<f64>::from_uncertain(Uncertain::normal(3.0, 0.05));

    let mut lg1 = 0.0;
    let (v1, d1) = source.resolve(&sample, &mut lg1, 0).unwrap();
    let mut lg2 = 0.0;
    let (v2, d2) = source.resolve(&sample, &mut lg2, 0).unwrap();

    assert!(!d1 && !d2, "a present sample must not be a dropout");
    assert!(
        (v1 - 3.0).abs() < 0.1,
        "QMC-collapsed value {v1} far from 3.0"
    );
    assert_eq!(
        v1, v2,
        "QMC collapse of the same sample must be reproducible"
    );
    assert!(
        (lg1 - v1).abs() < 1e-12,
        "last-good must update to the resolved value"
    );
}

/// A present sample whose QMC collapse fails (a branch-divergent
/// `ConditionalOp` is not QMC-eligible) propagates the underlying
/// `UncertainError` out of `resolve` — the non-presence `Err` arm.
#[test]
fn qmc_collapse_of_ineligible_sample_returns_error() {
    let source = UncertainBoundarySource::new(0.0)
        .with_presence_gate(0.5, 0.9, 0.1, 64)
        .with_collapse_samples(64)
        .with_qmc_collapse(0x0BAD_5EED);

    // Branches draw different distributions: QMC rejects the tree as non-static.
    let cond = UncertainBool::<f64>::point(true);
    let dynamic = Uncertain::<f64>::conditional(
        cond,
        Uncertain::normal(1.0, 0.1),
        Uncertain::normal(5.0, 0.1),
    );
    let sample = MaybeUncertain::<f64>::from_uncertain(dynamic);

    let mut last_good = 0.0;
    let err = source.resolve(&sample, &mut last_good, 0).unwrap_err();
    assert!(
        format!("{err}").to_lowercase().contains("static")
            || format!("{err}").to_lowercase().contains("qmc"),
        "expected a QMC static-structure error, got: {err}"
    );
}

/// The QMC shift is `base + step`: moving one unit from the seed to the step gives the same value, and
/// another step gives another realization. The sample count matters too.
#[test]
fn the_qmc_shift_is_the_base_seed_plus_the_step() {
    let collapse = |samples: usize, base: u64, step: u64| {
        let sample = MaybeUncertain::<f64>::from_uncertain(Uncertain::normal(3.0, 0.5));
        UncertainBoundarySource::new(0.0)
            .with_presence_gate(0.5, 0.9, 0.1, 64)
            .with_collapse_samples(samples)
            .with_qmc_collapse(base)
            .resolve(&sample, &mut 0.0, step)
            .unwrap()
            .0
    };
    assert_eq!(collapse(16, 40, 2), collapse(16, 41, 1));
    assert_eq!(collapse(16, u64::MAX, 3), collapse(16, 0, 2));
    assert_ne!(collapse(16, 40, 2), collapse(16, 40, 3));
    assert_ne!(collapse(16, 40, 2), collapse(32, 40, 2));
}

/// With a gate seed the decision on a half-present sample replays, and depends on the step.
#[test]
fn a_seeded_gate_replays_its_decisions() {
    let decisions = |seed: u64| -> Vec<bool> {
        let source = fast_source(0.0).with_gate_seed(seed);
        (0..64)
            .map(|step| {
                let sample = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(
                    0.5,
                    Uncertain::normal(3.0, 0.01),
                );
                source.resolve(&sample, &mut 0.0, step).unwrap().1
            })
            .collect()
    };
    let first = decisions(7);
    assert_eq!(first, decisions(7));
    assert!(first.contains(&true) && first.contains(&false), "{first:?}");
    assert_ne!(first, decisions(1_000));
}
