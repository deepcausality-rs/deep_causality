/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the HKT law generators and the comparator they are asserted with.
//!
//! A defect here is silent. The generators and `approx_eq` are what every law suite in
//! `tests/extensions` measures against, so a comparator that accepts too much or a sweep that
//! covers less than its doc claims weakens those suites without failing anything itself.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::utils_tests::{
    LawRng, approx_eq, approx_eq_slice, chain_cases, graph_cases, manifold_cases, path_complex,
    path_complex_len,
};
use deep_causality_topology::{ChainComplex, ReggeGeometry};

const TOL: f64 = 1e-9;

// ----------------------------------------------------------------------------
// approx_eq
// ----------------------------------------------------------------------------

#[test]
fn approx_eq_accepts_a_difference_inside_the_tolerance() {
    assert!(approx_eq(1.0, 1.0 + 1e-12, TOL));
    assert!(approx_eq(0.0, 0.0, TOL));
    assert!(approx_eq(0.0, -0.0, TOL));
    // The relative arm: the absolute difference is well above `tol`, the relative one is not.
    assert!(approx_eq(1e6, 1e6 + 1e-4, TOL));
}

#[test]
fn approx_eq_rejects_a_difference_outside_the_tolerance() {
    assert!(!approx_eq(1.0, 1.1, TOL));
    assert!(!approx_eq(1e300, 1.0, TOL));
}

#[test]
fn approx_eq_rejects_nan_on_either_side() {
    assert!(!approx_eq(f64::NAN, f64::NAN, TOL));
    assert!(!approx_eq(f64::NAN, 1.0, TOL));
    assert!(!approx_eq(1.0, f64::NAN, TOL));
}

#[test]
fn approx_eq_rejects_an_infinity_against_a_finite_value() {
    // Both tolerance terms evaluate to infinity when either operand is infinite, and `inf <= inf`
    // holds, so a comparator without the finiteness check accepts every pair below. That made a
    // law that overflowed on one side indistinguishable from one that held.
    assert!(!approx_eq(f64::INFINITY, 1.0, TOL));
    assert!(!approx_eq(1.0, f64::INFINITY, TOL));
    assert!(!approx_eq(f64::NEG_INFINITY, 0.0, TOL));
    assert!(!approx_eq(f64::INFINITY, f64::NEG_INFINITY, TOL));
}

#[test]
fn approx_eq_accepts_an_infinity_against_itself() {
    // Exact equality still settles it, so two sides that overflow the same way still agree.
    assert!(approx_eq(f64::INFINITY, f64::INFINITY, TOL));
    assert!(approx_eq(f64::NEG_INFINITY, f64::NEG_INFINITY, TOL));
}

#[test]
fn approx_eq_slice_compares_length_and_elements() {
    assert!(approx_eq_slice(&[1.0, 2.0], &[1.0, 2.0 + 1e-12], TOL));
    assert!(approx_eq_slice(&[], &[], TOL));
    assert!(!approx_eq_slice(&[1.0, 2.0], &[1.0], TOL));
    assert!(!approx_eq_slice(&[1.0, 2.0], &[1.0, 2.5], TOL));
    assert!(!approx_eq_slice(&[1.0, f64::INFINITY], &[1.0, 2.0], TOL));
}

// ----------------------------------------------------------------------------
// LawRng
// ----------------------------------------------------------------------------

#[test]
fn a_seed_reproduces_its_own_sequence() {
    let mut first = LawRng::new(0x0D15_EA5E);
    let mut second = LawRng::new(0x0D15_EA5E);
    let a: Vec<u64> = (0..16).map(|_| first.next_u64()).collect();
    let b: Vec<u64> = (0..16).map(|_| second.next_u64()).collect();
    assert_eq!(
        a, b,
        "a reported counterexample has to replay from its seed"
    );
}

// x' = 6364136223846793005 x + 1442695040888963407 (mod 2^64) from x = seed ^ 0x9E3779B97F4A7C15,
// reported without its low 11 bits, evaluated in exact integer arithmetic outside this crate. A
// recorded seed replays its counterexample only while this sequence holds.
#[test]
fn the_sequence_is_the_one_its_seed_has_always_named() {
    let mut rng = LawRng::new(0);
    let drawn: Vec<u64> = (0..4).map(|_| rng.next_u64()).collect();
    assert_eq!(
        drawn,
        [
            1_580_400_933_071_063,
            5_998_998_416_737_105,
            6_325_018_104_276_209,
            6_629_204_314_476_685
        ]
    );
    let mut rng = LawRng::new(0x0D15_EA5E);
    let drawn: Vec<u64> = (0..3).map(|_| rng.next_u64()).collect();
    assert_eq!(
        drawn,
        [
            7_734_614_548_770_148,
            6_170_588_419_630_588,
            769_502_415_833_089
        ]
    );
}

#[test]
fn below_stays_in_range_and_answers_a_zero_bound() {
    let mut rng = LawRng::new(0x0B_E107);
    let mut seen = [false; 5];
    for _ in 0..256 {
        seen[rng.below(5)] = true;
    }
    assert_eq!(seen, [true; 5], "every value below the bound is drawn");
    // A zero bound has no legal answer, so the generator clamps instead of dividing by zero.
    assert_eq!(rng.below(0), 0);
}

#[test]
fn scalar_draws_the_awkward_values_it_advertises() {
    let mut rng = LawRng::new(0x5CA1);
    let drawn: Vec<f64> = (0..512).map(|_| rng.scalar(8.0)).collect();

    assert!(
        drawn.iter().any(|x| x.is_subnormal()),
        "no subnormal drawn: `f64::MIN_POSITIVE` is the smallest positive normal, so reaching for \
         it leaves the subnormal path untested"
    );
    assert!(
        drawn.contains(&8e12),
        "no large magnitude drawn: it is `mag` scaled by 1e12"
    );
    for negative in [false, true] {
        assert!(
            drawn
                .iter()
                .any(|x| *x == 0.0 && x.is_sign_negative() == negative),
            "both zeros are drawn; negative: {negative}"
        );
    }
    // The rest fills `[-mag, mag]`: every eighth of the interval is reached.
    let ordinary: Vec<f64> = drawn.iter().copied().filter(|x| *x != 8e12).collect();
    assert!(ordinary.iter().all(|x| x.abs() <= 8.0));
    for k in 0..8 {
        let low = -8.0 + 2.0 * k as f64;
        assert!(
            ordinary.iter().any(|x| (low..low + 2.0).contains(x)),
            "nothing drawn in [{low}, {})",
            low + 2.0
        );
    }
    assert!(drawn.iter().all(|x| x.is_finite()), "an infinity was drawn");
}

#[test]
fn well_scaled_stays_in_range_and_leaves_the_extremes_out() {
    let mut rng = LawRng::new(0x5CA1 ^ 1);
    let drawn = rng.well_scaled_vec(512, 4.0);
    assert_eq!(drawn.len(), 512);
    for k in 0..8 {
        let low = -4.0 + k as f64;
        assert!(
            drawn.iter().any(|x| (low..low + 1.0).contains(x)),
            "nothing drawn in [{low}, {})",
            low + 1.0
        );
    }
    for x in drawn {
        assert!(x.abs() <= 4.0, "well_scaled left its range: {x}");
        assert!(
            x == 0.0 || x.is_normal(),
            "well_scaled drew a subnormal, which is what `scalar` is for: {x}"
        );
    }
}

#[test]
fn scalars_returns_the_requested_count() {
    let mut rng = LawRng::new(0x5CA1 ^ 2);
    assert_eq!(rng.scalars(7, 3.0).len(), 7);
    assert!(rng.scalars(0, 3.0).is_empty());
}

// ----------------------------------------------------------------------------
// Generators
// ----------------------------------------------------------------------------

#[test]
fn path_complex_len_matches_the_complex_it_describes() {
    for n in [2usize, 3, 5, 9] {
        let complex = path_complex::<f64>(n);
        let simplices: usize = complex
            .skeletons()
            .iter()
            .map(|s| s.simplices().len())
            .sum();
        assert_eq!(
            path_complex_len(n),
            simplices,
            "the advertised data length disagrees with the complex at n={n}"
        );
    }
}

#[test]
#[should_panic(expected = "a path complex needs at least two vertices")]
fn path_complex_rejects_a_degenerate_vertex_count() {
    let _ = path_complex::<f64>(1);
}

#[test]
#[should_panic(expected = "a path complex needs at least two vertices")]
fn path_complex_len_rejects_a_degenerate_vertex_count() {
    // The same precondition, because `2 * n - 1` describes no complex below two vertices and
    // underflows at zero.
    let _ = path_complex_len(1);
}

#[test]
fn manifold_cases_sweep_every_legal_cursor() {
    // A path on `n` vertices has `2n - 1` simplices, and each one is a focus, without a metric and
    // with one.
    let expected: Vec<(usize, usize, bool)> = [3, 5, 9]
        .into_iter()
        .flat_map(|len| {
            (0..len).flat_map(move |cursor| [(len, cursor, false), (len, cursor, true)])
        })
        .collect();
    let swept: Vec<(usize, usize, bool)> = manifold_cases(0xC4A1)
        .iter()
        .map(|c| {
            (
                c.value.data().len(),
                c.value.cursor(),
                c.value.metric().is_some(),
            )
        })
        .collect();
    assert_eq!(swept, expected);
}

/// The metric of a case holds the distances between consecutive vertices at `0, 1, 4, 9, 16`.
#[test]
fn manifold_cases_carry_unequal_edge_lengths() {
    let lengths = ReggeGeometry::new(CausalTensor::from_vec(vec![1.0, 3.0, 5.0, 7.0], &[4]));
    let cases = manifold_cases(0xC4A1);
    let widest = cases.last().expect("at least one case");
    assert_eq!(widest.value.metric(), Some(&lengths));
}

#[test]
fn graph_cases_sweep_widths_and_cursors() {
    let cases = graph_cases(0xC4A1 ^ 1);
    // One case per legal cursor at each of the four widths.
    assert_eq!(cases.len(), 1 + 2 + 3 + 6);
    for case in &cases {
        assert_eq!(
            case.value.data().len(),
            case.value.num_vertices(),
            "payload and vertex count disagree for {}",
            case.label
        );
    }
    let expected: Vec<(usize, usize)> = [1, 2, 3, 6]
        .into_iter()
        .flat_map(|n| (0..n).map(move |cursor| (n, cursor)))
        .collect();
    let swept: Vec<(usize, usize)> = cases
        .iter()
        .map(|c| (c.value.num_vertices(), c.value.cursor()))
        .collect();
    assert_eq!(swept, expected);
}

#[test]
fn graph_cases_join_consecutive_vertices() {
    for case in graph_cases(0xC4A1 ^ 4) {
        let n = case.value.num_vertices();
        for u in 0..n {
            let expected: Vec<usize> = (0..n).filter(|v| v.abs_diff(u) == 1).collect();
            assert_eq!(case.value.neighbors(u), Ok(&expected), "{}", case.label);
        }
    }
}

#[test]
fn path_complex_boundary_sends_each_edge_to_its_head_minus_its_tail() {
    // d1 of the edge [e, e+1] is [e+1] - [e].
    for n in [2usize, 3, 5] {
        let complex = path_complex::<f64>(n);
        let d1 = ChainComplex::boundary_matrix(&complex, 1);
        assert_eq!(d1.shape(), (n, n - 1));
        for v in 0..n {
            for e in 0..n - 1 {
                let expected = i8::from(v == e + 1) - i8::from(v == e);
                assert_eq!(d1.get_value_at(v, e), expected, "n={n}, ({v}, {e})");
            }
        }
        let edges: Vec<Vec<usize>> = complex.skeletons()[1]
            .simplices()
            .iter()
            .map(|s| s.vertices().clone())
            .collect();
        let expected: Vec<Vec<usize>> = (0..n - 1).map(|e| vec![e, e + 1]).collect();
        assert_eq!(edges, expected);
    }
}

#[test]
fn chain_cases_never_generate_an_empty_chain() {
    // Load-bearing for the adjunction law suite: every assertion there reads a stored weight, and
    // `right_adjunct` and `counit` answer an empty chain with an `Err` rather than a value. CSR
    // drops explicit zeros, so an empty chain is one generated `0.0` away.
    let cases = chain_cases(0xC4A1 ^ 2);
    assert!(!cases.is_empty());
    for case in &cases {
        assert!(
            !case.value.weights().values().is_empty(),
            "{} generated a chain that stores nothing",
            case.label
        );
    }
}

#[test]
fn chain_cases_vary_grade_and_sparsity() {
    let cases = chain_cases(0xC4A1 ^ 3);
    let mut expected = Vec::new();
    for n in [2usize, 3, 4] {
        for (grade, cells) in [(0, n), (1, n - 1)] {
            expected.push((n, grade, (0..cells).collect::<Vec<usize>>()));
            expected.push((n, grade, (0..cells).step_by(2).collect()));
        }
    }
    let swept: Vec<(usize, usize, Vec<usize>)> = cases
        .iter()
        .map(|c| {
            let vertices = c.value.complex().skeletons()[0].simplices().len();
            let columns = c.value.weights().col_indices().clone();
            (vertices, c.value.grade(), columns)
        })
        .collect();
    assert_eq!(swept, expected, "a dense and a gapped row per grade");
    // A weight close to zero would make a relative comparison meaningless.
    for case in &cases {
        for w in case.value.weights().values() {
            assert!((0.5..=6.0).contains(&w.abs()), "{}: weight {w}", case.label);
        }
    }
}
