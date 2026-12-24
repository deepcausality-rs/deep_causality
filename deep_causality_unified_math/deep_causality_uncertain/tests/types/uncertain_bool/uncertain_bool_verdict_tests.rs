/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The Boolean algebra: `meet = ∧`, `join = ∨`, `complement = ¬`, as whole truth tables.

use deep_causality_algebra::Verdict;
use deep_causality_uncertain::{SampleSession, UncertainBool};

fn value(u: UncertainBool<f64>) -> bool {
    u.sample_at(&SampleSession::seeded(0x5EED_2026), 0)
        .expect("draw")
}

#[test]
fn the_bounds_are_false_and_true() {
    assert!(!value(UncertainBool::bottom()));
    assert!(value(UncertainBool::top()));
}

#[test]
fn the_operations_have_their_truth_tables() {
    let at = |v: bool| UncertainBool::<f64>::point(v);
    // (a, b, a ∧ b, a ∨ b)
    for (a, b, meet, join) in [
        (false, false, false, false),
        (false, true, false, true),
        (true, false, false, true),
        (true, true, true, true),
    ] {
        assert_eq!(value(at(a).meet(at(b))), meet, "{a} meet {b}");
        assert_eq!(value(at(a).join(at(b))), join, "{a} join {b}");
    }
    assert!(value(at(false).complement()));
    assert!(!value(at(true).complement()));
}

/// An event and its complement share one draw: exactly one of them holds at every index.
#[test]
fn an_event_and_its_complement_exclude_each_other() {
    let session = SampleSession::seeded(0x5EED_2026);
    let coin = UncertainBool::<f64>::bernoulli(0.5);
    let both = coin.clone().meet(coin.clone().complement());
    let either = coin.clone().join(coin.complement());
    for index in 0..64 {
        assert!(!both.sample_at(&session, index).expect("draw"));
        assert!(either.sample_at(&session, index).expect("draw"));
    }
}
