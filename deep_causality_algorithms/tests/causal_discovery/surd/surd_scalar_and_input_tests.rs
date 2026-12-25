/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The decomposition at every scalar type, and the tables it refuses.

use deep_causality_algebra::RealField;
use deep_causality_algorithms::causal_discovery::surd::{
    MaxOrder, SurdResult, surd_states, surd_states_cdl,
};
use deep_causality_num::{BFloat16, Float106, FromPrimitive, ToPrimitive, lift};
use deep_causality_tensor::{CausalTensor, CausalTensorError};
use std::collections::BTreeMap;
use std::fmt::Debug;

/// The results of both variants, dense first.
fn both<T>(cells: &[f64], shape: &[usize]) -> Result<[SurdResult<T>; 2], CausalTensorError>
where
    T: RealField + FromPrimitive + Default + Send + Sync + Debug,
{
    let cells: Vec<T> = cells.iter().map(|&v| lift::<T>(v)).collect();
    let optional = CausalTensor::new(cells.iter().copied().map(Some).collect(), shape.to_vec())?;
    let dense = CausalTensor::new(cells, shape.to_vec())?;
    let dense = surd_states(&dense, MaxOrder::Max);
    let optional = surd_states_cdl(&optional, MaxOrder::Max);
    match (dense, optional) {
        (Ok(dense), Ok(optional)) => {
            // Both decompose the same dense table, so the maps agree to the last bit.
            assert_eq!(dense.redundant_info(), optional.redundant_info());
            assert_eq!(dense.synergistic_info(), optional.synergistic_info());
            assert_eq!(dense.mutual_info(), optional.mutual_info());
            Ok([dense, optional])
        }
        (Err(dense), Err(optional)) => {
            assert_eq!(dense, optional, "the variants refuse for the same reason");
            Err(dense)
        }
        (dense, optional) => panic!("the variants disagree: {dense:?} vs {optional:?}"),
    }
}

/// Asserts that `actual` holds exactly the terms of `expected`, each within `tolerance`.
fn assert_terms<T>(
    actual: &BTreeMap<Vec<usize>, T>,
    expected: &[(&[usize], f64)],
    tolerance: f64,
    what: &str,
) where
    T: ToPrimitive + Debug,
{
    assert_eq!(
        actual.keys().map(Vec::as_slice).collect::<Vec<_>>(),
        expected.iter().map(|&(key, _)| key).collect::<Vec<_>>(),
        "{what}: {actual:?}"
    );
    for (value, &(key, expected)) in actual.values().zip(expected) {
        let value = value.to_f64().expect("a finite value");
        assert!(
            (value - expected).abs() < tolerance,
            "{what} {key:?}: {value} vs {expected}"
        );
    }
}

/// `T = S1 mod 2` and `S1` in four states with masses 5 : 3 : 1 : 7. `H(T) = H(3/8)`.
const MASS: [f64; 4] = [5.0, 3.0, 1.0, 7.0];
const TARGET_ENTROPY: f64 = 0.954_434_002_924_965;

fn pure_cases<T>(tolerance: f64)
where
    T: RealField + FromPrimitive + ToPrimitive + Default + Send + Sync + Debug,
{
    let leak = |result: &SurdResult<T>| result.info_leak().to_f64().expect("a finite leak");

    // S2 is a copy of S1: everything is redundant.
    let mut copy = vec![0.0; 2 * 4 * 4];
    for (s, mass) in MASS.into_iter().enumerate() {
        copy[((s % 2) * 4 + s) * 4 + s] = mass;
    }
    for result in both::<T>(&copy, &[2, 4, 4]).expect("a joint table") {
        let expected: &[(&[usize], f64)] = &[(&[1, 2], TARGET_ENTROPY)];
        assert_terms(
            result.redundant_info(),
            expected,
            tolerance,
            "copied source",
        );
        assert_terms(result.synergistic_info(), &[], tolerance, "copied source");
        assert!(leak(&result) < tolerance);
    }

    // S2 is independent of S1 and T: everything is unique to S1.
    let mut unique = vec![0.0; 2 * 4 * 3];
    for (s, mass) in MASS.into_iter().enumerate() {
        for (other, weight) in [1.0, 2.0, 5.0].into_iter().enumerate() {
            unique[((s % 2) * 4 + s) * 3 + other] = mass * weight;
        }
    }
    for result in both::<T>(&unique, &[2, 4, 3]).expect("a joint table") {
        let expected: &[(&[usize], f64)] = &[(&[1], TARGET_ENTROPY)];
        assert_terms(
            result.redundant_info(),
            expected,
            tolerance,
            "unique source",
        );
        assert_terms(result.synergistic_info(), &[], tolerance, "unique source");
        assert!(leak(&result) < tolerance);
    }

    // T is the parity of S1 + S2 on four by four equally likely states. S2 is balanced over the
    // parities, so S1 alone says nothing; given S1 = s the parity of S2 decides T.
    let parity: Vec<f64> = (0..32)
        .map(|cell| {
            let (t, a, b) = (cell / 16, cell / 4 % 4, cell % 4);
            f64::from(u8::from((a + b) % 2 == t))
        })
        .collect();
    for result in both::<T>(&parity, &[2, 4, 4]).expect("a joint table") {
        assert_terms(result.redundant_info(), &[], tolerance, "parity");
        let expected: &[(&[usize], f64)] = &[(&[1, 2], 1.0)];
        assert_terms(result.synergistic_info(), expected, tolerance, "parity");
        assert!(leak(&result) < tolerance);
    }

    // T, S1 and S2 are independent: nothing but leak. No marginal is uniform.
    let mut independent = vec![0.0; 2 * 3 * 4];
    for (t, p_t) in [1.0, 3.0].into_iter().enumerate() {
        for (a, p_a) in [2.0, 3.0, 7.0].into_iter().enumerate() {
            for (b, p_b) in [1.0, 5.0, 2.0, 3.0].into_iter().enumerate() {
                independent[(t * 3 + a) * 4 + b] = p_t * p_a * p_b;
            }
        }
    }
    for result in both::<T>(&independent, &[2, 3, 4]).expect("a joint table") {
        assert_terms(result.redundant_info(), &[], tolerance, "independent");
        assert_terms(result.synergistic_info(), &[], tolerance, "independent");
        assert!((leak(&result) - 1.0).abs() < tolerance);
    }
}

#[test]
fn test_pure_cases_at_every_scalar() {
    pure_cases::<f32>(1e-5);
    pure_cases::<f64>(1e-12);
    pure_cases::<Float106>(1e-14);
    pure_cases::<BFloat16>(0.07);
}

/// Sixty source states of mass 2/512 leave `T` evenly split between its first two states; the last
/// source state holds the rest of the mass, split 64 : 64 : 128 : 136. In `BFloat16` a mass of
/// 2/512 lies below epsilon. With `H` the entropy of the weights in brackets,
/// `H(T) = H(124, 124, 128, 136)` and `H(T | S) = 120/512 + 392/512 H(64, 64, 128, 136)`.
#[test]
fn test_source_states_below_epsilon_carry_their_information() {
    fn check<T>(tolerance: f64)
    where
        T: RealField + FromPrimitive + ToPrimitive + Default + Send + Sync + Debug,
    {
        let mut table = vec![0.0; 4 * 61];
        for (t, rest) in [64.0, 64.0, 128.0, 136.0].into_iter().enumerate() {
            if t < 2 {
                table[t * 61..t * 61 + 60].fill(1.0);
            }
            table[t * 61 + 60] = rest;
        }
        for result in both::<T>(&table, &[4, 61]).expect("a joint table") {
            let expected: &[(&[usize], f64)] = &[(&[1], 0.30154893775565106)];
            assert_terms(result.mutual_info(), expected, tolerance, "mutual");
            let leak = result.info_leak().to_f64().expect("a finite leak");
            assert!((leak - 0.8491466231110959).abs() < tolerance, "leak {leak}");
        }
    }
    check::<f64>(1e-12);
    check::<f32>(1e-5);
    check::<BFloat16>(0.03);
}

/// `H(T)` of a constant target is zero, whatever the normalized masses round to.
#[test]
fn test_a_constant_target_has_no_leak_at_any_scalar() {
    fn check<T>()
    where
        T: RealField + FromPrimitive + Default + Send + Sync + Debug,
    {
        for seed in 1..60_u32 {
            let mut table = vec![0.0; 2 * 7];
            for (s, cell) in table.iter_mut().take(7).enumerate() {
                *cell = f64::from((seed * 37 + s as u32 * 53) % 101 + 1);
            }
            for result in both::<T>(&table, &[2, 7]).expect("a joint table") {
                assert_eq!(result.info_leak(), T::zero(), "seed {seed}");
                assert!(result.redundant_info().is_empty(), "seed {seed}");
            }
        }
    }
    check::<f32>();
    check::<f64>();
    check::<BFloat16>();
}

/// A rare target state keeps its leak: `T = 1` has mass 1/100 and is independent of the source.
#[test]
fn test_a_rare_target_state_keeps_its_leak() {
    fn check<T>(tolerance: f64)
    where
        T: RealField + FromPrimitive + ToPrimitive + Default + Send + Sync + Debug,
    {
        let table = [66.0, 33.0, 2.0 / 3.0, 1.0 / 3.0];
        for result in both::<T>(&table, &[2, 2]).expect("a joint table") {
            let leak = result.info_leak().to_f64().expect("a finite leak");
            assert!((leak - 1.0).abs() < tolerance, "leak {leak}");
        }
    }
    check::<f64>(1e-12);
    check::<f32>(1e-4);
}

fn assert_invalid(result: Result<[SurdResult<f64>; 2], CausalTensorError>, fragment: &str) {
    match result {
        Err(CausalTensorError::InvalidParameter(message)) => {
            assert!(message.contains(fragment), "{message}");
        }
        other => panic!("expected InvalidParameter({fragment}), got {other:?}"),
    }
}

#[test]
fn test_cells_that_are_no_mass_are_refused() {
    let table = [0.1, 0.2, 0.3, 0.4];
    for cell in 0..4 {
        for bad in [-0.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut table = table;
            table[cell] = bad;
            assert_invalid(both(&table, &[2, 2]), "finite and non-negative");
        }
    }
    // Dividing by the negative total would turn these into a valid distribution.
    assert_invalid(both(&table.map(|v| -v), &[2, 2]), "finite and non-negative");
}

#[test]
fn test_a_total_past_the_scalar_range_is_refused() {
    assert_invalid(both(&[1e308; 4], &[2, 2]), "past the scalar range");
}

#[test]
fn test_a_table_without_axes_is_refused() {
    assert_invalid(both(&[1.0], &[]), "target axis");
}

/// `BFloat16` has an epsilon of 1/128: an axis of 128 states is accepted, one of 129 is not.
#[test]
fn test_an_axis_finer_than_the_scalar_is_refused() {
    let uniform = |states: usize| vec![1.0; 2 * states];
    assert!(both::<BFloat16>(&uniform(128), &[2, 128]).is_ok());
    match both::<BFloat16>(&uniform(129), &[2, 129]) {
        Err(CausalTensorError::InvalidParameter(message)) => {
            assert!(message.contains("more states"), "{message}");
        }
        other => panic!("expected InvalidParameter, got {other:?}"),
    }
    assert!(both::<f32>(&uniform(129), &[2, 129]).is_ok());
}

/// Sixteen by sixteen source states, where the cells with `T = (S1 + S2) mod 8` weigh 9 and the
/// others 1. Given both sources, `T` has one state of mass 9/16 and seven of 1/16, so
/// `I(T; S1, S2) = 3 - 9/16 log2(16/9) - 7/16 * 4`. Neither source alone says anything. In
/// `BFloat16` one running sum over the 2048 cells stops growing, and each of the eight target
/// states adds less than 16 epsilons.
#[test]
fn test_a_table_of_many_cells_keeps_its_information() {
    fn check<T>(tolerance: f64)
    where
        T: RealField + FromPrimitive + ToPrimitive + Default + Send + Sync + Debug,
    {
        let table: Vec<f64> = (0..8 * 16 * 16)
            .map(|cell| {
                let (t, a, b) = (cell / 256, cell / 16 % 16, cell % 16);
                if (a + b) % 8 == t { 9.0 } else { 1.0 }
            })
            .collect();
        let expected = 0.783_082_813_311_300_8;
        for result in both::<T>(&table, &[8, 16, 16]).expect("a joint table") {
            assert_terms(result.redundant_info(), &[], tolerance, "sources alone");
            let terms: &[(&[usize], f64)] = &[(&[1, 2], expected)];
            assert_terms(result.synergistic_info(), terms, tolerance, "both sources");
            let leak = result.info_leak().to_f64().expect("a finite leak");
            assert!((leak - (1.0 - expected / 3.0)).abs() < tolerance, "{leak}");
        }
    }
    check::<f64>(1e-12);
    check::<f32>(1e-5);
    check::<BFloat16>(0.05);
}

/// The source is in state 0 only for `T = 0` and in state 2 only for `T = 1`, each time with a
/// probability of 1/m, and otherwise in state 1. `T` is even, so either target state has a specific
/// information of 1/m bit. In `BFloat16` 1/8 bit is the smallest one that counts.
#[test]
fn test_the_smallest_information_that_counts() {
    fn check<T>(m: f64, expected: &[(&[usize], f64)])
    where
        T: RealField + FromPrimitive + ToPrimitive + Default + Send + Sync + Debug,
    {
        let table = [1.0, m - 1.0, 0.0, 0.0, m - 1.0, 1.0];
        for result in both::<T>(&table, &[2, 3]).expect("a joint table") {
            assert_terms(result.redundant_info(), expected, 1e-6, "one source");
        }
    }
    check::<BFloat16>(8.0, &[(&[1], 0.125)]);
    check::<BFloat16>(16.0, &[]);
    check::<f32>(16.0, &[(&[1], 0.0625)]);
}

/// `S1` equals `T`, and the parity of the other three sources equals `T` three times in four. All
/// the information is unique to `S1`: every pair with `S1` says as much as `S1`, and the three
/// other sources together say less.
#[test]
fn test_a_weaker_triple_adds_nothing_to_a_source_that_decides_the_target() {
    let mut table = vec![0.0; 32];
    for t in 0..2_usize {
        for rest in 0..8_usize {
            let agrees = rest.count_ones() as usize % 2 == t;
            table[t * 16 + t * 8 + rest] = if agrees { 3.0 } else { 1.0 };
        }
    }
    for result in both::<f64>(&table, &[2; 5]).expect("a joint table") {
        assert_terms(result.redundant_info(), &[(&[1], 1.0)], 1e-12, "unique");
        assert_terms(result.synergistic_info(), &[], 1e-12, "synergy");
        // 1 - H(1/4)
        let triple = result.mutual_info()[&vec![2, 3, 4]];
        assert!((triple - 0.188_721_875_540_867).abs() < 1e-12, "{triple}");
    }
}

/// The normalization makes the result independent of the unit the masses are given in.
#[test]
fn test_scaling_the_table_changes_nothing() {
    let table = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0];
    let shape = [2, 2, 2];
    let [reference, _] = both::<f64>(&table, &shape).expect("a joint table");
    for scale in [1e-12, 1e-3, 7.0, 1e9] {
        let scaled = table.map(|v| v * scale);
        for result in both::<f64>(&scaled, &shape).expect("a joint table") {
            assert!((result.info_leak() - reference.info_leak()).abs() < 1e-12);
            for (key, value) in reference.mutual_info() {
                assert!((result.mutual_info()[key] - value).abs() < 1e-12);
            }
        }
    }
    // A total below 1e-14 is no mass.
    let vanishing = table.map(|v| v * 1e-16);
    assert_eq!(
        both::<f64>(&vanishing, &shape).unwrap_err(),
        CausalTensorError::InvalidOperation
    );
}
