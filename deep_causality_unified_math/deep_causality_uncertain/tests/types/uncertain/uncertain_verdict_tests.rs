/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The MV-algebra on `[0, 1]`: `meet = min`, `join = max`, `complement(p) = 1 − p`.

use deep_causality_algebra::Verdict;
use deep_causality_uncertain::{SampleSession, Uncertain};

fn value(u: Uncertain<f64>) -> f64 {
    u.sample_at(&SampleSession::seeded(0x5EED_2026), 0)
        .expect("draw")
}

fn at(v: f64) -> Uncertain<f64> {
    Uncertain::point(v)
}

#[test]
fn the_bounds_are_zero_and_one() {
    assert_eq!(value(Uncertain::bottom()), 0.0);
    assert_eq!(value(Uncertain::top()), 1.0);
}

#[test]
fn meet_and_join_order_their_operands_from_either_side() {
    for (a, b) in [(0.25, 0.75), (0.75, 0.25)] {
        assert_eq!(value(at(a).meet(at(b))), 0.25);
        assert_eq!(value(at(a).join(at(b))), 0.75);
    }
}

#[test]
fn the_complement_is_one_minus_the_value_and_an_involution() {
    assert_eq!(value(at(0.25).complement()), 0.75);
    assert_eq!(value(at(0.25).complement().complement()), 0.25);
}

/// De Morgan, absorption and the unit laws at every sample of two random operands.
#[test]
fn the_lattice_laws_hold_sample_by_sample() {
    let session = SampleSession::seeded(0x5EED_2026);
    let p = Uncertain::<f64>::uniform(0.0, 1.0);
    let q = Uncertain::<f64>::uniform(0.0, 1.0);

    let laws = [
        p.clone()
            .meet(q.clone())
            .complement()
            .eq_uncertain(&p.clone().complement().join(q.clone().complement())),
        p.clone()
            .meet(p.clone().join(q.clone()))
            .eq_uncertain(&p.clone()),
        p.clone().meet(Uncertain::top()).eq_uncertain(&p),
        p.clone().join(Uncertain::bottom()).eq_uncertain(&p),
    ];
    for (law, holds) in laws.iter().enumerate() {
        for index in 0..32 {
            assert!(
                holds.sample_at(&session, index).expect("draw"),
                "law {law} at index {index}"
            );
        }
    }
}
