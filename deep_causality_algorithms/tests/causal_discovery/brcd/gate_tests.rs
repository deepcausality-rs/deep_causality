/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::brcd_error::{BrcdError, BrcdErrorEnum};
use deep_causality_algorithms::brcd::brcd_gate::{GateConfig, LogisticGate, fit_logistic_gate};
use deep_causality_num::BFloat16;

fn fit(rows: &[Vec<f64>], y: &[bool]) -> LogisticGate<f64> {
    fit_logistic_gate(rows, y, &GateConfig::default()).unwrap()
}

#[test]
fn symmetric_two_point_fit_matches_the_closed_form() {
    // Rows x = [-1, 1], labels [0, 1], ridge = 1.0. By symmetry the optimum has
    // bias 0 and weight solving w = 2(1 − σ(w)), i.e. w ≈ 0.6749. (Hand-derived
    // from the penalized logistic objective.)
    let rows = vec![vec![-1.0], vec![1.0]];
    let y = [false, true];
    let g = fit(&rows, &y);

    assert!(g.bias().abs() < 1e-3, "bias should be ~0, got {}", g.bias());
    assert!(
        (g.weights()[0] - 0.6749).abs() < 1e-2,
        "weight should be ~0.6749, got {}",
        g.weights()[0]
    );
    // At x = 0 the gate is exactly the base rate 0.5.
    assert!((g.predict_proba(&[0.0]) - 0.5).abs() < 1e-3);
}

#[test]
fn the_intercept_is_exempt_from_the_ridge_penalty() {
    // `Penalisation::Excluding(0)` is what keeps this a port of sklearn's default rather than a
    // different objective, and nothing else in this file could tell it from `AllColumns`: every
    // other fixture is balanced, and on a balanced set the unpenalised intercept is zero anyway —
    // which is exactly where penalising it changes nothing.
    //
    // Here the feature carries no information (every row is x = 0), so the weight is pinned at zero
    // by the penalty and the whole fit is the intercept. Eight positives against two negatives:
    //
    //   * exempt      → the intercept maximises the plain likelihood, b = logit(0.8) = ln 4, so the
    //                   gate at x = 0 is the base rate, 0.8 exactly.
    //   * penalised   → b solves 8 − 10·σ(b) − b = 0, giving b ≈ 0.897 and a gate of ≈ 0.711 —
    //                   the base rate discarded and the odds shrunk toward even.
    let rows = vec![vec![0.0]; 10];
    let y = [true, true, true, true, true, true, true, true, false, false];
    let g = fit(&rows, &y);

    assert!(
        (g.predict_proba(&[0.0]) - 0.8).abs() < 1e-4,
        "the gate at x = 0 must be the base rate 0.8, got {}",
        g.predict_proba(&[0.0])
    );
    assert!(
        (g.bias() - 4.0_f64.ln()).abs() < 1e-4,
        "the intercept must be logit(0.8) = ln 4, got {}",
        g.bias()
    );
    assert!(
        g.weights()[0].abs() < 1e-9,
        "an uninformative feature is shrunk to zero, got {}",
        g.weights()[0]
    );
}

#[test]
fn separable_data_orders_probabilities_by_feature() {
    // A cleanly separable 1-D set: negatives on the left, positives on the right.
    let rows = vec![
        vec![-3.0],
        vec![-2.0],
        vec![-1.0],
        vec![1.0],
        vec![2.0],
        vec![3.0],
    ];
    let y = [false, false, false, true, true, true];
    let g = fit(&rows, &y);

    // Positive weight, probabilities monotone in the feature, all in (0, 1).
    assert!(g.weights()[0] > 0.0);
    let mut prev = 0.0;
    for x in [-3.0, -2.0, -1.0, 1.0, 2.0, 3.0] {
        let p = g.predict_proba(&[x]);
        assert!(p > 0.0 && p < 1.0);
        assert!(p > prev, "probability should increase with x");
        prev = p;
    }
    // The far-left point is classified negative, the far-right positive.
    assert!(g.predict_proba(&[-3.0]) < 0.5);
    assert!(g.predict_proba(&[3.0]) > 0.5);
}

#[test]
fn two_feature_fit_is_finite_and_calibrated() {
    // y depends on the sum of two features; the gate should separate the classes.
    let rows = vec![
        vec![-2.0, -1.0],
        vec![-1.0, -1.0],
        vec![-1.0, 0.0],
        vec![1.0, 0.0],
        vec![1.0, 1.0],
        vec![2.0, 1.0],
    ];
    let y = [false, false, false, true, true, true];
    let g = fit(&rows, &y);

    assert!(g.bias().is_finite());
    assert!(g.weights().iter().all(|w| w.is_finite()));
    assert!(g.predict_proba(&[-2.0, -1.0]) < 0.5);
    assert!(g.predict_proba(&[2.0, 1.0]) > 0.5);
}

#[test]
fn all_true_labels_give_a_constant_high_gate() {
    let rows = vec![vec![-1.0], vec![0.0], vec![1.0]];
    let y = [true, true, true];
    let g = fit(&rows, &y);
    assert!(g.weights().iter().all(|&w| w == 0.0));
    for x in [-5.0, 0.0, 5.0] {
        assert!(g.predict_proba(&[x]) > 0.99);
    }
}

#[test]
fn all_false_labels_give_a_constant_low_gate() {
    let rows = vec![vec![-1.0], vec![0.0], vec![1.0]];
    let y = [false, false, false];
    let g = fit(&rows, &y);
    assert!(g.weights().iter().all(|&w| w == 0.0));
    for x in [-5.0, 0.0, 5.0] {
        assert!(g.predict_proba(&[x]) < 0.01);
    }
}

#[test]
fn fit_is_deterministic() {
    let rows = vec![vec![-1.0], vec![0.5], vec![1.0], vec![2.0]];
    let y = [false, false, true, true];
    let a = fit(&rows, &y);
    let b = fit(&rows, &y);
    assert_eq!(a, b);
}

#[test]
fn empty_data_is_rejected() {
    let rows: Vec<Vec<f64>> = vec![];
    let y: [bool; 0] = [];
    assert_eq!(
        fit_logistic_gate(&rows, &y, &GateConfig::default()).err(),
        Some(BrcdError(BrcdErrorEnum::EmptyData))
    );
}

#[test]
fn mismatched_label_count_is_rejected() {
    let rows = vec![vec![1.0], vec![2.0]];
    let y = [true]; // one short
    assert_eq!(
        fit_logistic_gate(&rows, &y, &GateConfig::default()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn ragged_rows_are_rejected() {
    let rows = vec![vec![1.0, 2.0], vec![3.0]]; // different widths
    let y = [true, false];
    assert_eq!(
        fit_logistic_gate(&rows, &y, &GateConfig::default()).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
}

#[test]
fn non_finite_feature_diverges_to_singular_system() {
    // A non-finite feature with mixed labels (so the single-class shortcut is not
    // taken) poisons the Newton iteration: η, π and hence θ become non-finite, and
    // the fit reports SingularSystem rather than returning a bogus gate.
    let rows = vec![vec![f64::NAN], vec![1.0], vec![2.0], vec![3.0]];
    let y = [false, true, false, true];
    assert_eq!(
        fit_logistic_gate(&rows, &y, &GateConfig::default()).err(),
        Some(BrcdError(BrcdErrorEnum::SingularSystem))
    );
}

#[test]
fn fits_at_f32_and_f64_agree() {
    let rows64 = vec![vec![-1.0_f64], vec![1.0]];
    let y = [false, true];
    let g64 = fit_logistic_gate(&rows64, &y, &GateConfig::default()).unwrap();

    let rows32 = vec![vec![-1.0_f32], vec![1.0]];
    let g32 = fit_logistic_gate(&rows32, &y, &GateConfig::<f32>::default()).unwrap();

    // Same closed-form target at both precisions (looser tolerance for f32).
    assert!((g64.weights()[0] - 0.6749).abs() < 1e-2);
    assert!((g32.weights()[0] - 0.6749).abs() < 1e-2);
    assert!(g32.bias().abs() < 1e-3);
}

/// Forty rows of two features with overlapping classes, and their labels.
fn overlapping_classes() -> (Vec<Vec<f64>>, Vec<bool>) {
    (0..40)
        .map(|i| {
            let a = f64::from(i * 7 % 40) / 8.0 - 2.5;
            let b = f64::from(i * 11 % 40) / 16.0 - 1.25;
            let flip = i % 5 == 0;
            (vec![a, b], (a - b > 0.5) != flip)
        })
        .unzip()
}

/// The gradient of the penalised objective vanishes at the fit:
/// `Σ(π − y) = 0` for the intercept and `λw + Σ(π − y)x = 0` for the weights.
#[test]
fn the_fit_is_a_stationary_point_of_the_penalised_objective() {
    let (rows, y) = overlapping_classes();
    for ridge in [0.5, 1.0, 4.0] {
        let config = GateConfig {
            ridge,
            ..GateConfig::default()
        };
        let g = fit_logistic_gate(&rows, &y, &config).unwrap();
        let mut grad = [0.0, ridge * g.weights()[0], ridge * g.weights()[1]];
        for (x, &label) in rows.iter().zip(&y) {
            let r = g.predict_proba(x) - f64::from(u8::from(label));
            grad[0] += r;
            grad[1] += r * x[0];
            grad[2] += r * x[1];
        }
        assert!(
            grad.iter().all(|v| v.abs() < 1e-9),
            "ridge {ridge}: {grad:?}"
        );
    }
}

/// The default tolerance can be met at every shipped precision.
#[test]
fn the_default_gate_converges_at_lower_precision() {
    let (rows, y) = overlapping_classes();
    let exact = fit(&rows, &y);

    let rows32: Vec<Vec<f32>> = rows
        .iter()
        .map(|r| r.iter().map(|&v| v as f32).collect())
        .collect();
    let g32 = fit_logistic_gate(&rows32, &y, &GateConfig::default()).unwrap();
    let rows16: Vec<Vec<BFloat16>> = rows
        .iter()
        .map(|r| r.iter().map(|&v| BFloat16::from(v as f32)).collect())
        .collect();
    let g16 = fit_logistic_gate(&rows16, &y, &GateConfig::default()).unwrap();

    for (i, x) in rows.iter().enumerate() {
        let p = exact.predict_proba(x);
        let p32 = f64::from(g32.predict_proba(&rows32[i]));
        let p16 = f64::from(f32::from(g16.predict_proba(&rows16[i])));
        assert!((p32 - p).abs() < 1e-4, "row {i}: {p32} vs {p}");
        assert!((p16 - p).abs() < 0.05, "row {i}: {p16} vs {p}");
    }
}

/// A single-class label gives a finite intercept whose sign follows the class.
#[test]
fn a_single_class_gate_is_finite_at_lower_precision() {
    let rows = vec![vec![1.0_f32], vec![2.0]];
    for (y, sign) in [([true, true], 1.0), ([false, false], -1.0)] {
        let g = fit_logistic_gate(&rows, &y, &GateConfig::default()).unwrap();
        assert!(
            g.bias().is_finite() && g.bias() * sign > 10.0,
            "{}",
            g.bias()
        );
    }
}

/// `√ε / 2` is below `1e-8` for `f64` and above it for `f32`.
#[test]
fn the_default_tolerance_follows_the_scalar() {
    assert_eq!(GateConfig::<f64>::default().tol, 1e-8);
    assert_eq!(GateConfig::<f32>::default().tol, f32::EPSILON.sqrt() * 0.5);
}
