/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The edges of probabilistic presence: the two certain presences, absence through every operator,
//! and the gate.

use deep_causality_stats::utils_tests::sampling::{ks_bound, ks_distance};
use deep_causality_uncertain::{MaybeUncertain, SampleSession, Uncertain, UncertainError};

const SEED: u64 = 0x5EED_2026;

/// The two certain presences are certain at every index, not merely usually.
#[test]
fn the_certain_presences_hold_at_every_index() {
    let mut session = SampleSession::seeded(SEED);
    let present = MaybeUncertain::<f64>::from_value(4.5);
    let absent = MaybeUncertain::<f64>::always_none();

    for _ in 0..64 {
        assert_eq!(present.sample(&mut session).expect("draw"), Some(4.5));
        assert_eq!(absent.sample(&mut session).expect("draw"), None);
    }
}

/// A presence probability of zero is never present; of one, always. The endpoints are exact.
#[test]
fn the_presence_endpoints_are_exact() {
    let mut session = SampleSession::seeded(SEED);
    let never = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.0, Uncertain::point(1.0));
    let always = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(1.0, Uncertain::point(1.0));

    for _ in 0..64 {
        assert_eq!(never.sample(&mut session).expect("draw"), None);
        assert_eq!(always.sample(&mut session).expect("draw"), Some(1.0));
    }
}

/// A presence probability outside `[0, 1]` is refused when the presence channel is drawn.
#[test]
fn a_presence_probability_outside_the_unit_interval_is_refused() {
    let mut session = SampleSession::seeded(SEED);

    for bad in [-0.5, 1.5, f64::NAN] {
        let m = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(bad, Uncertain::point(1.0));
        assert!(
            matches!(
                m.sample(&mut session),
                Err(UncertainError::BernoulliDistributionError(_))
            ),
            "a presence probability of {bad} must be refused"
        );
    }
}

/// Absence propagates through **every** binary operator, not merely addition.
#[test]
fn absence_propagates_through_every_binary_operator() {
    let mut session = SampleSession::seeded(SEED);
    let present = MaybeUncertain::<f64>::from_value(6.0);
    let absent = MaybeUncertain::<f64>::always_none();

    let cases = [
        ("add", present.clone() + absent.clone()),
        ("sub", present.clone() - absent.clone()),
        ("mul", present.clone() * absent.clone()),
        ("div", present.clone() / absent.clone()),
        ("add, absent on the left", absent.clone() + present.clone()),
        ("sub, absent on the left", absent.clone() - present.clone()),
        ("mul, absent on the left", absent.clone() * present.clone()),
        ("div, absent on the left", absent.clone() / present.clone()),
    ];

    for (label, combined) in cases {
        assert_eq!(
            combined.sample(&mut session).expect("draw"),
            None,
            "{label}: one absent operand must make the result absent"
        );
    }
}

/// Two present operands combine by value, with the right arithmetic on each operator.
#[test]
fn two_present_operands_combine_by_value() {
    let mut session = SampleSession::seeded(SEED);
    let six = MaybeUncertain::<f64>::from_value(6.0);
    let two = MaybeUncertain::<f64>::from_value(2.0);

    assert_eq!(
        (six.clone() + two.clone())
            .sample(&mut session)
            .expect("draw"),
        Some(8.0)
    );
    assert_eq!(
        (six.clone() - two.clone())
            .sample(&mut session)
            .expect("draw"),
        Some(4.0)
    );
    assert_eq!(
        (six.clone() * two.clone())
            .sample(&mut session)
            .expect("draw"),
        Some(12.0)
    );
    assert_eq!(
        (six.clone() / two.clone())
            .sample(&mut session)
            .expect("draw"),
        Some(3.0)
    );
}

/// Subtraction is not commutative here either — the sign must survive presence propagation.
#[test]
fn subtraction_keeps_its_sign_through_presence() {
    let mut session = SampleSession::seeded(SEED);
    let six = MaybeUncertain::<f64>::from_value(6.0);
    let ten = MaybeUncertain::<f64>::from_value(10.0);

    assert_eq!(
        (six.clone() - ten.clone())
            .sample(&mut session)
            .expect("draw"),
        Some(-4.0)
    );
    assert_eq!((ten - six).sample(&mut session).expect("draw"), Some(4.0));
}

/// Negation touches the value and leaves presence alone: negating an absent quantity leaves it
/// absent rather than making it present.
#[test]
fn negation_leaves_presence_alone() {
    let mut session = SampleSession::seeded(SEED);

    assert_eq!(
        (-MaybeUncertain::<f64>::from_value(3.0))
            .sample(&mut session)
            .expect("draw"),
        Some(-3.0)
    );
    assert_eq!(
        (-MaybeUncertain::<f64>::always_none())
            .sample(&mut session)
            .expect("draw"),
        None
    );
}

/// `is_some` and `is_none` are complements at every index.
#[test]
fn is_some_and_is_none_are_complements() {
    let session = SampleSession::seeded(SEED);
    let intermittent =
        MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.5, Uncertain::point(1.0));

    let some = intermittent.is_some();
    let none = intermittent.is_none();

    let mut seen_true = false;
    let mut seen_false = false;
    for index in 0..64 {
        let s = some.sample_at(&session, index).expect("draw");
        let n = none.sample_at(&session, index).expect("draw");
        assert_ne!(s, n, "presence and absence must disagree at index {index}");
        seen_true |= s;
        seen_false |= !s;
    }
    assert!(
        seen_true && seen_false,
        "a fair presence must show both faces"
    );
}

/// The gate lifts a certainly-present value and refuses a certainly-absent one, with a typed
/// presence error rather than a sampling one.
#[test]
fn the_gate_lifts_the_present_and_refuses_the_absent() {
    let session = SampleSession::seeded(SEED);
    let present = MaybeUncertain::<f64>::from_value(9.0);
    let absent = MaybeUncertain::<f64>::always_none();

    let lifted = present
        .lift_to_uncertain(&session, 0.5, 0.95, 0.05, 500)
        .expect("a certainly-present value lifts");
    assert_eq!(lifted.sample_at(&session, 0).expect("draw"), 9.0);

    assert!(
        matches!(
            absent.lift_to_uncertain(&session, 0.5, 0.95, 0.05, 500),
            Err(UncertainError::PresenceError(_))
        ),
        "absence must be a presence error, not a sampling failure"
    );
}

/// The gate follows its threshold: one presence probability, two thresholds either side of it.
#[test]
fn the_gate_follows_its_threshold() {
    let session = SampleSession::seeded(SEED);
    let mostly = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.8, Uncertain::point(1.0));

    assert!(
        mostly
            .lift_to_uncertain(&session, 0.5, 0.95, 0.05, 1000)
            .is_ok(),
        "presence of 0.8 clears a threshold of 0.5"
    );
    assert!(
        matches!(
            mostly.lift_to_uncertain(&session, 0.98, 0.95, 0.01, 1000),
            Err(UncertainError::PresenceError(_))
        ),
        "presence of 0.8 does not clear a threshold of 0.98"
    );
}

/// The entropy delegation reaches the same path with its arguments in the right order.
#[test]
fn the_entropy_delegation_reaches_the_same_path() {
    let present = MaybeUncertain::<f64>::from_value(2.0);
    let absent = MaybeUncertain::<f64>::always_none();

    assert_eq!(
        present
            .lift_to_uncertain_from_entropy(0.5, 0.95, 0.05, 300)
            .expect("a certainly-present value lifts"),
        Uncertain::point(2.0)
    );
    assert!(matches!(
        absent.lift_to_uncertain_from_entropy(0.5, 0.95, 0.05, 300),
        Err(UncertainError::PresenceError(_))
    ));

    // Each argument in its own place: a presence of 0.5 is above a threshold of 0.1 and below one
    // of 0.9, by a margin a budget of 2000 decides.
    let coin = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.5, Uncertain::point(2.0));
    assert!(
        coin.lift_to_uncertain_from_entropy(0.1, 0.999, 0.05, 2000)
            .is_ok()
    );
    assert!(matches!(
        coin.lift_to_uncertain_from_entropy(0.9, 0.999, 0.05, 2000),
        Err(UncertainError::PresenceError(_))
    ));
    assert_eq!(present.sample_from_entropy().expect("draw"), Some(2.0));
    assert_eq!(absent.sample_from_entropy().expect("draw"), None);
}

/// Equality is on both channels, so neither can differ without being noticed.
#[test]
fn equality_is_on_both_channels() {
    let a = MaybeUncertain::<f64>::from_value(1.0);
    assert_eq!(a, MaybeUncertain::<f64>::from_value(1.0));

    assert_ne!(
        a,
        MaybeUncertain::<f64>::from_value(2.0),
        "a different value channel is a different quantity"
    );
    assert_ne!(
        a,
        MaybeUncertain::<f64>::from_bernoulli_and_uncertain(1.0, Uncertain::point(1.0)),
        "a certain presence and a Bernoulli presence of one are different graphs"
    );
    assert_ne!(
        MaybeUncertain::<f64>::always_none(),
        MaybeUncertain::<f64>::from_value(0.0),
        "absent-with-zero is not present-with-zero"
    );
}

/// The presence drawn with a value is the one `is_some` draws at the same index.
#[test]
fn presence_and_is_some_agree_at_every_index() {
    let session = SampleSession::seeded(SEED);
    let mut walking = SampleSession::seeded(SEED);
    let m = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.5, Uncertain::normal(0.0, 1.0));

    let presence: Vec<bool> = (0..64)
        .map(|i| m.is_some().sample_at(&session, i).expect("draw"))
        .collect();
    let drawn: Vec<bool> = (0..64)
        .map(|_| m.sample(&mut walking).expect("draw").is_some())
        .collect();

    assert_eq!(drawn, presence);
    assert!(drawn.contains(&true) && drawn.contains(&false));
}

/// Presence says nothing about the value: the values drawn while present have the value channel's
/// whole distribution, and presence keeps its own probability.
///
/// A value sharing its entropy with presence would be confined to `[0, p)` here.
#[test]
fn a_present_value_has_the_distribution_of_its_channel() {
    const N: usize = 20_000;
    let mut session = SampleSession::seeded(SEED);

    for p in [0.3, 0.7] {
        let m =
            MaybeUncertain::<f64>::from_bernoulli_and_uncertain(p, Uncertain::uniform(0.0, 1.0));
        let mut present: Vec<f64> = (0..N)
            .filter_map(|_| m.sample(&mut session).expect("draw"))
            .collect();

        let frequency = present.len() as f64 / N as f64;
        let standard_error = (p * (1.0 - p) / N as f64).sqrt();
        assert!(
            (frequency - p).abs() <= 5.0 * standard_error,
            "present {frequency} of the time, expected {p}"
        );

        present.sort_by(f64::total_cmp);
        let distance = ks_distance(&present, |x| x, |x| x);
        let bound = ks_bound(present.len());
        assert!(distance <= bound, "p = {p}: distance {distance} > {bound}");
    }
}

/// The same for a sum of two optional values: both presences and both values are four independent
/// draws, so a present difference of two uniforms has the triangular distribution on `[-1, 1]`.
#[test]
fn the_channels_of_a_sum_stay_independent() {
    const N: usize = 20_000;
    let mut session = SampleSession::seeded(SEED);
    let optional =
        || MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.6, Uncertain::uniform(0.0, 1.0));
    let difference = optional() - optional();

    let mut present: Vec<f64> = (0..N)
        .filter_map(|_| difference.sample(&mut session).expect("draw"))
        .collect();

    let frequency = present.len() as f64 / N as f64;
    assert!(
        (frequency - 0.36).abs() <= 5.0 * (0.36 * 0.64 / N as f64).sqrt(),
        "both present {frequency} of the time, expected 0.36"
    );

    let triangular = |x: f64| {
        if x < 0.0 {
            (1.0 + x) * (1.0 + x) / 2.0
        } else {
            1.0 - (1.0 - x) * (1.0 - x) / 2.0
        }
    };
    present.sort_by(f64::total_cmp);
    let distance = ks_distance(&present, triangular, triangular);
    let bound = ks_bound(present.len());
    assert!(distance <= bound, "distance {distance} > {bound}");
}

/// A leaf that both channels contain is one draw: a value selected by its own presence is always
/// the branch for "present".
#[test]
fn a_leaf_shared_by_both_channels_is_one_draw() {
    let mut session = SampleSession::seeded(SEED);
    let gate = MaybeUncertain::<f64>::from_bernoulli_and_uncertain(0.5, Uncertain::point(0.0));
    let selected =
        Uncertain::conditional(gate.is_some(), Uncertain::point(1.0), Uncertain::point(2.0));
    let m = gate + MaybeUncertain::from_uncertain(selected);

    let drawn: Vec<Option<f64>> = (0..64)
        .map(|_| m.sample(&mut session).expect("draw"))
        .collect();
    assert!(drawn.contains(&None) && drawn.contains(&Some(1.0)));
    assert!(!drawn.contains(&Some(2.0)));
}

/// The whole surface works at a scalar the crate never names.
#[test]
fn presence_works_at_a_scalar_the_crate_never_names() {
    use deep_causality_num::BFloat16;

    let mut session = SampleSession::seeded(SEED);
    let present = MaybeUncertain::<BFloat16>::from_value(BFloat16::from(3.0));
    let absent = MaybeUncertain::<BFloat16>::always_none();

    assert_eq!(
        present.sample(&mut session).expect("draw"),
        Some(BFloat16::from(3.0))
    );
    assert_eq!(absent.sample(&mut session).expect("draw"), None);
    assert_eq!(
        (present + absent).sample(&mut session).expect("draw"),
        None,
        "absence propagates at any scalar"
    );
}
