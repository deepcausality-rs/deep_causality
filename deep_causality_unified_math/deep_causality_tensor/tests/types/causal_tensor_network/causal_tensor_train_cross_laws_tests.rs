/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Cross interpolation reproduces a function exactly once the rank cap reaches its rank (Oseledets
//! and Tyrtyshnikov, 2010). The functions here have distinct extents on every site, a known rank,
//! and are complex, discrete or widely scaled.

use deep_causality_algebra::ConjugateScalar;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{
    CausalTensorError, CausalTensorTrain, CrossConfig, TensorTrain, Truncation,
};

type C = Complex<f64>;

/// Accuracy relative to the largest value of the function; the interpolation submatrices of the
/// fixtures have condition numbers below 1e4.
const TOL: f64 = 1e-11;

fn config(cap: usize, seed: u64) -> CrossConfig<f64> {
    CrossConfig::new(8, cap, 1e-10, 64, seed).expect("valid config")
}

fn indices(dims: &[usize]) -> Vec<Vec<usize>> {
    dims.iter().fold(vec![vec![]], |acc, &n| {
        acc.iter()
            .flat_map(|p| {
                (0..n).map(move |i| {
                    let mut q = p.clone();
                    q.push(i);
                    q
                })
            })
            .collect()
    })
}

fn assert_exact<T: ConjugateScalar<Real = f64>, F: Fn(&[usize]) -> T>(
    t: &CausalTensorTrain<T>,
    dims: &[usize],
    f: F,
) {
    assert_eq!(t.phys_dims(), dims);
    let all = indices(dims);
    let scale = all.iter().map(|i| f(i).modulus()).fold(0.0, f64::max);
    for i in &all {
        let e = (t.eval(i).expect("in range") - f(i)).modulus();
        assert!(e <= TOL * scale, "error {e:e} at {i:?}, scale {scale:e}");
    }
}

/// Rank 3 across every bond: three products of site factors with pairwise different phases.
fn rank_three(i: &[usize]) -> C {
    (0..3).fold(Complex::new(0.0, 0.0), |acc, r| {
        let phase: f64 = i
            .iter()
            .enumerate()
            .map(|(k, &v)| (0.4 + 0.9 * r as f64) * (v as f64) * (1.0 + 0.3 * k as f64))
            .sum();
        acc + Complex::new(phase.cos(), phase.sin()) * Complex::new(1.0 + r as f64, -0.5)
    })
}

#[test]
fn test_cross_is_exact_at_the_true_rank_for_every_seed() {
    let dims = [4usize, 3, 5, 4];
    for seed in 0..20 {
        for cap in [3usize, 6] {
            let (t, residual) =
                CausalTensorTrain::cross(&dims, rank_three, &config(cap, seed)).expect("cross");
            assert_eq!(t.bond_dims(), vec![3, 3, 3], "seed {seed}, cap {cap}");
            assert!(residual <= TOL);
            assert_exact(&t, &dims, rank_three);
        }
    }
}

/// The initial column set is all of the second axis in random order, and three of its four columns
/// are equal. The rank is 2 wherever the distinct column falls in that order.
#[test]
fn test_cross_finds_the_rank_behind_repeated_columns() {
    let dims = [5usize, 4];
    let f = |i: &[usize]| 1.0 + i[0] as f64 + if i[1] == 2 { 3.0 } else { 0.0 };
    for seed in 0..40 {
        let (t, residual) = CausalTensorTrain::cross(&dims, f, &config(4, seed)).expect("cross");
        assert_eq!(t.bond_dims(), vec![2], "seed {seed}");
        assert!(residual <= TOL);
        assert_exact(&t, &dims, f);
    }
}

#[test]
fn test_cross_respects_the_rank_cap_and_reports_the_misfit() {
    let dims = [4usize, 3, 5, 4];
    let (t, residual) = CausalTensorTrain::cross(&dims, rank_three, &config(2, 3)).expect("cross");
    assert_eq!(t.bond_dims(), vec![2, 2, 2]);
    // The sampled estimate is a lower bound of the true relative maximum error, and it is not
    // negligible because the function has rank 3.
    let all = indices(&dims);
    let worst = all
        .iter()
        .map(|i| (t.eval(i).expect("in range") - rank_three(i)).modulus())
        .fold(0.0, f64::max);
    let small = all
        .iter()
        .map(|i| rank_three(i).modulus())
        .fold(f64::INFINITY, f64::min);
    assert!(residual > 1e-3);
    assert!(residual <= worst / small);
}

#[test]
fn test_cross_is_scale_free() {
    let dims = [4usize, 3, 5];
    for scale in [1e-300, 1e-200, 1e-150, 1e150, 1e200, 1e300] {
        let f = |i: &[usize]| rank_three(i) * Complex::new(scale, 0.0);
        let (t, residual) = CausalTensorTrain::cross(&dims, f, &config(5, 1)).expect("cross");
        assert_eq!(t.bond_dims(), vec![3, 3], "scale {scale:e}");
        assert!(residual <= TOL);
        assert_exact(&t, &dims, f);

        // The misfit of a capped train is reported relative to the function at any scale.
        let (_, coarse) = CausalTensorTrain::cross(&dims, f, &config(1, 1)).expect("cross");
        let (_, unit) = CausalTensorTrain::cross(&dims, rank_three, &config(1, 1)).expect("cross");
        assert!((coarse - unit).abs() <= 1e-9 * unit, "{coarse} vs {unit}");
    }
}

#[test]
fn test_cross_of_the_zero_function_is_zero() {
    let (t, residual) =
        CausalTensorTrain::cross(&[3, 4, 2], |_| 0.0f64, &config(4, 1)).expect("cross");
    assert_eq!(residual, 0.0);
    assert_eq!(t.phys_dims(), &[3, 4, 2]);
    assert!(
        t.to_dense()
            .expect("small")
            .as_slice()
            .iter()
            .all(|x| *x == 0.0)
    );
}

/// 2⁷⁰ entries exceed any dense index; the cross touches only fibers.
#[test]
fn test_cross_beyond_the_dense_index_range() {
    let dims = [2usize; 70];
    let f = |i: &[usize]| 1.0 + i.iter().sum::<usize>() as f64;
    let mut calls = 0usize;
    let (t, residual) = CausalTensorTrain::cross(
        &dims,
        |i| {
            calls += 1;
            f(i)
        },
        &config(4, 9),
    )
    .expect("cross");
    // 1 + Σ i_k is rank 2 across every bond.
    assert!(t.bond_dims().iter().all(|&r| r == 2));
    assert!(residual <= TOL);
    let ones = vec![1usize; 70];
    assert!((t.eval(&ones).expect("in range") - 71.0).abs() <= 71.0 * TOL);
    // Every pass evaluates at most cap·n·cap entries per site: two passes per sweep, one to build.
    assert!(calls <= (2 * 8 + 1) * 70 * 4 * 2 * 4 + 64);
}

#[test]
fn test_cross_spends_exactly_the_requested_check_samples() {
    let dims = [4usize, 3, 5];
    let calls = |samples: usize| {
        let mut n = 0usize;
        let cfg = CrossConfig::new(3, 3, 1e-10, samples, 5).expect("valid");
        let (t, residual) = CausalTensorTrain::cross(
            &dims,
            |i| {
                n += 1;
                rank_three(i)
            },
            &cfg,
        )
        .expect("cross");
        assert_exact(&t, &dims, rank_three);
        assert!(residual <= TOL);
        n
    };
    assert_eq!(calls(17) - calls(0), 17);
}

/// One sweep evaluates each pass once: L→R over sites 0 and 1, R→L over sites 2 and 1, and the
/// final build over all three. With every index set at rank 2 on a [4, 3, 5] grid that is
/// (4·2 + 2·3·2) + (2·5 + 2·3·2) + (4·2 + 2·3·2 + 2·5) = 72 evaluations.
#[test]
fn test_cross_single_sweep_budget() {
    let f = |i: &[usize]| (1 + i[0]) as f64 + (2 * i[1] + i[2] * i[2]) as f64;
    let mut n = 0usize;
    let cfg = CrossConfig::new(1, 2, 0.0, 0, 5).expect("valid");
    let (t, _) = CausalTensorTrain::cross(
        &[4, 3, 5],
        |i| {
            n += 1;
            f(i)
        },
        &cfg,
    )
    .expect("cross");
    assert_exact(&t, &[4, 3, 5], f);
    assert_eq!(n, 72);
}

/// The sweeps end at the first one that leaves the index sets unchanged. Confirming a fixed point
/// takes at least a second sweep, and a larger limit adds nothing.
#[test]
fn test_cross_stops_at_a_fixed_point_of_the_index_sets() {
    let calls = |sweeps: usize| {
        let mut n = 0usize;
        let cfg = CrossConfig::new(sweeps, 3, 1e-10, 0, 5).expect("valid");
        CausalTensorTrain::cross(
            &[4, 3, 5, 4],
            |i| {
                n += 1;
                rank_three(i)
            },
            &cfg,
        )
        .expect("cross");
        n
    };
    assert!(calls(30) > calls(1));
    assert_eq!(calls(30), calls(60));
}

/// The oracle is defined on the grid only.
#[test]
fn test_cross_samples_only_indices_of_the_grid() {
    let dims = [4usize, 3, 5, 4];
    for seed in 0..10 {
        let f = |i: &[usize]| {
            assert!(
                i.len() == 4 && i.iter().zip(&dims).all(|(v, n)| v < n),
                "{i:?}"
            );
            rank_three(i)
        };
        let (t, _) = CausalTensorTrain::cross(&dims, f, &config(6, seed)).expect("cross");
        assert_exact(&t, &dims, rank_three);
    }
}

/// Only two of the six slices of the middle site are non-zero, and the right-to-left sweep must
/// move the first bond's column onto one of them.
#[test]
fn test_cross_locates_the_support_of_a_sparse_function() {
    let dims = [3usize, 6, 4];
    let f = |i: &[usize]| {
        let h = match i[1] {
            4 => 1.0,
            5 => 1.0 + i[2] as f64,
            _ => 0.0,
        };
        (1.0 + i[0] as f64) * h
    };
    for seed in 0..20 {
        let (t, _) = CausalTensorTrain::cross(&dims, f, &config(2, seed)).expect("cross");
        assert_eq!(t.bond_dims(), vec![1, 2], "seed {seed}");
        assert_exact(&t, &dims, f);
    }
}

/// The interpolation submatrix is a permuted diagonal whose entries span four decades, so a
/// pivot taken from any other position is zero.
#[test]
fn test_cross_of_a_graded_diagonal() {
    let dims = [5usize, 5];
    let f = |i: &[usize]| {
        if i[0] == i[1] {
            10f64.powi(i[0] as i32)
        } else {
            0.0
        }
    };
    for seed in 0..40 {
        let (t, _) = CausalTensorTrain::cross(&dims, f, &config(5, seed)).expect("cross");
        assert_eq!(t.bond_dims(), vec![5], "seed {seed}");
        assert_exact(&t, &dims, f);
    }
}

/// After the first elimination step the entries to the right of the first pivot exceed all
/// remaining pivots and must not be mistaken for one.
#[test]
fn test_cross_of_an_arrow_shaped_matrix() {
    let dims = [4usize, 4];
    let f = |i: &[usize]| match (i[0], i[1]) {
        (0, 0) => 2.0,
        (0, _) => 1.0,
        (r, k) if r == k => 0.1 * r as f64,
        _ => 0.0,
    };
    for seed in 0..40 {
        let (t, _) = CausalTensorTrain::cross(&dims, f, &config(4, seed)).expect("cross");
        assert_eq!(t.bond_dims(), vec![4], "seed {seed}");
        assert_exact(&t, &dims, f);
    }
}

/// Rows 0 and 1 are proportional up to 1e-10. Interpolating rows 2 and 3 from them would amplify rounding by
/// 1e10; the pivot rows must be the well separated ones.
#[test]
fn test_cross_pivots_on_well_separated_rows() {
    let rows = [
        [1.1, 0.7],
        [0.37, 0.37 * 0.7 / 1.1 + 1e-10],
        [1.3, 3.1],
        [2.3, -5.7],
    ];
    let f = |i: &[usize]| rows[i[0]][i[1]];
    for seed in 0..10 {
        let (t, _) = CausalTensorTrain::cross(&[4, 2], f, &config(2, seed)).expect("cross");
        assert_eq!(t.bond_dims(), vec![2]);
        assert_exact(&t, &[4, 2], f);
    }
}

/// Full rank 40 needs all 40 columns in the random initial set.
#[test]
fn test_cross_draws_every_column_when_the_cap_requires_it() {
    let dims = [40usize, 40];
    let f = |i: &[usize]| if i[0] == i[1] { 1.0 + i[0] as f64 } else { 0.0 };
    let (t, _) = CausalTensorTrain::cross(&dims, f, &config(40, 1)).expect("cross");
    assert_eq!(t.bond_dims(), vec![40]);
    assert_exact(&t, &dims, f);
}

#[test]
fn test_cross_is_reproducible_from_its_seed() {
    let dims = [4usize, 3, 5, 4];
    let run = |seed| CausalTensorTrain::cross(&dims, rank_three, &config(2, seed)).expect("cross");
    assert_eq!(run(11), run(11));
    // A capped cross depends on its random start, so some seed selects another skeleton.
    assert!((0..10).any(|s| run(s) != run(11)));
}

#[test]
fn test_cross_order_one_samples_every_entry_once() {
    let mut seen = Vec::new();
    let (t, residual) = CausalTensorTrain::cross(
        &[5],
        |i| {
            seen.push(i.to_vec());
            Complex::new(i[0] as f64, 1.0)
        },
        &config(2, 1),
    )
    .expect("cross");
    assert_eq!(seen, indices(&[5]));
    assert_eq!(residual, 0.0);
    for i in 0..5 {
        assert_eq!(t.eval(&[i]).expect("in range"), Complex::new(i as f64, 1.0));
    }
}

#[test]
fn test_cross_error_variants() {
    let cfg = config(3, 1);
    for shape in [&[] as &[usize], &[3, 0, 2]] {
        assert_eq!(
            CausalTensorTrain::cross(shape, |_| 1.0f64, &cfg),
            Err(CausalTensorError::EmptyTensor)
        );
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            CausalTensorTrain::cross(&[4], |i| if i[0] == 3 { bad } else { 1.0 }, &cfg),
            Err(CausalTensorError::CrossSampleFailure)
        );
        assert_eq!(
            CausalTensorTrain::cross(&[4, 3], |i| if i[0] == 3 { bad } else { 1.0 }, &cfg),
            Err(CausalTensorError::CrossSampleFailure)
        );
    }
}

/// A value the interpolation never visits still fails when the residual check samples it.
#[test]
fn test_cross_reports_a_non_finite_check_sample() {
    let dims = [6usize, 7];
    let run = |samples: usize| {
        let mut visited = Vec::new();
        let cfg = CrossConfig::new(1, 1, 0.0, 0, 2).expect("valid");
        CausalTensorTrain::cross(
            &dims,
            |i| {
                visited.push(i.to_vec());
                1.0f64
            },
            &cfg,
        )
        .expect("cross");
        let cfg = CrossConfig::new(1, 1, 0.0, samples, 2).expect("valid");
        CausalTensorTrain::cross(
            &dims,
            |i| {
                if visited.iter().any(|v| v == i) {
                    1.0
                } else {
                    f64::NAN
                }
            },
            &cfg,
        )
        .map(|_| ())
    };
    assert_eq!(run(0), Ok(()));
    assert_eq!(run(200), Err(CausalTensorError::CrossSampleFailure));
}

#[test]
fn test_apply_nonlinear_matches_the_entrywise_map() {
    // exp of a sum of site terms is a product: rank 1 from a rank-2 argument.
    let dims = [3usize, 5, 4];
    let g = |i: &[usize]| 0.2 * i[0] as f64 - 0.3 * i[1] as f64 + 0.1 * (i[2] * i[2]) as f64;
    let x = CausalTensorTrain::from_fn(&dims, g, &Truncation::by_tol(1e-12).expect("valid"))
        .expect("tt-svd");
    let (t, residual) = x
        .apply_nonlinear(|v| v.exp(), &config(4, 1))
        .expect("cross");
    assert_eq!(t.bond_dims(), vec![1, 1]);
    assert!(residual <= TOL);
    assert_exact(&t, &dims, |i| g(i).exp());

    assert_eq!(
        x.apply_nonlinear(|_| f64::NAN, &config(4, 1)),
        Err(CausalTensorError::CrossSampleFailure)
    );
}
