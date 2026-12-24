/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensor, CausalTensorError, CausalTensorStatsExt, Tensor};
use std::f64::consts::PI;

const EPS: f64 = 1e-12;

/// Asserts agreement to `ulps` units of relative rounding.
fn assert_close(got: f64, want: f64, ulps: f64) {
    assert!(
        (got - want).abs() <= ulps * f64::EPSILON * want.abs(),
        "got {got:e}, want {want:e}"
    );
}

/// Columns `x`, `y1`, `y2` of Anscombe's quartet (F. J. Anscombe, "Graphs in Statistical
/// Analysis", The American Statistician 27(1), 17-21, 1973).
fn anscombe() -> CausalTensor<f64> {
    let rows = [
        [10.0, 8.04, 9.14],
        [8.0, 6.95, 8.14],
        [13.0, 7.58, 8.74],
        [9.0, 8.81, 8.77],
        [11.0, 8.33, 9.26],
        [14.0, 9.96, 8.10],
        [6.0, 7.24, 6.13],
        [4.0, 4.26, 3.10],
        [12.0, 10.84, 9.13],
        [7.0, 4.82, 7.26],
        [5.0, 5.68, 4.74],
    ];
    CausalTensor::new(rows.concat(), vec![11, 3]).unwrap()
}

// --- sample_mean ---

#[test]
fn sample_mean_returns_column_means() {
    // 3 observations x 2 variables.
    // col0 = [1,3,5] -> mean 3 ; col1 = [2,4,6] -> mean 4
    let t = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![3, 2]).unwrap();
    let means = t.sample_mean().expect("mean computes");
    assert_eq!(means.shape(), &[2]);
    assert!((means.as_slice()[0] - 3.0).abs() < EPS);
    assert!((means.as_slice()[1] - 4.0).abs() < EPS);
}

#[test]
fn sample_mean_single_observation_is_allowed() {
    // A single observation has a well-defined mean (it is the observation).
    let t = CausalTensor::<f64>::new(vec![7.0, 9.0], vec![1, 2]).unwrap();
    let means = t.sample_mean().expect("mean computes for one observation");
    assert_eq!(means.shape(), &[2]);
    assert!((means.as_slice()[0] - 7.0).abs() < EPS);
    assert!((means.as_slice()[1] - 9.0).abs() < EPS);
}

#[test]
fn sample_mean_rejects_non_2d_tensor() {
    let t = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let err = t.sample_mean().expect_err("1-D tensor must be rejected");
    assert!(matches!(err, CausalTensorError::DimensionMismatch));
}

#[test]
fn sample_mean_rejects_empty_tensor() {
    let t = CausalTensor::<f64>::new(vec![], vec![0, 2]).unwrap();
    let err = t.sample_mean().expect_err("empty tensor must be rejected");
    assert!(matches!(err, CausalTensorError::EmptyTensor));
}

#[test]
fn sample_mean_matches_the_published_quartet() {
    // Column sums 99, 82.51 and 82.51 over eleven observations.
    let means = anscombe().sample_mean().expect("mean computes");
    assert_eq!(means.shape(), &[3]);
    assert_close(means.as_slice()[0], 9.0, 4.0);
    assert_close(means.as_slice()[1], 82.51 / 11.0, 4.0);
    assert_close(means.as_slice()[2], 82.51 / 11.0, 4.0);
}

#[test]
fn sample_mean_stays_in_range_when_the_sum_does_not() {
    // The sum of either column exceeds f64::MAX; the mean does not.
    let t = CausalTensor::<f64>::new(
        vec![1.5e308, -1.5e308, 1.2e308, -1.7e308, 1.5e308, -1.0e308],
        vec![3, 2],
    )
    .unwrap();
    let means = t.sample_mean().expect("mean computes");
    assert_close(means.as_slice()[0], 1.4e308, 8.0);
    assert_close(means.as_slice()[1], -1.4e308, 8.0);
}

#[test]
fn a_permuted_data_matrix_is_read_by_index() {
    // Variables in rows, then transposed into observations by variables.
    let data = anscombe();
    let by_variable = CausalTensor::from_shape_fn(&[3, 11], |i| data.as_slice()[i[1] * 3 + i[0]]);
    let view = by_variable.permute_axes(&[1, 0]).unwrap();
    assert_eq!(view.sample_mean().unwrap(), data.sample_mean().unwrap());
    assert_eq!(
        view.sample_covariance().unwrap(),
        data.sample_covariance().unwrap()
    );
}

// --- sample_covariance ---

#[test]
fn sample_covariance_matches_the_published_quartet() {
    // Var(x) = 11, Cov(x, y1) = 5.501, Cov(x, y2) = 5.5; Var(y) follows from the deviations
    // Σy1² − (Σy1)²/11 with Σy1² = 660.1727 and Σy2² = 660.1763.
    let cov = anscombe().sample_covariance().expect("covariance computes");
    assert_eq!(cov.shape(), &[3, 3]);
    let at = |i: usize, j: usize| *cov.get(&[i, j]).expect("inside the shape");
    // The sums of squares cancel two digits, so the hand-derived variances carry ~100 ulp.
    let correction = 82.51 * 82.51 / 11.0;
    assert_close(at(0, 0), 11.0, 8.0);
    assert_close(at(0, 1), 5.501, 16.0);
    assert_close(at(0, 2), 5.5, 16.0);
    assert_close(at(1, 1), (660.1727 - correction) / 10.0, 200.0);
    assert_close(at(2, 2), (660.1763 - correction) / 10.0, 200.0);
    for i in 0..3 {
        for j in 0..3 {
            assert_eq!(at(i, j), at(j, i));
        }
    }
}

#[test]
fn sample_covariance_scales_with_the_units_of_each_column() {
    // Cov(a·x, b·y) = a·b·Cov(x, y). The sum of squares of the first column leaves the type at
    // a = 2^509 and its variance does not; powers of two make the scaling exact.
    let (a, b) = (2.0_f64.powi(509), 2.0_f64.powi(-480));
    let base = anscombe();
    let scaled = CausalTensor::from_shape_fn(&[11, 3], |i| {
        base.as_slice()[i[0] * 3 + i[1]] * [a, b, 1.0][i[1]]
    });
    let cov = base.sample_covariance().unwrap();
    let got = scaled.sample_covariance().unwrap();
    for (i, &si) in [a, b, 1.0].iter().enumerate() {
        for (j, &sj) in [a, b, 1.0].iter().enumerate() {
            let want = cov.get(&[i, j]).unwrap() * si * sj;
            assert_close(*got.get(&[i, j]).unwrap(), want, 16.0);
        }
    }
}

#[test]
fn sample_covariance_of_a_constant_column_is_exactly_zero() {
    // 0.1 + 0.1 + 0.1 rounds away from 0.3, so a mean taken as sum / 3 leaves a residual.
    let t = CausalTensor::<f64>::new(vec![0.1, 1.0, 0.1, 2.0, 0.1, 4.0], vec![3, 2]).unwrap();
    let cov = t.sample_covariance().expect("covariance computes");
    assert_eq!(*cov.get(&[0, 0]).unwrap(), 0.0);
    assert_eq!(*cov.get(&[0, 1]).unwrap(), 0.0);
    assert_close(*cov.get(&[1, 1]).unwrap(), 7.0 / 3.0, 8.0);
}

#[test]
fn sample_covariance_matches_closed_form() {
    // 4 observations x 2 variables.
    // x1 = [1,2,3,4] mean 2.5 ; x2 = [2,1,4,3] mean 2.5
    // cov = [[5/3, 1], [1, 5/3]]
    let t =
        CausalTensor::<f64>::new(vec![1.0, 2.0, 2.0, 1.0, 3.0, 4.0, 4.0, 3.0], vec![4, 2]).unwrap();
    let cov = t.sample_covariance().expect("covariance computes");
    assert_eq!(cov.shape(), &[2, 2]);
    let five_thirds = 5.0 / 3.0;
    assert!((*cov.get(&[0, 0]).unwrap() - five_thirds).abs() < EPS);
    assert!((*cov.get(&[1, 1]).unwrap() - five_thirds).abs() < EPS);
    assert!((*cov.get(&[0, 1]).unwrap() - 1.0).abs() < EPS);
    // Covariance is symmetric.
    assert!((*cov.get(&[0, 1]).unwrap() - *cov.get(&[1, 0]).unwrap()).abs() < EPS);
}

#[test]
fn sample_covariance_diagonal_equals_per_column_variance() {
    // col0 = [1,3,5] -> variance ((−2)²+0+2²)/2 = 4
    // col1 = [2,4,6] -> variance 4
    let t = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![3, 2]).unwrap();
    let cov = t.sample_covariance().expect("covariance computes");
    assert!((*cov.get(&[0, 0]).unwrap() - 4.0).abs() < EPS);
    assert!((*cov.get(&[1, 1]).unwrap() - 4.0).abs() < EPS);
}

#[test]
fn sample_covariance_rejects_single_observation() {
    let t = CausalTensor::<f64>::new(vec![1.0, 2.0], vec![1, 2]).unwrap();
    let err = t
        .sample_covariance()
        .expect_err("single observation must be rejected");
    assert!(matches!(err, CausalTensorError::InvalidParameter(_)));
}

#[test]
fn sample_covariance_rejects_non_2d_tensor() {
    let t = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let err = t
        .sample_covariance()
        .expect_err("1-D tensor must be rejected");
    assert!(matches!(err, CausalTensorError::DimensionMismatch));
}

#[test]
fn sample_covariance_rejects_zero_column_tensor() {
    let t = CausalTensor::<f64>::new(vec![], vec![3, 0]).unwrap();
    let err = t
        .sample_covariance()
        .expect_err("zero-column tensor must be rejected");
    assert!(matches!(err, CausalTensorError::EmptyTensor));
}

#[test]
fn either_zero_extent_is_an_empty_tensor_for_both_statistics() {
    for shape in [[0, 2], [3, 0], [0, 0]] {
        let t = CausalTensor::<f64>::new(vec![], shape.to_vec()).unwrap();
        assert_eq!(t.sample_mean(), Err(CausalTensorError::EmptyTensor));
        assert_eq!(t.sample_covariance(), Err(CausalTensorError::EmptyTensor));
    }
}

// --- logsumexp ---

#[test]
fn logsumexp_matches_naive_for_small_inputs() {
    let t = CausalTensor::<f64>::new(vec![0.1, 0.2, 0.3, 0.4], vec![4, 1]).unwrap();
    let naive = t.as_slice().iter().map(|x| x.exp()).sum::<f64>().ln();
    assert!((t.logsumexp() - naive).abs() < EPS);
}

#[test]
fn logsumexp_equals_ln_n_for_zeros() {
    let t = CausalTensor::<f64>::new(vec![0.0, 0.0, 0.0], vec![3, 1]).unwrap();
    assert!((t.logsumexp() - 3.0_f64.ln()).abs() < EPS);
}

#[test]
fn logsumexp_does_not_overflow_for_large_inputs() {
    // exp(1000) overflows f64; the max-shift form must stay finite.
    let t = CausalTensor::<f64>::new(vec![1000.0, 1001.0], vec![2, 1]).unwrap();
    let lse = t.logsumexp();
    assert!(lse.is_finite());
    // log(e^1000 + e^1001) = 1001 + log(1 + e^-1)
    let expected = 1001.0 + (1.0 + (-1.0_f64).exp()).ln();
    assert!((lse - expected).abs() < 1e-9);
}

#[test]
fn logsumexp_single_element_is_that_element() {
    let t = CausalTensor::<f64>::new(vec![42.0], vec![1, 1]).unwrap();
    assert!((t.logsumexp() - 42.0).abs() < EPS);
}

#[test]
fn logsumexp_empty_is_negative_infinity() {
    let t = CausalTensor::<f64>::new(vec![], vec![0, 1]).unwrap();
    let lse = t.logsumexp();
    assert!(lse.is_infinite() && lse < 0.0);
}

#[test]
fn logsumexp_non_finite_max_returns_max() {
    let t = CausalTensor::<f64>::new(vec![1.0, f64::INFINITY, 2.0], vec![3, 1]).unwrap();
    assert_eq!(t.logsumexp(), f64::INFINITY);
}

// --- gaussian_log_density ---

#[test]
fn gaussian_log_density_matches_closed_form() {
    // Standard normal evaluated at x = 0: −½·log(2π).
    let t = CausalTensor::<f64>::new(vec![0.0], vec![1, 1]).unwrap();
    let dens = t.gaussian_log_density(0.0, 1.0).unwrap();
    let expected = -0.5 * (2.0 * PI).ln();
    assert!((dens.as_slice()[0] - expected).abs() < EPS);
}

#[test]
fn gaussian_log_density_is_elementwise() {
    let t = CausalTensor::<f64>::new(vec![0.0, 1.0, -1.0], vec![3, 1]).unwrap();
    let dens = t.gaussian_log_density(0.0, 1.0).unwrap();
    assert_eq!(dens.shape(), &[3, 1]);
    for (x, lp) in t.as_slice().iter().zip(dens.as_slice().iter()) {
        let expected = -0.5 * ((2.0 * PI).ln() + x * x);
        assert!((lp - expected).abs() < EPS);
    }
}

#[test]
fn gaussian_log_density_distinguishes_the_variance_from_the_standard_deviation() {
    // At `variance = 1` the variance and the standard deviation are the same number, so the
    // fixture takes σ² = 4.
    //
    // At x = μ the density is −½·log(2πσ²). With σ² = 4 that is −½·(log 2π + log 4) ≈ −1.612;
    // passing σ = 2 instead would give −½·(log 2π + log 2) ≈ −1.266.
    let t = CausalTensor::<f64>::new(vec![3.0], vec![1, 1]).unwrap();
    let dens = t.gaussian_log_density(3.0, 4.0).unwrap();
    let expected = -0.5 * (2.0 * PI * 4.0).ln();
    assert!(
        (dens.as_slice()[0] - expected).abs() < EPS,
        "got {}, expected {expected}",
        dens.as_slice()[0]
    );

    // And away from the mean, where the quadratic term also divides by the variance:
    // −½·(log(2π·4) + 2²/4) = −1.6121 − 0.5.
    let t = CausalTensor::<f64>::new(vec![5.0], vec![1, 1]).unwrap();
    let dens = t.gaussian_log_density(3.0, 4.0).unwrap();
    let expected = -0.5 * ((2.0 * PI * 4.0).ln() + 4.0 / 4.0);
    assert!(
        (dens.as_slice()[0] - expected).abs() < EPS,
        "got {}, expected {expected}",
        dens.as_slice()[0]
    );
}

#[test]
fn gaussian_log_density_floors_a_non_positive_variance() {
    // The floor is 1e-12, so the density at distance 0.5 is
    // −½·log(2π·1e-12) − 0.125·1e12 = −124999999987.10343049 (50-digit evaluation).
    let t = CausalTensor::<f64>::new(vec![0.5, 0.0], vec![2]).unwrap();
    for variance in [0.0, -0.0, -3.0, f64::NEG_INFINITY] {
        let dens = t.gaussian_log_density(0.0, variance).unwrap();
        assert_close(dens.as_slice()[0], -124999999987.10342, 4.0);
        assert_close(dens.as_slice()[1], 12.896572024759595, 4.0);
    }
}

#[test]
fn gaussian_log_density_uses_a_positive_variance_as_given() {
    // A positive variance below the floor is not raised to it. At the mean the density is
    // −½·log(2π·1e-20) = −½·log(2π) + 10·log(10).
    let t = CausalTensor::<f64>::new(vec![2.0], vec![1]).unwrap();
    let dens = t.gaussian_log_density(2.0, 1e-20).unwrap();
    let want = -0.9189385332046728 + 10.0 * std::f64::consts::LN_10;
    assert_close(dens.as_slice()[0], want, 8.0);
}

#[test]
fn gaussian_log_density_refuses_non_finite_input() {
    let t = CausalTensor::<f64>::new(vec![0.5], vec![1]).unwrap();
    for (mean, variance) in [
        (0.0, f64::NAN),
        (0.0, f64::INFINITY),
        (f64::NAN, 1.0),
        (f64::INFINITY, 1.0),
    ] {
        let err = t
            .gaussian_log_density(mean, variance)
            .expect_err("a non-finite parameter must be refused");
        assert!(matches!(err, CausalTensorError::InvalidParameter(_)));
    }
    let nan = CausalTensor::<f64>::new(vec![0.5, f64::NAN], vec![2]).unwrap();
    assert!(matches!(
        nan.gaussian_log_density(0.0, 1.0),
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

#[test]
fn gaussian_log_density_matches_the_normal_table() {
    // Ordinates of the standard normal density, Abramowitz & Stegun, Table 26.1.
    let t = CausalTensor::<f64>::new(vec![0.0, 0.5, 1.0, 2.0, 3.0], vec![5]).unwrap();
    let table = [
        0.398942280401433,
        0.352065326764300,
        0.241970724519143,
        0.053990966513188,
        0.004431848411938,
    ];
    let dens = t.gaussian_log_density(0.0, 1.0).unwrap();
    for (lp, z) in dens.as_slice().iter().zip(table) {
        // The table holds fifteen decimals.
        assert!((lp.exp() - z).abs() < 1e-15, "got {}, want {z}", lp.exp());
    }
}

#[test]
fn gaussian_log_density_matches_high_precision_references() {
    // −½·(log(2πσ²) + (x − μ)²/σ²) evaluated with 60 digits at the exact binary inputs: ordinary
    // points, the far tail where the density underflows, and squares outside the exponent range.
    for (x, mean, variance, want) in [
        (1.0, -2.0, 0.25, -18.225791352644727),
        (-3.0, 1.5, 7.0, -3.338322179160901),
        (100_000_001.0, 1e8, 4.0, -1.737085713764618),
        (40.0, 0.0, 1.0, -800.9189385332047),
        (1e200, 0.0, 1e300, -4.999999999999999e99),
        (3e-200, 1e-200, 1e-300, 344.4688254159022),
        (2.0, -1.0, 1e308, -355.5170428542877),
    ] {
        let t = CausalTensor::<f64>::new(vec![x], vec![1, 1]).unwrap();
        let dens = t.gaussian_log_density(mean, variance).unwrap();
        assert_close(dens.as_slice()[0], want, 8.0);
    }
}

#[test]
fn gaussian_log_density_reads_a_permuted_tensor_by_index() {
    // [[1, 2, 3], [4, 5, 6]] transposed is [[1, 4], [2, 5], [3, 6]].
    let view = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    let direct = CausalTensor::<f64>::new(vec![1.0, 4.0, 2.0, 5.0, 3.0, 6.0], vec![3, 2]).unwrap();
    assert_eq!(
        view.gaussian_log_density(0.5, 2.0).unwrap(),
        direct.gaussian_log_density(0.5, 2.0).unwrap()
    );
}

#[test]
fn gaussian_log_density_empty_tensor_is_empty() {
    let t = CausalTensor::<f64>::new(vec![], vec![0, 1]).unwrap();
    let dens = t.gaussian_log_density(0.0, 1.0).unwrap();
    assert_eq!(dens.shape(), &[0, 1]);
}

// --- conditional_variance ---

#[test]
fn conditional_variance_empty_parents_is_marginal() {
    // Diagonal entry is the marginal variance.
    let cov = CausalTensor::<f64>::new(vec![2.0, 0.5, 0.5, 3.0], vec![2, 2]).unwrap();
    let cv = cov.conditional_variance(1, &[], 0.0).unwrap();
    assert!((cv - 3.0).abs() < EPS);
}

#[test]
fn conditional_variance_single_parent_closed_form() {
    // Σ = [[2,1],[1,1]]; Var(y|p) = σ_yy − σ_yp²/σ_pp = 2 − 1 = 1.
    let cov = CausalTensor::<f64>::new(vec![2.0, 1.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let cv = cov.conditional_variance(0, &[1], 0.0).unwrap();
    assert!((cv - 1.0).abs() < EPS);
}

#[test]
fn conditional_variance_two_parent_identity_block() {
    // Σ_PP = I₂, Σ_yP = [a, b] → Var(y|P) = σ_yy − (a² + b²).
    // Variables: y=0, p1=1, p2=2. σ_yy=5, σ_y1=1, σ_y2=2, parents uncorrelated unit variance.
    let cov = CausalTensor::<f64>::new(
        vec![
            5.0, 1.0, 2.0, // y row
            1.0, 1.0, 0.0, // p1 row
            2.0, 0.0, 1.0, // p2 row
        ],
        vec![3, 3],
    )
    .unwrap();
    let cv = cov.conditional_variance(0, &[1, 2], 0.0).unwrap();
    // 5 − (1² + 2²) = 0
    assert!((cv - 0.0).abs() < 1e-10);
}

#[test]
fn conditional_variance_three_parent_identity_block() {
    // Σ_PP = I₃, Σ_yP = [a, b, c] → Var(y|P) = σ_yy − (a² + b² + c²).
    // Three parents force the Cholesky factorization to accumulate the
    // below-diagonal inner sum (the L[i,p]·L[j,p] term for p < j).
    // y=0, p1=1, p2=2, p3=3. σ_yy=14, σ_yP=[1,2,3], parents = unit identity block.
    let cov = CausalTensor::<f64>::new(
        vec![
            14.0, 1.0, 2.0, 3.0, // y row
            1.0, 1.0, 0.0, 0.0, // p1 row
            2.0, 0.0, 1.0, 0.0, // p2 row
            3.0, 0.0, 0.0, 1.0, // p3 row
        ],
        vec![4, 4],
    )
    .unwrap();
    let cv = cov.conditional_variance(0, &[1, 2, 3], 0.0).unwrap();
    // 14 − (1² + 2² + 3²) = 14 − 14 = 0
    assert!(cv.abs() < 1e-10);
}

#[test]
fn conditional_variance_three_parent_correlated_block() {
    // A non-diagonal 3-parent block keeps the Cholesky below-diagonal terms
    // non-trivial. Σ_PP = [[2,1,0],[1,2,1],[0,1,2]], Σ_yP = [1,1,1], σ_yy = 3.
    // Solve (Σ_PP) z = Σ_yP, then reduction = Σ_yP · z; cv = σ_yy − reduction.
    // For this block, z = [0.5, 0, 0.5] and reduction = 1.0 → cv = 2.0.
    let cov = CausalTensor::<f64>::new(
        vec![
            3.0, 1.0, 1.0, 1.0, // y
            1.0, 2.0, 1.0, 0.0, // p1
            1.0, 1.0, 2.0, 1.0, // p2
            1.0, 0.0, 1.0, 2.0, // p3
        ],
        vec![4, 4],
    )
    .unwrap();
    let cv = cov.conditional_variance(0, &[1, 2, 3], 0.0).unwrap();
    assert!(cv.is_finite());
    assert!((cv - 2.0).abs() < 1e-9, "expected 2.0, got {cv}");
}

#[test]
fn conditional_variance_of_a_singular_block_follows_the_ridge() {
    // Σ_PP = [[1,1],[1,1]] is singular and Σ_yP = [1, 1]. For λ > 0 the solve gives
    // z = [1, 1]/(2 + λ), so the variance is 2 − 2/(2 + λ).
    let cov = CausalTensor::<f64>::new(
        vec![
            2.0, 1.0, 1.0, //
            1.0, 1.0, 1.0, //
            1.0, 1.0, 1.0, //
        ],
        vec![3, 3],
    )
    .unwrap();
    for ridge in [2.0, 0.5, 1e-6] {
        let cv = cov.conditional_variance(0, &[1, 2], ridge).unwrap();
        // The condition number of the block is (2 + λ)/λ.
        let want = 2.0 - 2.0 / (2.0 + ridge);
        assert_close(cv, want, 16.0 * (2.0 + ridge) / ridge);
    }
    let err = cov
        .conditional_variance(0, &[1, 2], 0.0)
        .expect_err("collinear parents have no solution without a ridge");
    assert!(matches!(err, CausalTensorError::InvalidParameter(_)));
}

#[test]
fn conditional_variance_is_the_residual_variance_of_the_quartet_regression() {
    // Regressing y1 on x leaves Var(y1) − Cov(x, y1)²/Var(x); Anscombe's table prints the
    // residual sum of squares as 13.75 to 13.76, here divided by n − 1 = 10.
    let cov = anscombe().sample_covariance().unwrap();
    let y1 = cov.conditional_variance(1, &[0], 0.0).unwrap();
    let var_y1 = *cov.get(&[1, 1]).unwrap();
    assert_close(y1, var_y1 - 5.501 * 5.501 / 11.0, 64.0);
    assert!(
        (y1 * 10.0 - 13.76).abs() < 0.01,
        "residual SS {}",
        y1 * 10.0
    );

    // The parents are a set, and a second parent cannot raise the residual variance.
    let both = cov.conditional_variance(1, &[0, 2], 0.0).unwrap();
    let swapped = cov.conditional_variance(1, &[2, 0], 0.0).unwrap();
    assert_close(both, swapped, 64.0);
    assert!(both > 0.0 && both < y1);
}

#[test]
fn conditional_variance_refuses_a_target_or_repeat_among_the_parents() {
    let cov = CausalTensor::<f64>::new(vec![2.0, 1.0, 1.0, 1.0], vec![2, 2]).unwrap();
    for parents in [&[0][..], &[1, 1][..]] {
        assert_eq!(
            cov.conditional_variance(0, parents, 1.0),
            Err(CausalTensorError::DimensionMismatch)
        );
    }
}

#[test]
fn conditional_variance_refuses_the_first_index_past_the_end() {
    let cov = CausalTensor::<f64>::new(vec![2.0, 1.0, 1.0, 1.0], vec![2, 2]).unwrap();
    assert_eq!(
        cov.conditional_variance(2, &[1], 0.0),
        Err(CausalTensorError::IndexOutOfBounds)
    );
    assert_eq!(
        cov.conditional_variance(0, &[2], 0.0),
        Err(CausalTensorError::IndexOutOfBounds)
    );
}

#[test]
fn conditional_variance_rejects_non_square_matrix() {
    let cov = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();
    let err = cov
        .conditional_variance(0, &[1], 0.0)
        .expect_err("non-square covariance must be rejected");
    assert!(matches!(err, CausalTensorError::DimensionMismatch));
}

#[test]
fn conditional_variance_rejects_non_2d_matrix() {
    let cov = CausalTensor::<f64>::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let err = cov
        .conditional_variance(0, &[1], 0.0)
        .expect_err("1-D covariance must be rejected");
    assert!(matches!(err, CausalTensorError::DimensionMismatch));
}

#[test]
fn conditional_variance_rejects_out_of_range_target() {
    let cov = CausalTensor::<f64>::new(vec![2.0, 1.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let err = cov
        .conditional_variance(5, &[1], 0.0)
        .expect_err("out-of-range target must be rejected");
    assert!(matches!(err, CausalTensorError::IndexOutOfBounds));
}

#[test]
fn conditional_variance_rejects_out_of_range_parent() {
    let cov = CausalTensor::<f64>::new(vec![2.0, 1.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let err = cov
        .conditional_variance(0, &[7], 0.0)
        .expect_err("out-of-range parent must be rejected");
    assert!(matches!(err, CausalTensorError::IndexOutOfBounds));
}
