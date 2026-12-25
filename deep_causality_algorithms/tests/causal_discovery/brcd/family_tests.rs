/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::brcd_error::{BrcdError, BrcdErrorEnum};
use deep_causality_algorithms::brcd::brcd_gaussian::{
    GaussianFamilyConfig, RIDGE_DEFAULT, Transform, gaussian_family_logdensity,
    gaussian_single_expert_logdensity,
};

const LN_4PI: f64 = 2.531_024_246_969_291;

fn cfg() -> GaussianFamilyConfig<f64> {
    GaussianFamilyConfig::default()
}

#[test]
fn f_absent_equals_the_single_expert() {
    // With no F, the family reduces to the stage-3 single expert.
    let node = vec![1.0, 2.0, 4.0, 3.0];
    let parents = vec![vec![0.5], vec![1.0], vec![2.0], vec![1.5]];
    let family = gaussian_family_logdensity(&node, &parents, None, false, &cfg()).unwrap();
    let single =
        gaussian_single_expert_logdensity(&node, &parents, Transform::None, RIDGE_DEFAULT).unwrap();
    for (a, b) in family.iter().zip(single.iter()) {
        assert!((a - b).abs() < 1e-12);
    }
}

#[test]
fn f_in_parents_scores_each_row_in_its_regime() {
    // F is the only parent. Regime 0 rows = {1,3} (mean 2, var 2); regime 1 rows
    // = {11,13} (mean 12, var 2). Each row is scored within its own regime, so
    // every residual is ±1 and every density is logpdf(·; μ, 2) = -½(ln4π + ½).
    let node = vec![1.0, 3.0, 11.0, 13.0];
    let f = [false, false, true, true];
    let out = gaussian_family_logdensity(&node, &[], Some(&f), true, &cfg()).unwrap();
    let expect = -0.5 * (LN_4PI + 0.5);
    for v in out {
        assert!((v - expect).abs() < 1e-6, "{v} vs {expect}");
    }
}

#[test]
fn f_in_parents_with_a_continuous_parent_fits_each_regime() {
    // Regime 0: y = 2 + 3x + e, regime 1: y = 20 − x + 2e, with e = (1, −1, −1, 1) orthogonal to 1
    // and to x: σ² = 4/2 = 2 and 16/2 = 8, and every squared residual is half its variance.
    let node = [3.0, 4.0, 7.0, 12.0, 22.0, 17.0, 16.0, 19.0];
    let parents: Vec<Vec<f64>> = [0.0, 1.0, 2.0, 3.0, 0.0, 1.0, 2.0, 3.0]
        .iter()
        .map(|&x| vec![x])
        .collect();
    let f = [false, false, false, false, true, true, true, true];
    let config = GaussianFamilyConfig {
        ridge: 0.0,
        ..cfg()
    };
    let out = gaussian_family_logdensity(&node, &parents, Some(&f), true, &config).unwrap();
    for (i, v) in out.iter().enumerate() {
        let var: f64 = if f[i] { 8.0 } else { 2.0 };
        let expect = -0.5 * ((2.0 * std::f64::consts::PI * var).ln() + 0.5);
        assert!((v - expect).abs() < 1e-9, "row {i}: {v} vs {expect}");
    }
}

#[test]
fn mixture_with_all_anomalous_collapses_to_the_present_expert() {
    // F not a parent, but every row is F=1: expert-0 is empty, the gate predicts
    // ≈1, so the mixture ≈ the single expert fit on all rows (F-absent path).
    let node = vec![1.0, 2.0, 4.0, 3.0, 5.0];
    let parents = vec![vec![0.5], vec![1.0], vec![2.0], vec![1.5], vec![2.5]];
    let f = [true, true, true, true, true];
    let mixture = gaussian_family_logdensity(&node, &parents, Some(&f), false, &cfg()).unwrap();
    let absent = gaussian_family_logdensity(&node, &parents, None, false, &cfg()).unwrap();
    for (a, b) in mixture.iter().zip(absent.iter()) {
        assert!((a - b).abs() < 1e-5, "{a} vs {b}");
    }
}

#[test]
fn transform_parents_fits_the_line_on_the_transformed_scale() {
    // ln y = 2 + 3 ln x + e with e = (1, −1, −1, 1) orthogonal to 1 and to ln x = (0, 1, 2, 3), so
    // σ² = 2 and each density is that of a unit residual, less the Jacobian ln y.
    let ln_y = [3.0_f64, 4.0, 7.0, 12.0];
    let node: Vec<f64> = ln_y.iter().map(|z| z.exp()).collect();
    let parents: Vec<Vec<f64>> = (0..4).map(|i| vec![f64::from(i).exp()]).collect();
    let config = GaussianFamilyConfig {
        transform: Transform::Log,
        transform_parents: true,
        ridge: 0.0,
        ..cfg()
    };
    let out = gaussian_family_logdensity(&node, &parents, None, false, &config).unwrap();
    for i in 0..4 {
        let expect = -0.5 * (LN_4PI + 0.5) - ln_y[i];
        assert!(
            (out[i] - expect).abs() < 1e-9,
            "row {i}: {} vs {expect}",
            out[i]
        );
    }

    let untransformed = GaussianFamilyConfig {
        transform_parents: false,
        ..config
    };
    let other = gaussian_family_logdensity(&node, &parents, None, false, &untransformed).unwrap();
    assert!((out[0] - other[0]).abs() > 1e-3, "{out:?} vs {other:?}");
}

#[test]
fn family_rejects_bad_shapes() {
    assert_eq!(
        gaussian_family_logdensity::<f64>(&[], &[], None, false, &cfg()).err(),
        Some(BrcdError(BrcdErrorEnum::EmptyData))
    );
    // F length mismatch.
    let f = [true];
    assert_eq!(
        gaussian_family_logdensity(&[1.0, 2.0], &[], Some(&f), false, &cfg()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn family_rejects_parent_count_mismatch() {
    // parents present but `parents.len() != n` → DimensionMismatch (the parent
    // shape guard inside `gaussian_family_logdensity`).
    let node = vec![1.0, 2.0, 3.0];
    let parents = vec![vec![0.5]]; // one row, three node values
    assert_eq!(
        gaussian_family_logdensity(&node, &parents, None, false, &cfg()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn family_rejects_ragged_parent_rows() {
    // parents.len() == n but a row is the wrong width → DimensionMismatch.
    let node = vec![1.0, 2.0];
    let parents = vec![vec![0.5, 0.5], vec![1.0]];
    assert_eq!(
        gaussian_family_logdensity(&node, &parents, None, false, &cfg()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn f_in_parents_skips_an_empty_regime() {
    // F is the only parent and every row is regime 1: the regime-0 index set is
    // empty, so its per-regime fit is skipped (`continue`) and every row is
    // scored within regime 1.
    let node = vec![10.0, 11.0, 12.0, 13.0];
    let f = [true, true, true, true];
    let out = gaussian_family_logdensity(&node, &[], Some(&f), true, &cfg()).unwrap();
    assert_eq!(out.len(), node.len());
    // Mean 11.5, variance 5/3.
    let var: f64 = 5.0 / 3.0;
    for (y, v) in node.iter().zip(&out) {
        let expect = -0.5 * ((2.0 * std::f64::consts::PI * var).ln() + (y - 11.5).powi(2) / var);
        assert!((v - expect).abs() < 1e-9, "{v} vs {expect}");
    }
}

#[test]
fn f_in_parents_single_row_regime_uses_unit_variance() {
    // Regime 0 has a single row (variance with <2 values falls back to 1.0); the
    // node has no continuous parents, so the constant-mean expert is used.
    let node = vec![5.0, 0.0, 1.0, 2.0];
    let f = [false, true, true, true];
    let out = gaussian_family_logdensity(&node, &[], Some(&f), true, &cfg()).unwrap();
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(|v| v.is_finite()), "{out:?}");
    // The lone regime-0 row (index 0) sits exactly at its own mean (residual 0),
    // scored with the unit-variance fallback: logpdf(0; 0, 1) = -0.5 ln(2π).
    let expect = -0.5 * (2.0 * std::f64::consts::PI).ln();
    assert!((out[0] - expect).abs() < 1e-9, "{} vs {expect}", out[0]);
}

#[test]
fn f_in_parents_constant_regime_hits_the_variance_floor() {
    // Regime 1's node values are all identical → its sample variance is 0, so the
    // density variance falls back to the 1e-12 floor (the `density_variance` else
    // branch). The constant rows have residual 0 under their own mean → a large
    // finite log-density (≈ -0.5 ln(2π·1e-12)).
    let node = vec![1.0, 3.0, 7.0, 7.0, 7.0];
    let f = [false, false, true, true, true];
    let out = gaussian_family_logdensity(&node, &[], Some(&f), true, &cfg()).unwrap();
    assert!(out.iter().all(|v| v.is_finite()), "{out:?}");
    let expect = -0.5 * (2.0 * std::f64::consts::PI * 1e-12).ln();
    assert!((out[2] - expect).abs() < 1e-9, "{} vs {expect}", out[2]);
}

#[test]
fn f_absent_with_all_nonfinite_parents_falls_back_to_const_expert() {
    // F absent, parents present but every parent row is non-finite: the streaming
    // ridge fit sees no finite row and returns None, so `fit_expert` falls back to
    // the constant sample-mean expert. The result equals a parentless single
    // expert over the node.
    let node = vec![1.0, 2.0, 4.0, 3.0];
    let parents = vec![
        vec![f64::NAN],
        vec![f64::INFINITY],
        vec![f64::NAN],
        vec![f64::NEG_INFINITY],
    ];
    let out = gaussian_family_logdensity(&node, &parents, None, false, &cfg()).unwrap();
    let no_parents = gaussian_family_logdensity(&node, &[], None, false, &cfg()).unwrap();
    for (a, b) in out.iter().zip(no_parents.iter()) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }
}

#[test]
fn f_in_parents_too_few_finite_rows_uses_the_guarded_fallback() {
    // F is a parent with a continuous parent (p = 1, so the guard is n ≤ p+1 = 2).
    // Regime 1 has exactly two finite rows → too few for the ridge design, so
    // `fit_expert_guarded` falls back to the regime's sample mean/variance instead
    // of a ridge fit. Regime 0 has enough rows to fit normally.
    let node = vec![0.0, 1.0, 2.0, 3.0, 20.0, 21.0];
    let parents = vec![
        vec![0.0],
        vec![1.0],
        vec![2.0],
        vec![3.0],
        vec![0.0],
        vec![1.0],
    ];
    let f = [false, false, false, false, true, true];
    let out = gaussian_family_logdensity(&node, &parents, Some(&f), true, &cfg()).unwrap();
    // Regime 1 holds 20 and 21: mean 20.5, variance 1/2, squared standard score 1/2.
    let expect = -0.5 * (std::f64::consts::PI.ln() + 0.5);
    for v in &out[4..] {
        assert!((v - expect).abs() < 1e-9, "{v} vs {expect}");
    }
}

#[test]
fn mixture_with_nonfinite_parent_falls_back_to_the_prior_gate() {
    // F is not a parent (mixture branch) and a parent feature is non-finite, so the
    // logistic-gate Newton fit diverges to a non-finite parameter (SingularSystem).
    // `gate_probabilities` then falls back to the empirical base rate, and the
    // mixture is still produced for the finite rows.
    let node = vec![0.0, 1.0, 2.0, 8.0, 9.0, 10.0];
    let parents = vec![
        vec![0.0],
        vec![1.0],
        vec![f64::NAN],
        vec![0.0],
        vec![1.0],
        vec![2.0],
    ];
    let f = [false, false, false, true, true, true];
    let config = GaussianFamilyConfig {
        ridge: 0.0,
        ..cfg()
    };
    let out = gaussian_family_logdensity(&node, &parents, Some(&f), false, &config).unwrap();
    // Without a penalty both experts interpolate their finite rows, y = x and y = 8 + x, so their
    // variance is the 1e-12 floor and the other expert contributes nothing. The gate is 3/6.
    let expect = 0.5_f64.ln() - 0.5 * (2.0 * std::f64::consts::PI * 1e-12).ln();
    for i in [0, 1, 3, 4, 5] {
        assert!(
            (out[i] - expect).abs() < 1e-3,
            "row {i}: {} vs {expect}",
            out[i]
        );
    }
    assert!(!out[2].is_finite(), "{out:?}");
}

/// A fit beyond the range of the scalar is an error in every branch. One without a unique solution
/// is scored with the constant mean of its regime, as if the node had no parents.
#[test]
fn an_overflowing_fit_is_an_error_and_a_singular_one_uses_the_constant_mean() {
    let node = [1.0, 2.0, 4.0, 3.0, 5.0, 9.0, 7.0, 8.0];
    let f = [false, false, false, false, true, true, true, true];
    let huge: Vec<Vec<f64>> = (1..=8).map(|i| vec![f64::from(i) * 1e200]).collect();
    // Equal columns have no unique solution without a penalty.
    let equal: Vec<Vec<f64>> = (1..=8).map(|i| vec![f64::from(i); 2]).collect();
    let no_ridge = GaussianFamilyConfig {
        ridge: 0.0,
        ..cfg()
    };
    for (f, f_is_parent) in [(None, false), (Some(&f[..]), true), (Some(&f[..]), false)] {
        assert_eq!(
            gaussian_family_logdensity(&node, &huge, f, f_is_parent, &cfg()).err(),
            Some(BrcdError(BrcdErrorEnum::Overflow))
        );
        let singular = gaussian_family_logdensity(&node, &equal, f, f_is_parent, &no_ridge);
        assert!(
            singular
                .as_ref()
                .is_ok_and(|v| v.iter().all(|d| d.is_finite())),
            "{singular:?}"
        );
        if f.is_none() || f_is_parent {
            let no_parents = gaussian_family_logdensity(&node, &[], f, f_is_parent, &no_ridge);
            assert_eq!(singular, no_parents);
        }
    }
}
