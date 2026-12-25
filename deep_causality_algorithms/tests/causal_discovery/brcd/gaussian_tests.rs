/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::brcd_error::{BrcdError, BrcdErrorEnum};
use deep_causality_algorithms::brcd::brcd_gate::{GateConfig, fit_logistic_gate};
use deep_causality_algorithms::brcd::brcd_gaussian::{
    GaussianFamilyConfig, RIDGE_DEFAULT, Transform, effective_transform, fit_ridge,
    gaussian_family_logdensity, gaussian_single_expert_logdensity, transform_and_jacobian,
};

const LN_2PI: f64 = 1.837_877_066_409_345_6;

fn ridge() -> f64 {
    RIDGE_DEFAULT
}

// --- fit_ridge --------------------------------------------------------------

#[test]
fn fit_ridge_recovers_a_clean_line() {
    // y = 2 + 3x exactly; with λ = 1e-4 the fit is ~[2, 3] and σ² is floored.
    let x = vec![
        vec![1.0, 0.0],
        vec![1.0, 1.0],
        vec![1.0, 2.0],
        vec![1.0, 3.0],
    ];
    let y = vec![2.0, 5.0, 8.0, 11.0];
    let fit = fit_ridge(&x, &y, ridge()).unwrap();
    assert!(
        (fit.beta[0] - 2.0).abs() < 1e-2,
        "intercept {}",
        fit.beta[0]
    );
    assert!((fit.beta[1] - 3.0).abs() < 1e-2, "slope {}", fit.beta[1]);
    assert!(fit.sigma2 > 0.0 && fit.sigma2 < 1e-4);
    // predict matches the line.
    assert!((fit.predict(&[1.0, 4.0]) - 14.0).abs() < 1e-1);
}

#[test]
fn ridge_predict_truncates_a_wrong_width_design_row_rather_than_refusing() {
    // The contract `RidgeFit::predict` has always had, previously only implied by a `zip` and now
    // stated on the function and pinned here (`unified-math-next` task 6.7). It is not a good
    // contract — a short row silently predicts from a smaller model — but `predict` returns `T`
    // and cannot report a refusal, so the alternative is a breaking signature change. Pinning it
    // means a later widening to `Result` has to change this test, which is where the decision
    // belongs.
    //
    // The fitted line is y = 2 + 3x, so beta ≈ (2, 3).
    let x = vec![
        vec![1.0_f64, 0.0],
        vec![1.0, 1.0],
        vec![1.0, 2.0],
        vec![1.0, 3.0],
    ];
    let y = vec![2.0, 5.0, 8.0, 11.0];
    let fit = fit_ridge(&x, &y, ridge()).unwrap();

    // A row carrying only the intercept column: the slope term is dropped and the answer is the
    // intercept, not an error.
    assert!(
        (fit.predict(&[1.0]) - 2.0).abs() < 1e-2,
        "{}",
        fit.predict(&[1.0])
    );

    // A row one column too wide: the extra feature is dropped, so the answer is unchanged from the
    // correctly-shaped row.
    let correct = fit.predict(&[1.0, 4.0]);
    let too_wide = fit.predict(&[1.0, 4.0, 1e9]);
    assert_eq!(correct, too_wide);
}

#[test]
fn fit_ridge_variance_is_floored_on_a_perfect_fit() {
    // Two points, two params, no ridge → exact fit, zero residual → σ² hits the
    // 1e-12 floor. (With λ > 0 the shrunk β leaves a small non-zero residual, so
    // the floor is exercised here with λ = 0 on a consistent system.)
    let x = vec![vec![1.0_f64, 0.0], vec![1.0, 1.0]];
    let y = vec![1.0_f64, 2.0];
    let fit = fit_ridge(&x, &y, 0.0).unwrap();
    assert!((fit.sigma2 - 1e-12).abs() < 1e-15);
}

#[test]
fn fit_ridge_rejects_bad_shapes() {
    assert_eq!(
        fit_ridge::<f64>(&[], &[], ridge()).err(),
        Some(BrcdError(BrcdErrorEnum::EmptyData))
    );
    assert_eq!(
        fit_ridge(&[vec![1.0, 0.0]], &[1.0, 2.0], ridge()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
    assert_eq!(
        fit_ridge(&[vec![1.0, 0.0], vec![1.0]], &[1.0, 2.0], ridge()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

/// `1e200²` is infinite, and a duplicated column has no unique solution without a penalty.
#[test]
fn fit_ridge_separates_an_overflow_from_a_singular_design() {
    assert_eq!(
        fit_ridge(&[vec![1.0, 1e200], vec![1.0, 1.0]], &[1.0, 2.0], ridge()).err(),
        Some(BrcdError(BrcdErrorEnum::Overflow))
    );
    assert_eq!(
        fit_ridge(&[vec![1.0, 1.0], vec![2.0, 2.0]], &[1.0, 2.0], 0.0).err(),
        Some(BrcdError(BrcdErrorEnum::SingularSystem))
    );
}

// --- transforms -------------------------------------------------------------

#[test]
fn transform_none_is_identity() {
    let (z, j) = transform_and_jacobian(3.5_f64, Transform::None).unwrap();
    assert_eq!(z, 3.5);
    assert_eq!(j, 0.0);
}

#[test]
fn transform_log_and_log1p_jacobians() {
    let (z, j) = transform_and_jacobian(2.0_f64, Transform::Log).unwrap();
    assert!((z - 2.0_f64.ln()).abs() < 1e-12);
    assert!((j + 2.0_f64.ln()).abs() < 1e-12); // log|dz/dx| = -ln x

    let (z1, j1) = transform_and_jacobian(1.0_f64, Transform::Log1p).unwrap();
    assert!((z1 - 2.0_f64.ln()).abs() < 1e-12); // ln(1+1) = ln 2
    assert!((j1 + 2.0_f64.ln()).abs() < 1e-12);
}

#[test]
fn transform_domain_and_unsupported_errors() {
    assert_eq!(
        transform_and_jacobian(0.0_f64, Transform::Log).err(),
        Some(BrcdError(BrcdErrorEnum::InvalidTransformDomain))
    );
    assert_eq!(
        transform_and_jacobian(-2.0_f64, Transform::Log1p).err(),
        Some(BrcdError(BrcdErrorEnum::InvalidTransformDomain))
    );
    assert_eq!(
        transform_and_jacobian(1.0_f64, Transform::Yeojohnson).err(),
        Some(BrcdError(BrcdErrorEnum::YeojohnsonUnsupported))
    );
}

#[test]
fn effective_transform_downgrade_ladder() {
    // log stays log when all values are positive.
    assert_eq!(
        effective_transform(&[1.0_f64, 2.0, 3.0], Transform::Log),
        Transform::Log
    );
    // log → log1p when a zero (or negative ≥ -1) is present.
    assert_eq!(
        effective_transform(&[0.0_f64, 2.0], Transform::Log),
        Transform::Log1p
    );
    // log → yeojohnson when a value < -1 is present.
    assert_eq!(
        effective_transform(&[-2.0_f64, 2.0], Transform::Log),
        Transform::Yeojohnson
    );
    // log1p → yeojohnson on values < -1, else stays.
    assert_eq!(
        effective_transform(&[-2.0_f64], Transform::Log1p),
        Transform::Yeojohnson
    );
    assert_eq!(
        effective_transform(&[-0.5_f64, 3.0], Transform::Log1p),
        Transform::Log1p
    );
    // none is unchanged.
    assert_eq!(
        effective_transform(&[-5.0_f64], Transform::None),
        Transform::None
    );
}

// --- single-expert log-density ---------------------------------------------

#[test]
fn parentless_density_matches_closed_form() {
    // y = [1, 2, 3]: mean 2, variance (ddof=1) = 1, transform none.
    let y = vec![1.0, 2.0, 3.0];
    let out = gaussian_single_expert_logdensity(&y, &[], Transform::None, ridge()).unwrap();

    // logpdf(z; μ=2, σ²=1) = -0.5(ln(2π) + (z-2)²).
    let expect = |z: f64| -0.5 * (LN_2PI + (z - 2.0).powi(2));
    assert!((out[0] - expect(1.0)).abs() < 1e-9);
    assert!((out[1] - expect(2.0)).abs() < 1e-9);
    assert!((out[2] - expect(3.0)).abs() < 1e-9);
}

#[test]
fn parented_density_matches_the_least_squares_closed_form() {
    // y = 2 + 3x + e with e = (1, −1, −1, 1), which is orthogonal to 1 and to x. Least squares
    // therefore returns 2 + 3x, and σ² = Σe² / (4 − 2) = 2. Every squared residual is 1.
    let y = [3.0, 4.0, 7.0, 12.0];
    let parents = vec![vec![0.0], vec![1.0], vec![2.0], vec![3.0]];
    let out = gaussian_single_expert_logdensity(&y, &parents, Transform::None, 0.0).unwrap();
    let expect = -0.5 * (LN_2PI + 2.0_f64.ln() + 0.5);
    for (i, v) in out.iter().enumerate() {
        assert!((v - expect).abs() < 1e-9, "row {i}: {v} vs {expect}");
    }
}

#[test]
fn log_transform_applies_the_jacobian() {
    // Parentless with a log transform: out_i = logpdf(ln y_i; mean, var) - ln y_i.
    let y = vec![1.0, 2.0, 4.0];
    let out = gaussian_single_expert_logdensity(&y, &[], Transform::Log, ridge()).unwrap();
    let z: Vec<f64> = y.iter().map(|v| v.ln()).collect();
    let mean = z.iter().sum::<f64>() / 3.0;
    let var = z.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 2.0;
    for i in 0..3 {
        let expect = -0.5 * ((2.0 * std::f64::consts::PI * var).ln() + (z[i] - mean).powi(2) / var)
            - y[i].ln();
        assert!(
            (out[i] - expect).abs() < 1e-9,
            "row {i}: {} vs {expect}",
            out[i]
        );
    }
}

#[test]
fn a_zero_value_downgrades_log_to_log1p() {
    // z = ln(1 + y) = (0, ln 2, 2 ln 2): mean ln 2, variance ln²2, squared standard scores
    // (1, 0, 1). The Jacobian of ln(1 + y) contributes −z.
    let ln2 = 2.0_f64.ln();
    let y = [0.0, 1.0, 3.0];
    let expect = |score2: f64, z: f64| -0.5 * (LN_2PI + 2.0 * ln2.ln() + score2) - z;
    let want = [expect(1.0, 0.0), expect(0.0, ln2), expect(1.0, 2.0 * ln2)];
    let config = GaussianFamilyConfig {
        transform: Transform::Log,
        ..GaussianFamilyConfig::default()
    };
    let single = gaussian_single_expert_logdensity(&y, &[], Transform::Log, ridge()).unwrap();
    let family = gaussian_family_logdensity(&y, &[], None, false, &config).unwrap();
    for i in 0..3 {
        assert!((single[i] - want[i]).abs() < 1e-12, "row {i}: {single:?}");
        assert!((family[i] - want[i]).abs() < 1e-12, "row {i}: {family:?}");
    }
}

#[test]
fn yeojohnson_selection_surfaces_unsupported() {
    // log with a value < -1 → downgrades to yeojohnson → unsupported (deferred).
    let y = vec![-2.0, 1.0, 3.0];
    assert_eq!(
        gaussian_single_expert_logdensity(&y, &[], Transform::Log, ridge()).err(),
        Some(BrcdError(BrcdErrorEnum::YeojohnsonUnsupported))
    );
}

#[test]
fn single_expert_rejects_bad_shapes() {
    assert_eq!(
        gaussian_single_expert_logdensity::<f64>(&[], &[], Transform::None, ridge()).err(),
        Some(BrcdError(BrcdErrorEnum::EmptyData))
    );
    // Parents present but count mismatched.
    assert_eq!(
        gaussian_single_expert_logdensity(&[1.0, 2.0], &[vec![0.0]], Transform::None, ridge())
            .err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn parented_density_falls_back_when_no_row_is_finite() {
    // Every parent row is non-finite, so the finite-row filter empties `x_fit`
    // and the fit falls back to the node's sample mean/variance (the parentless
    // closed form) instead of a ridge fit.
    let y = vec![1.0, 2.0, 3.0];
    let parents = vec![vec![f64::NAN], vec![f64::INFINITY], vec![f64::NAN]];
    let out = gaussian_single_expert_logdensity(&y, &parents, Transform::None, ridge()).unwrap();

    // Fallback is mean(y)=2, var(ddof1)=1: identical to the parentless density.
    let parentless = gaussian_single_expert_logdensity(&y, &[], Transform::None, ridge()).unwrap();
    for (a, b) in out.iter().zip(parentless.iter()) {
        assert!((a - b).abs() < 1e-12, "{a} vs {b}");
    }
}

#[test]
fn density_agrees_at_f32_and_f64() {
    let y64 = vec![1.0_f64, 2.0, 3.0];
    let o64 = gaussian_single_expert_logdensity(&y64, &[], Transform::None, RIDGE_DEFAULT).unwrap();
    let y32 = vec![1.0_f32, 2.0, 3.0];
    let o32 = gaussian_single_expert_logdensity(&y32, &[], Transform::None, RIDGE_DEFAULT as f32)
        .unwrap();
    assert!((o64[1] - (-0.5 * LN_2PI)).abs() < 1e-9);
    assert!((o32[1] - (-0.5 * LN_2PI as f32)).abs() < 1e-4);
}

/// `ln(1 + x)` sends `−1` to `−∞`, so no density exists there.
#[test]
fn log1p_refuses_minus_one() {
    let refused = Some(BrcdError(BrcdErrorEnum::InvalidTransformDomain));
    assert_eq!(
        transform_and_jacobian(-1.0_f64, Transform::Log1p).err(),
        refused
    );
    for transform in [Transform::Log, Transform::Log1p] {
        let out = gaussian_single_expert_logdensity(&[-1.0, 0.0, 1.0], &[], transform, ridge());
        assert_eq!(out.err(), refused);
    }
}

/// For small `x`, `ln(1 + x) = x − x²/2 + O(x³)`.
#[test]
fn log1p_keeps_the_digits_of_a_small_argument() {
    for x in [1e-10_f64, -1e-10, 3e-9, 1e-17] {
        let (z, j) = transform_and_jacobian(x, Transform::Log1p).unwrap();
        assert!((z - (x - 0.5 * x * x)).abs() <= 1e-15 * x.abs(), "{x}: {z}");
        assert_eq!(j, -z);
    }
}

/// The variance of `±1e200` leaves `f64`. Every branch without a regression reports it, as the
/// regression branches do.
#[test]
fn an_overflowing_sample_variance_is_an_error() {
    let overflow = Some(BrcdError(BrcdErrorEnum::Overflow));
    let y = [1e200, -1e200, 3e200, 1.0, 2.0, 3.0];
    let f = [true, true, true, false, false, false];
    let config = GaussianFamilyConfig::<f64>::default();
    assert_eq!(
        gaussian_single_expert_logdensity(&y, &[], Transform::None, ridge()).err(),
        overflow
    );
    for (f, f_is_parent) in [(None, false), (Some(&f[..]), true), (Some(&f[..]), false)] {
        assert_eq!(
            gaussian_family_logdensity(&y, &[], f, f_is_parent, &config).err(),
            overflow
        );
    }
}

/// A penalty that is not a number is refused rather than answered with the constant mean.
#[test]
fn a_non_finite_ridge_is_an_error() {
    let y = [1.0, 2.0, 3.5, 4.0];
    let x: Vec<Vec<f64>> = (1..=4).map(|i| vec![f64::from(i)]).collect();
    for bad in [f64::NAN, f64::INFINITY] {
        let refused = Some(BrcdError(BrcdErrorEnum::NonFiniteInput));
        let config = GaussianFamilyConfig {
            ridge: bad,
            ..GaussianFamilyConfig::default()
        };
        assert_eq!(fit_ridge(&x, &y, bad).err(), refused);
        assert_eq!(
            gaussian_family_logdensity(&y, &x, None, false, &config).err(),
            refused
        );
    }
}

// --- the mixture reduction --------------------------------------------------

#[test]
fn a_mixture_of_two_identical_experts_is_that_expert_whatever_the_gate_says() {
    // The F-not-parent branch combines its two experts with `log(e^a + e^b)`, and the property that
    // separates that from the `max(a, b)` it superficially resembles is exact:
    //
    //   logaddexp(ln(1−π) + a, ln π + a) = a + ln((1−π) + π) = a + ln 1 = a,
    //
    // for **any** gate value π. So if the two regimes hold the same data — same parents, same node
    // — their experts fit identically, every row has `logN₀ = logN₁`, and the mixture log-density
    // must equal the per-regime one exactly. Under `max` it would come out `ln(max(π, 1−π))` lower,
    // which is up to `ln 2 = 0.693` and never zero.
    //
    // No oracle is retyped here: the comparison is against the same function's F-as-parent branch,
    // which scores each row inside its own regime and never touches the gate.
    let node = vec![1.0_f64, 3.0, 5.0, 7.0, 1.0, 3.0, 5.0, 7.0];
    let parents = vec![
        vec![0.0_f64],
        vec![1.0],
        vec![2.0],
        vec![3.0],
        vec![0.0],
        vec![1.0],
        vec![2.0],
        vec![3.0],
    ];
    let f = [false, false, false, false, true, true, true, true];
    let config = GaussianFamilyConfig::<f64>::default();

    let mixture = gaussian_family_logdensity(&node, &parents, Some(&f), false, &config).unwrap();
    let per_regime = gaussian_family_logdensity(&node, &parents, Some(&f), true, &config).unwrap();

    assert_eq!(mixture.len(), node.len());
    for (i, (m, r)) in mixture.iter().zip(per_regime.iter()).enumerate() {
        assert!(
            (m - r).abs() < 1e-9,
            "row {i}: mixture {m} against the per-regime {r}; a difference near ln 2 means the \
             two components were maximised rather than added"
        );
    }
}

#[test]
fn the_mixture_weighs_each_expert_by_the_gate() {
    // Regime 0: y = 2 + 3x + e, regime 1: y = 20 − x + 2e, with e = (1, −1, −1, 1) orthogonal to 1
    // and to x. Without a penalty the experts are those lines with σ² = 4/2 = 2 and 16/2 = 8.
    let x = [0.0_f64, 1.0, 2.0, 3.0, 1.0, 2.0, 3.0, 4.0];
    let node = [3.0, 4.0, 7.0, 12.0, 21.0, 16.0, 15.0, 18.0];
    let f = [false, false, false, false, true, true, true, true];
    let parents: Vec<Vec<f64>> = x.iter().map(|&v| vec![v]).collect();
    let config = GaussianFamilyConfig {
        ridge: 0.0,
        ..GaussianFamilyConfig::default()
    };
    let gate = fit_logistic_gate(&parents, &f, &GateConfig::default()).unwrap();
    let normal =
        |r: f64, var: f64| (-0.5 * r * r / var).exp() / (2.0 * std::f64::consts::PI * var).sqrt();

    let out = gaussian_family_logdensity(&node, &parents, Some(&f), false, &config).unwrap();
    for i in 0..x.len() {
        let pi = gate.predict_proba(&parents[i]);
        let expect = ((1.0 - pi) * normal(node[i] - (2.0 + 3.0 * x[i]), 2.0)
            + pi * normal(node[i] - (20.0 - x[i]), 8.0))
        .ln();
        assert!(
            (out[i] - expect).abs() < 1e-9,
            "row {i}: {} vs {expect}",
            out[i]
        );
    }
}

/// An infinite value makes the mean infinite. Its own residual is `∞ − ∞`, that of a finite row is
/// infinite.
#[test]
fn an_infinite_value_leaves_every_row_non_finite() {
    let node = [f64::INFINITY, 1.0, 2.0];
    let out = gaussian_single_expert_logdensity(&node, &[], Transform::None, ridge()).unwrap();
    assert!(out[0].is_nan(), "{out:?}");
    assert_eq!(out[1..], [f64::NEG_INFINITY; 2]);
}
