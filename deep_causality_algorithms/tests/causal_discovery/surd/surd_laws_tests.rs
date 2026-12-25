/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Properties the SURD-states decomposition must satisfy on any joint table, checked against
//! quantities computed here by plain loops over the table.
//!
//! Equation numbers refer to the Supplementary Materials of Martínez-Sánchez & Lozano-Durán,
//! "Observational causality by states and interaction type for scientific discovery".
//!
//! The tables are deliberately unfriendly to index mistakes: the target marginal is not uniform,
//! and the target and every source have a different number of states.

use deep_causality_algorithms::causal_discovery::surd::{
    MaxOrder, SurdResult, surd_states, surd_states_cdl,
};
use deep_causality_tensor::{CausalTensor, Tensor};
use std::collections::BTreeMap;

const TOLERANCE: f64 = 1e-10;

// ---------------------------------------------------------------------------
// Tables and brute-force information theory
// ---------------------------------------------------------------------------

/// A normalized joint table with every cell positive, filled from a linear congruential
/// sequence so the tests are deterministic. Target state `t` is weighted by `2t + 1`, which
/// keeps the target marginal away from uniform.
fn positive_table(shape: &[usize], seed: u64) -> Vec<f64> {
    let mut state = seed;
    let cells: usize = shape.iter().product();
    let cells_per_target_state = cells / shape[0];
    let raw: Vec<f64> = (0..cells)
        .map(|cell| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let weight = (2 * (cell / cells_per_target_state) + 1) as f64;
            weight * (1.0 + ((state >> 33) % 97) as f64)
        })
        .collect();
    let total: f64 = raw.iter().sum();
    raw.into_iter().map(|v| v / total).collect()
}

/// Multi-index of a row-major flat index.
fn unravel(mut flat: usize, shape: &[usize]) -> Vec<usize> {
    let mut coords = vec![0; shape.len()];
    for axis in (0..shape.len()).rev() {
        coords[axis] = flat % shape[axis];
        flat /= shape[axis];
    }
    coords
}

/// The marginal of `table` over `axes`, keyed by the coordinates along those axes.
fn marginal(table: &[f64], shape: &[usize], axes: &[usize]) -> BTreeMap<Vec<usize>, f64> {
    let mut out = BTreeMap::new();
    for (flat, &value) in table.iter().enumerate() {
        let coords = unravel(flat, shape);
        let key: Vec<usize> = axes.iter().map(|&ax| coords[ax]).collect();
        *out.entry(key).or_insert(0.0) += value;
    }
    out
}

fn entropy(distribution: &BTreeMap<Vec<usize>, f64>) -> f64 {
    distribution
        .values()
        .filter(|&&p| p > 0.0)
        .map(|&p| -p * p.log2())
        .sum()
}

/// `I(T; S_sources) = Σ p(t, s) log2( p(t, s) / (p(t) p(s)) )`, the textbook definition.
fn mutual_information(table: &[f64], shape: &[usize], sources: &[usize]) -> f64 {
    let mut joint_axes = vec![0];
    joint_axes.extend_from_slice(sources);
    let joint = marginal(table, shape, &joint_axes);
    let target = marginal(table, shape, &[0]);
    let source = marginal(table, shape, sources);
    joint
        .iter()
        .filter(|&(_, &p)| p > 0.0)
        .map(|(key, &p)| p * (p / (target[&key[..1]] * source[&key[1..]])).log2())
        .sum()
}

/// `ı̃_sources(t) = Σ_s p(s|t) log2( p(t|s) / p(t) )`, Eq. S6.
fn specific_information(table: &[f64], shape: &[usize], sources: &[usize], t: usize) -> f64 {
    let mut joint_axes = vec![0];
    joint_axes.extend_from_slice(sources);
    let joint = marginal(table, shape, &joint_axes);
    let target = marginal(table, shape, &[0]);
    let source = marginal(table, shape, sources);
    let p_t = target[&vec![t]];
    joint
        .iter()
        .filter(|&(key, &p)| key[0] == t && p > 0.0)
        .map(|(key, &p)| (p / p_t) * ((p / source[&key[1..]]) / p_t).log2())
        .sum()
}

fn run(table: &[f64], shape: &[usize]) -> SurdResult<f64> {
    let p = CausalTensor::new(table.to_vec(), shape.to_vec()).unwrap();
    surd_states(&p, MaxOrder::Max).unwrap()
}

fn run_optional(cells: Vec<Option<f64>>, shape: &[usize]) -> SurdResult<f64> {
    let p = CausalTensor::new(cells, shape.to_vec()).unwrap();
    surd_states_cdl(&p, MaxOrder::Max).unwrap()
}

/// Every non-empty combination of the source variables `1..=n`, each ascending.
fn combinations(n: usize) -> Vec<Vec<usize>> {
    (1u32..(1 << n))
        .map(|mask| (1..=n).filter(|v| mask & (1 << (v - 1)) != 0).collect())
        .collect()
}

fn total(map: &BTreeMap<Vec<usize>, f64>) -> f64 {
    map.values().sum()
}

/// Tables on which the laws are checked: one, two and three sources, unequal state counts.
fn law_tables() -> Vec<(Vec<usize>, Vec<f64>)> {
    [
        (vec![3, 4], 11),
        (vec![2, 3, 4], 12),
        (vec![4, 2, 3], 13),
        (vec![3, 2, 4, 3], 14),
        (vec![2, 3, 2, 4], 15),
    ]
    .into_iter()
    .map(|(shape, seed)| {
        let table = positive_table(&shape, seed);
        (shape, table)
    })
    .collect()
}

fn assert_maps_close(
    what: &str,
    left: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
    right: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
) {
    assert_eq!(
        left.keys().collect::<Vec<_>>(),
        right.keys().collect::<Vec<_>>(),
        "{what}"
    );
    for (key, l) in left {
        let r = &right[key];
        assert_eq!(l.shape(), r.shape(), "{what} {key:?}");
        for (a, b) in l.as_slice().iter().zip(r.as_slice()) {
            assert!((a - b).abs() < TOLERANCE, "{what} {key:?}: {a} vs {b}");
        }
    }
}

fn assert_results_close(left: &SurdResult<f64>, right: &SurdResult<f64>) {
    assert!((left.info_leak() - right.info_leak()).abs() < TOLERANCE);
    for (what, l, r) in [
        ("mutual", left.mutual_info(), right.mutual_info()),
        ("redundant", left.redundant_info(), right.redundant_info()),
        (
            "synergistic",
            left.synergistic_info(),
            right.synergistic_info(),
        ),
    ] {
        assert_eq!(
            l.keys().collect::<Vec<_>>(),
            r.keys().collect::<Vec<_>>(),
            "{what}"
        );
        for (key, a) in l {
            assert!((a - r[key]).abs() < TOLERANCE, "{what} {key:?}");
        }
    }
    assert_maps_close(
        "causal redundant",
        left.causal_redundant_states(),
        right.causal_redundant_states(),
    );
    assert_maps_close(
        "causal unique",
        left.causal_unique_states(),
        right.causal_unique_states(),
    );
    assert_maps_close(
        "causal synergistic",
        left.causal_synergistic_states(),
        right.causal_synergistic_states(),
    );
    assert_maps_close(
        "non-causal redundant",
        left.non_causal_redundant_states(),
        right.non_causal_redundant_states(),
    );
    assert_maps_close(
        "non-causal unique",
        left.non_causal_unique_states(),
        right.non_causal_unique_states(),
    );
    assert_maps_close(
        "non-causal synergistic",
        left.non_causal_synergistic_states(),
        right.non_causal_synergistic_states(),
    );
}

// ---------------------------------------------------------------------------
// Aggregate laws
// ---------------------------------------------------------------------------

#[test]
fn test_law_tables_have_non_uniform_targets() {
    // The mutual-information laws below hold trivially for a uniform target if p(T) is divided
    // out along the wrong axis, so the tables must not have one.
    for (shape, table) in law_tables() {
        let target = marginal(&table, &shape, &[0]);
        let uniform = 1.0 / shape[0] as f64;
        assert!(
            target.values().any(|&p| (p - uniform).abs() > 1e-3),
            "{shape:?}"
        );
    }
}

#[test]
fn test_mutual_information_equals_textbook_definition() {
    for (shape, table) in law_tables() {
        let result = run(&table, &shape);
        let combs = combinations(shape.len() - 1);
        assert_eq!(result.mutual_info().len(), combs.len());
        for sources in combs {
            let expected = mutual_information(&table, &shape, &sources);
            let actual = result.mutual_info()[&sources];
            assert!(expected > 1e-4, "{shape:?} {sources:?}: degenerate table");
            assert!(
                (actual - expected).abs() < TOLERANCE,
                "{shape:?} {sources:?}: {actual} vs {expected}"
            );
        }
    }
}

#[test]
fn test_increments_sum_to_joint_mutual_information() {
    // Eq. S4 without the leak: the increments add up to I(T; all sources).
    for (shape, table) in law_tables() {
        let result = run(&table, &shape);
        let all_sources: Vec<usize> = (1..shape.len()).collect();
        let expected = mutual_information(&table, &shape, &all_sources);
        let actual = total(result.redundant_info()) + total(result.synergistic_info());
        assert!(
            (actual - expected).abs() < TOLERANCE,
            "{shape:?}: {actual} vs {expected}"
        );
    }
}

#[test]
fn test_increments_and_leak_account_for_the_target_entropy() {
    // Eq. S4: H(T) = Σ increments + leak, with the leak reported as a fraction of H(T).
    for (shape, table) in law_tables() {
        let result = run(&table, &shape);
        let h_target = entropy(&marginal(&table, &shape, &[0]));
        let parts = total(result.redundant_info()) + total(result.synergistic_info());
        let sum = parts / h_target + result.info_leak();
        assert!((sum - 1.0).abs() < TOLERANCE, "{shape:?}: {sum}");
        assert!(result.info_leak() > 0.0 && result.info_leak() < 1.0);
    }
}

#[test]
fn test_issue_878_skewed_target_single_source() {
    // p(T) = [0.3, 0.7]. I(T;S) = 0.556780 bits, H(T) = 0.881291 bits.
    let table = [0.30, 0.00, 0.10, 0.60];
    let shape = [2, 2];
    let result = run(&table, &shape);
    let expected = mutual_information(&table, &shape, &[1]);
    assert!((expected - 0.556_779_649_447_039_5).abs() < 1e-12);
    assert!((result.mutual_info()[&vec![1]] - expected).abs() < TOLERANCE);
    // One source: the whole mutual information is unique to it.
    assert_eq!(result.redundant_info().len(), 1);
    assert!((result.redundant_info()[&vec![1]] - expected).abs() < TOLERANCE);
    assert!(result.synergistic_info().is_empty());
    let h_target = entropy(&marginal(&table, &shape, &[0]));
    assert!((expected / h_target + result.info_leak() - 1.0).abs() < TOLERANCE);
}

#[test]
fn test_issue_878_target_and_source_with_different_state_counts() {
    let table = [0.20, 0.10, 0.10, 0.05, 0.25, 0.30];
    let shape = [2, 3];
    let result = run(&table, &shape);
    let expected = mutual_information(&table, &shape, &[1]);
    assert!((expected - 0.163_865_121_950_854).abs() < 1e-12);
    assert!((result.mutual_info()[&vec![1]] - expected).abs() < TOLERANCE);
}

#[test]
fn test_issue_878_uninformative_source_shares_no_redundancy() {
    // S1 = T and S2 independent of T, all uniform over three states. S2 carries no information
    // about T, so nothing is redundant with it: the full log2(3) bits are unique to S1.
    let mut table = vec![0.0; 27];
    for t in 0..3 {
        for s2 in 0..3 {
            table[t * 9 + t * 3 + s2] = 1.0 / 9.0;
        }
    }
    let result = run(&table, &[3, 3, 3]);
    assert_eq!(result.redundant_info().len(), 1);
    assert!((result.redundant_info()[&vec![1]] - 3.0_f64.log2()).abs() < TOLERANCE);
    assert!(result.synergistic_info().is_empty());
    assert!(result.causal_redundant_states().is_empty());
    assert_eq!(
        result.causal_unique_states().keys().collect::<Vec<_>>(),
        vec![&vec![1]]
    );
    assert_eq!(result.causal_unique_states()[&vec![1]].shape(), &[3, 3]);
}

#[test]
fn test_issue_878_empty_source_state_returns_a_result() {
    // A 2x2x2 table padded to 3x3x3: the third state of the target and of both sources never
    // occurs. The decomposition equals that of the 2x2x2 table.
    let base: Vec<f64> = (0..8).map(|i| (1 + (i * 3) % 5) as f64).collect();
    let mut padded = vec![0.0; 27];
    for t in 0..2 {
        for x in 0..2 {
            for y in 0..2 {
                padded[t * 9 + x * 3 + y] = base[t * 4 + x * 2 + y];
            }
        }
    }
    let small = run(&base, &[2, 2, 2]);
    let large = run(&padded, &[3, 3, 3]);

    assert!((small.info_leak() - large.info_leak()).abs() < TOLERANCE);
    for (what, s, l) in [
        ("mutual", small.mutual_info(), large.mutual_info()),
        ("redundant", small.redundant_info(), large.redundant_info()),
        (
            "synergistic",
            small.synergistic_info(),
            large.synergistic_info(),
        ),
    ] {
        assert_eq!(s.len(), l.len(), "{what}");
        for (key, value) in s {
            assert!((value - l[key]).abs() < TOLERANCE, "{what} {key:?}");
        }
    }
    assert!(total(large.redundant_info()) + total(large.synergistic_info()) > 1e-3);
}

#[test]
fn test_unequal_source_state_counts_with_three_axes() {
    // [2, 3, 2]: the table shape named in issue 878 as panicking in the state-map calculation.
    let shape = [2, 3, 2];
    let table = positive_table(&shape, 21);
    let result = run(&table, &shape);
    let expected = mutual_information(&table, &shape, &[1, 2]);
    let actual = total(result.redundant_info()) + total(result.synergistic_info());
    assert!((actual - expected).abs() < TOLERANCE);
}

#[test]
fn test_constant_target_has_no_information_and_no_leak() {
    // All mass on T = 0: H(T) = 0, so there is nothing to decompose and the leak is zero.
    let table = [0.25, 0.25, 0.25, 0.25, 0.0, 0.0, 0.0, 0.0];
    let result = run(&table, &[2, 2, 2]);
    assert_eq!(result.info_leak(), 0.0);
    assert!(result.redundant_info().is_empty());
    assert!(result.synergistic_info().is_empty());
    for value in result.mutual_info().values() {
        assert!(value.abs() < TOLERANCE);
    }
}

// ---------------------------------------------------------------------------
// State-map laws
// ---------------------------------------------------------------------------

/// Checks one kind of state map against its aggregate increments: shape, sign, and the sum over
/// all states (Eqs. S15, S20, S25).
fn assert_state_maps_resolve_increments(
    shape: &[usize],
    increments: &BTreeMap<Vec<usize>, f64>,
    keys: impl Fn(&Vec<usize>) -> bool,
    causal: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
    non_causal: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
) -> usize {
    let expected_keys: Vec<&Vec<usize>> = increments.keys().filter(|key| keys(key)).collect();
    assert_eq!(causal.keys().collect::<Vec<_>>(), expected_keys);
    assert_eq!(non_causal.keys().collect::<Vec<_>>(), expected_keys);
    for key in &expected_keys {
        let c = &causal[*key];
        let n = &non_causal[*key];
        let mut expected_shape = vec![shape[0]];
        expected_shape.extend(key.iter().map(|&var| shape[var]));
        assert_eq!(c.shape(), expected_shape.as_slice(), "{key:?}");
        assert_eq!(n.shape(), expected_shape.as_slice(), "{key:?}");
        assert!(c.as_slice().iter().all(|&v| v >= 0.0), "{key:?}");
        assert!(n.as_slice().iter().all(|&v| v <= 0.0), "{key:?}");
        let sum: f64 = c.as_slice().iter().chain(n.as_slice()).sum();
        assert!(
            (sum - increments[*key]).abs() < TOLERANCE,
            "{shape:?} {key:?}: maps sum to {sum}, increment is {}",
            increments[*key]
        );
    }
    expected_keys.len()
}

#[test]
fn test_state_maps_sum_to_their_increments() {
    let mut maps_checked = 0;
    for (shape, table) in law_tables() {
        let result = run(&table, &shape);
        maps_checked += assert_state_maps_resolve_increments(
            &shape,
            result.redundant_info(),
            |key| key.len() > 1,
            result.causal_redundant_states(),
            result.non_causal_redundant_states(),
        );
        maps_checked += assert_state_maps_resolve_increments(
            &shape,
            result.redundant_info(),
            |key| key.len() == 1,
            result.causal_unique_states(),
            result.non_causal_unique_states(),
        );
        maps_checked += assert_state_maps_resolve_increments(
            &shape,
            result.synergistic_info(),
            |_| true,
            result.causal_synergistic_states(),
            result.non_causal_synergistic_states(),
        );
    }
    // Guards against the loop above passing on empty maps.
    assert!(maps_checked >= 20, "only {maps_checked} maps checked");
}

/// Per-target-state decomposition of a two-source table, straight from the equations.
struct TwoSourceOracle {
    /// `[target][q1][q2]`, redundant causal and non-causal maps (Eqs. S18, S19).
    redundant: (Vec<f64>, Vec<f64>),
    /// Unique maps of source 1 `[target][q1]` and source 2 `[target][q2]` (Eqs. S23, S24).
    unique_1: (Vec<f64>, Vec<f64>),
    unique_2: (Vec<f64>, Vec<f64>),
    /// `[target][q1][q2]`, synergistic maps (Eqs. S28, S29).
    synergistic: (Vec<f64>, Vec<f64>),
    /// Aggregate increments (Eqs. S7 to S10).
    r12: f64,
    u1: f64,
    u2: f64,
    s12: f64,
}

fn two_source_oracle(table: &[f64], shape: &[usize]) -> TwoSourceOracle {
    let (nt, n1, n2) = (shape[0], shape[1], shape[2]);
    let p = |t: usize, a: usize, b: usize| table[(t * n1 + a) * n2 + b];
    let p_t: Vec<f64> = (0..nt)
        .map(|t| {
            (0..n1)
                .map(|a| (0..n2).map(|b| p(t, a, b)).sum::<f64>())
                .sum()
        })
        .collect();
    // p(t | q1), p(t | q2), p(t | q1, q2)
    let cond_1 = |t: usize, a: usize| {
        let joint: f64 = (0..n2).map(|b| p(t, a, b)).sum();
        let source: f64 = (0..nt)
            .map(|u| (0..n2).map(|b| p(u, a, b)).sum::<f64>())
            .sum();
        joint / source
    };
    let cond_2 = |t: usize, b: usize| {
        let joint: f64 = (0..n1).map(|a| p(t, a, b)).sum();
        let source: f64 = (0..nt)
            .map(|u| (0..n1).map(|a| p(u, a, b)).sum::<f64>())
            .sum();
        joint / source
    };
    let cond_12 = |t: usize, a: usize, b: usize| {
        let source: f64 = (0..nt).map(|u| p(u, a, b)).sum();
        p(t, a, b) / source
    };

    let mut out = TwoSourceOracle {
        redundant: (vec![0.0; nt * n1 * n2], vec![0.0; nt * n1 * n2]),
        unique_1: (vec![0.0; nt * n1], vec![0.0; nt * n1]),
        unique_2: (vec![0.0; nt * n2], vec![0.0; nt * n2]),
        synergistic: (vec![0.0; nt * n1 * n2], vec![0.0; nt * n1 * n2]),
        r12: 0.0,
        u1: 0.0,
        u2: 0.0,
        s12: 0.0,
    };
    let split = |maps: &mut (Vec<f64>, Vec<f64>), cell: usize, weight: f64, log_ratio: f64| {
        if log_ratio > 0.0 {
            maps.0[cell] += weight * log_ratio;
        } else {
            maps.1[cell] += weight * log_ratio;
        }
    };

    for (t, &p_target) in p_t.iter().enumerate() {
        let i1 = specific_information(table, shape, &[1], t);
        let i2 = specific_information(table, shape, &[2], t);
        let i12 = specific_information(table, shape, &[1, 2], t);
        // The oracle assumes a strict order, so that every increment exists.
        assert!((i1 - i2).abs() > 1e-6 && i12 - i1.max(i2) > 1e-6);
        let source_2_is_larger = i2 > i1;

        out.r12 += p_target * i1.min(i2);
        if source_2_is_larger {
            out.u2 += p_target * (i2 - i1);
        } else {
            out.u1 += p_target * (i1 - i2);
        }
        out.s12 += p_target * (i12 - i1.max(i2));

        for a in 0..n1 {
            for b in 0..n2 {
                let weight = p(t, a, b);
                let (lower, higher) = if source_2_is_larger {
                    (cond_1(t, a), cond_2(t, b))
                } else {
                    (cond_2(t, b), cond_1(t, a))
                };
                let joint_cell = (t * n1 + a) * n2 + b;
                // Redundant: the smaller source against p(t).
                split(
                    &mut out.redundant,
                    joint_cell,
                    weight,
                    (lower / p_target).log2(),
                );
                // Unique: the larger source against the smaller, summed over the smaller's
                // states with the sign taken per joint state.
                let unique_log_ratio = (higher / lower).log2();
                if source_2_is_larger {
                    split(&mut out.unique_2, t * n2 + b, weight, unique_log_ratio);
                } else {
                    split(&mut out.unique_1, t * n1 + a, weight, unique_log_ratio);
                }
                // Synergistic: the pair against the larger source.
                split(
                    &mut out.synergistic,
                    joint_cell,
                    weight,
                    (cond_12(t, a, b) / higher).log2(),
                );
            }
        }
    }
    out
}

fn assert_slice_close(what: &str, actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (cell, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() < TOLERANCE, "{what} cell {cell}: {a} vs {e}");
    }
}

/// The port's map under `key`, or zeros of the expected length when the port holds no map: a
/// source that is never the larger one has no unique map.
fn map_or_zeros(
    maps: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
    key: &[usize],
    len: usize,
) -> Vec<f64> {
    maps.get(key)
        .map(|map| map.as_slice().to_vec())
        .unwrap_or_else(|| vec![0.0; len])
}

#[test]
fn test_two_source_state_maps_follow_the_published_equations() {
    let mut tables_with_both_sources_unique = 0;
    let mut unique_maps_with_both_signs = 0;
    for shape in [[3, 2, 4], [4, 3, 2], [3, 4, 3]] {
        for seed in 1..=20 {
            let table = positive_table(&shape, seed);
            let oracle = two_source_oracle(&table, &shape);
            let result = run(&table, &shape);
            let (nt, n1, n2) = (shape[0], shape[1], shape[2]);

            let increment = |map: &BTreeMap<Vec<usize>, f64>, key: &[usize]| {
                map.get(key).copied().unwrap_or(0.0)
            };
            assert!((increment(result.redundant_info(), &[1, 2]) - oracle.r12).abs() < TOLERANCE);
            assert!((increment(result.redundant_info(), &[1]) - oracle.u1).abs() < TOLERANCE);
            assert!((increment(result.redundant_info(), &[2]) - oracle.u2).abs() < TOLERANCE);
            assert!((increment(result.synergistic_info(), &[1, 2]) - oracle.s12).abs() < TOLERANCE);

            let pair = vec![1, 2];
            assert_slice_close(
                "causal redundant",
                result.causal_redundant_states()[&pair].as_slice(),
                &oracle.redundant.0,
            );
            assert_slice_close(
                "non-causal redundant",
                result.non_causal_redundant_states()[&pair].as_slice(),
                &oracle.redundant.1,
            );
            assert_slice_close(
                "causal unique 1",
                &map_or_zeros(result.causal_unique_states(), &[1], nt * n1),
                &oracle.unique_1.0,
            );
            assert_slice_close(
                "non-causal unique 1",
                &map_or_zeros(result.non_causal_unique_states(), &[1], nt * n1),
                &oracle.unique_1.1,
            );
            assert_slice_close(
                "causal unique 2",
                &map_or_zeros(result.causal_unique_states(), &[2], nt * n2),
                &oracle.unique_2.0,
            );
            assert_slice_close(
                "non-causal unique 2",
                &map_or_zeros(result.non_causal_unique_states(), &[2], nt * n2),
                &oracle.unique_2.1,
            );
            assert_slice_close(
                "causal synergistic",
                result.causal_synergistic_states()[&pair].as_slice(),
                &oracle.synergistic.0,
            );
            assert_slice_close(
                "non-causal synergistic",
                result.non_causal_synergistic_states()[&pair].as_slice(),
                &oracle.synergistic.1,
            );

            if oracle.u1 > 1e-6 && oracle.u2 > 1e-6 {
                tables_with_both_sources_unique += 1;
            }
            for unique in [&oracle.unique_1, &oracle.unique_2] {
                if unique.0.iter().any(|&v| v > 1e-6) && unique.1.iter().any(|&v| v < -1e-6) {
                    unique_maps_with_both_signs += 1;
                }
            }
        }
    }
    // The larger source differs between target states of one table, and the unique maps hold
    // both signs: without these the per-target ordering and the per-state sign split go untested.
    assert!(tables_with_both_sources_unique >= 10);
    assert!(unique_maps_with_both_signs >= 10);
}

#[test]
fn test_state_map_rows_are_indexed_by_target_state() {
    // The middle target state never occurs. Its row is zero in every map and the rows of the
    // other two target states stay at index 0 and 2.
    let shape = [3, 2, 3];
    let outer = positive_table(&[2, 2, 3], 51);
    let mut table = vec![0.0; 18];
    table[..6].copy_from_slice(&outer[..6]);
    table[12..].copy_from_slice(&outer[6..]);

    let result = run(&table, &shape);
    let reduced = run(&outer, &[2, 2, 3]);

    let families = [
        (
            result.causal_redundant_states(),
            reduced.causal_redundant_states(),
        ),
        (
            result.non_causal_redundant_states(),
            reduced.non_causal_redundant_states(),
        ),
        (
            result.causal_unique_states(),
            reduced.causal_unique_states(),
        ),
        (
            result.non_causal_unique_states(),
            reduced.non_causal_unique_states(),
        ),
        (
            result.causal_synergistic_states(),
            reduced.causal_synergistic_states(),
        ),
        (
            result.non_causal_synergistic_states(),
            reduced.non_causal_synergistic_states(),
        ),
    ];
    let mut non_zero_rows = 0;
    for (with_gap, without_gap) in families {
        assert_eq!(
            with_gap.keys().collect::<Vec<_>>(),
            without_gap.keys().collect::<Vec<_>>()
        );
        for (key, map) in with_gap {
            let row_len = map.as_slice().len() / 3;
            let rows: Vec<&[f64]> = map.as_slice().chunks(row_len).collect();
            let reference: Vec<&[f64]> = without_gap[key].as_slice().chunks(row_len).collect();
            assert!(rows[1].iter().all(|&v| v == 0.0), "{key:?}");
            assert_slice_close("first target state", rows[0], reference[0]);
            assert_slice_close("last target state", rows[2], reference[1]);
            non_zero_rows += [rows[0], rows[2]]
                .iter()
                .filter(|row| row.iter().any(|&v| v != 0.0))
                .count();
        }
    }
    assert!(non_zero_rows >= 6, "only {non_zero_rows} non-zero rows");
}

#[test]
fn test_relabeling_the_sources_relabels_the_result() {
    // Swapping the two source axes swaps the keys [1] and [2] and transposes the pair maps.
    let shape = [3, 2, 4];
    let table = positive_table(&shape, 61);
    let swapped_shape = [3, 4, 2];
    let mut swapped = vec![0.0; table.len()];
    for t in 0..3 {
        for a in 0..2 {
            for b in 0..4 {
                swapped[(t * 4 + b) * 2 + a] = table[(t * 2 + a) * 4 + b];
            }
        }
    }
    let original = run(&table, &shape);
    let relabeled = run(&swapped, &swapped_shape);

    assert!((original.info_leak() - relabeled.info_leak()).abs() < TOLERANCE);
    let swap_key = |key: &Vec<usize>| -> Vec<usize> {
        let mut out: Vec<usize> = key.iter().map(|&v| 3 - v).collect();
        out.sort_unstable();
        out
    };
    for (key, value) in original.redundant_info() {
        assert!((value - relabeled.redundant_info()[&swap_key(key)]).abs() < TOLERANCE);
    }
    for (key, value) in original.mutual_info() {
        assert!((value - relabeled.mutual_info()[&swap_key(key)]).abs() < TOLERANCE);
    }
    assert!(
        (original.synergistic_info()[&vec![1, 2]] - relabeled.synergistic_info()[&vec![1, 2]])
            .abs()
            < TOLERANCE
    );

    // Unique maps: same values under the swapped key.
    assert!(!original.causal_unique_states().is_empty());
    for (key, map) in original.causal_unique_states() {
        let other = &relabeled.causal_unique_states()[&swap_key(key)];
        assert_slice_close("unique", map.as_slice(), other.as_slice());
    }
    // Pair maps: transposed source axes.
    let pair = vec![1, 2];
    for (a_maps, b_maps) in [
        (
            original.causal_redundant_states(),
            relabeled.causal_redundant_states(),
        ),
        (
            original.causal_synergistic_states(),
            relabeled.causal_synergistic_states(),
        ),
        (
            original.non_causal_synergistic_states(),
            relabeled.non_causal_synergistic_states(),
        ),
    ] {
        let (a_map, b_map) = (&a_maps[&pair], &b_maps[&pair]);
        assert_eq!(a_map.shape(), &[3, 2, 4]);
        assert_eq!(b_map.shape(), &[3, 4, 2]);
        for t in 0..3 {
            for a in 0..2 {
                for b in 0..4 {
                    let left = a_map.as_slice()[(t * 2 + a) * 4 + b];
                    let right = b_map.as_slice()[(t * 4 + b) * 2 + a];
                    assert!((left - right).abs() < TOLERANCE);
                }
            }
        }
    }
}

#[test]
fn test_permuting_three_sources_permutes_the_keys() {
    // Source `v` of the table is source `image[v]` of the permuted view.
    let shape = [3, 2, 4, 3];
    let image = [0, 2, 3, 1];
    let table = positive_table(&shape, 14);
    let direct = CausalTensor::new(table, shape.to_vec()).unwrap();
    // Axis 1 of the view is axis 3 of the table, axis 2 is axis 1, axis 3 is axis 2.
    let view = direct.permute_axes(&[0, 3, 1, 2]).unwrap();
    assert_eq!(view.shape(), &[3, 3, 2, 4]);

    let original = surd_states(&direct, MaxOrder::Max).unwrap();
    let permuted = surd_states(&view, MaxOrder::Max).unwrap();
    assert!((original.info_leak() - permuted.info_leak()).abs() < TOLERANCE);
    let mut keys_moved = 0;
    for (left, right) in [
        (original.mutual_info(), permuted.mutual_info()),
        (original.redundant_info(), permuted.redundant_info()),
        (original.synergistic_info(), permuted.synergistic_info()),
    ] {
        assert_eq!(left.len(), right.len());
        for (key, value) in left {
            let mut moved: Vec<usize> = key.iter().map(|&v| image[v]).collect();
            moved.sort_unstable();
            assert!((value - right[&moved]).abs() < TOLERANCE, "{key:?}");
            keys_moved += usize::from(moved != *key);
        }
    }
    assert!(keys_moved >= 6, "only {keys_moved} keys moved");
}

// ---------------------------------------------------------------------------
// Option variant
// ---------------------------------------------------------------------------

#[test]
fn test_dense_and_optional_variants_agree_without_none_cells() {
    for (shape, table) in law_tables() {
        let dense = run(&table, &shape);
        let optional = run_optional(table.iter().copied().map(Some).collect(), &shape);
        assert_results_close(&dense, &optional);
    }
}

#[test]
fn test_none_cell_carries_no_probability_mass() {
    // Replacing cells by `None` gives the decomposition of the table with those cells at zero.
    let shape = [3, 2, 4];
    let table = positive_table(&shape, 71);
    let missing = [1, 7, 13, 22];
    let mut zeroed = table.clone();
    let mut cells: Vec<Option<f64>> = table.iter().copied().map(Some).collect();
    for &cell in &missing {
        zeroed[cell] = 0.0;
        cells[cell] = None;
    }
    let dense = run(&zeroed, &shape);
    let optional = run_optional(cells, &shape);
    assert_results_close(&dense, &optional);
    // The removed mass changes the result, so the comparison above is not between two copies of
    // the untouched table.
    let untouched = run(&table, &shape);
    assert!((untouched.mutual_info()[&vec![1, 2]] - dense.mutual_info()[&vec![1, 2]]).abs() > 1e-4);
}

/// A table stored with its source axes swapped and permuted back is the same distribution. The two
/// results agree to the last bit: the normalization sums the cells in the order of the shape, not of
/// the buffer. The tables carry a total mass whose rounding depends on that order.
#[test]
fn test_a_permuted_view_decomposes_like_the_table_it_shows() {
    let shape = [2, 3, 4];
    let optional = |t: &CausalTensor<f64>| {
        let cells = t.as_slice().iter().copied().map(Some).collect();
        CausalTensor::new(cells, t.shape().to_vec()).expect("a full table")
    };
    for seed in 0..16 {
        let table = positive_table(&shape, seed);
        let direct = CausalTensor::new(table, shape.to_vec()).expect("a full table");
        let swapped = CausalTensor::from_shape_fn(&[2, 4, 3], |i| {
            *direct.get(&[i[0], i[2], i[1]]).expect("inside the table")
        });
        let view = swapped.permute_axes(&[0, 2, 1]).expect("a permutation");

        let want = surd_states(&direct, MaxOrder::Max).expect("a distribution");
        let got = surd_states(&view, MaxOrder::Max).expect("a distribution");
        assert_eq!(format!("{got:?}"), format!("{want:?}"), "seed {seed}");

        let view = optional(&swapped)
            .permute_axes(&[0, 2, 1])
            .expect("a permutation");
        let want = surd_states_cdl(&optional(&direct), MaxOrder::Max).expect("a distribution");
        let got = surd_states_cdl(&view, MaxOrder::Max).expect("a distribution");
        assert_eq!(format!("{got:?}"), format!("{want:?}"), "seed {seed}");
    }
}
