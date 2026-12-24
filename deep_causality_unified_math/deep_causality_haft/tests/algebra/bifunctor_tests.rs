/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The bifunctor laws on `Tuple2Witness`, which runs both maps, and `ResultUnboundWitness`, which
//! runs one. The per-witness value tests live in `tests/extensions`.

use deep_causality_haft::{Bifunctor, ResultUnboundWitness, Tuple2Witness};

fn inc(x: i32) -> i32 {
    x + 1
}

fn double(x: i32) -> i32 {
    x * 2
}

fn len(s: &str) -> usize {
    s.len()
}

#[test]
fn test_bifunctor_tuple_laws() {
    let t = (5, "abc");

    // Identity
    assert_eq!(Tuple2Witness::bimap(t, |a| a, |b| b), t);

    // Composition, with maps that do not commute in either slot
    let fused = Tuple2Witness::bimap(t, |a| double(inc(a)), |b| len(b) * 2 + 1);
    let chained = Tuple2Witness::bimap(Tuple2Witness::bimap(t, inc, len), double, |n| n * 2 + 1);
    assert_eq!(fused, chained);
    assert_eq!(chained, (12, 7));
}

#[test]
fn test_bifunctor_bimap_factors_through_first_and_second() {
    // bimap(f, g) == first(f) then second(g) == second(g) then first(f)
    let t = (5, "abc");
    let whole = Tuple2Witness::bimap(t, inc, len);
    assert_eq!(whole, (6, 3));
    assert_eq!(
        Tuple2Witness::second(Tuple2Witness::first(t, inc), len),
        whole
    );
    assert_eq!(
        Tuple2Witness::first(Tuple2Witness::second(t, len), inc),
        whole
    );

    for r in [Ok(5), Err("abc")] {
        let whole = ResultUnboundWitness::bimap(r, inc, len);
        assert_eq!(
            ResultUnboundWitness::second(ResultUnboundWitness::first(r, inc), len),
            whole
        );
        assert_eq!(
            ResultUnboundWitness::first(ResultUnboundWitness::second(r, len), inc),
            whole
        );
    }
}

#[test]
fn test_bifunctor_result_runs_only_the_matching_map() {
    // Both sides have the same type, so running the wrong map would still compile.
    let ok: Result<i32, i32> = Ok(5);
    let err: Result<i32, i32> = Err(5);
    assert_eq!(ResultUnboundWitness::bimap(ok, inc, double), Ok(6));
    assert_eq!(ResultUnboundWitness::bimap(err, inc, double), Err(10));
}
