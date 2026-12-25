/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::brcd_dirichlet::{ALPHA_STAR_DEFAULT, dirichlet_logdensity};
use deep_causality_algorithms::brcd::brcd_error::{BrcdError, BrcdErrorEnum};

#[test]
fn parentless_prequential_matches_closed_form() {
    // K=2, α*=5 → α₀=2.5. Sequence [0,1,0]:
    //   row0: (0+2.5)/(0+5)   = 0.5
    //   row1: (0+2.5)/(1+5)   = 2.5/6
    //   row2: (1+2.5)/(2+5)   = 3.5/7 = 0.5
    let node = vec![0, 1, 0];
    let out = dirichlet_logdensity(&node, &[], 2, ALPHA_STAR_DEFAULT).unwrap();
    assert!((out[0] - 0.5_f64.ln()).abs() < 1e-12);
    assert!((out[1] - (2.5_f64 / 6.0).ln()).abs() < 1e-12);
    assert!((out[2] - 0.5_f64.ln()).abs() < 1e-12);
}

#[test]
fn parent_configurations_are_independent_streams() {
    // K=2, α*=5, α₀=2.5. Configs [0],[1],[0]:
    //   row0: config 0, x=0 → (0+2.5)/(0+5)   = 0.5
    //   row1: config 1, x=0 → (0+2.5)/(0+5)   = 0.5   (fresh stream)
    //   row2: config 0, x=1 → (0+2.5)/(1+5)   = 2.5/6 (config-0 has seen one row)
    let node = vec![0, 0, 1];
    let parents = vec![vec![0], vec![1], vec![0]];
    let out = dirichlet_logdensity(&node, &parents, 2, ALPHA_STAR_DEFAULT).unwrap();
    assert!((out[0] - 0.5_f64.ln()).abs() < 1e-12);
    assert!((out[1] - 0.5_f64.ln()).abs() < 1e-12);
    assert!((out[2] - (2.5_f64 / 6.0).ln()).abs() < 1e-12);
}

#[test]
fn product_over_rows_is_the_marginal_likelihood() {
    // The Dirichlet-multinomial marginal of counts (2, 3) with α₀ = 5/2 and α* = 5 is
    //   [(5/2)(7/2)] · [(5/2)(7/2)(9/2)] / (5·6·7·8·9),
    // whatever the order of the rows.
    let expect = (8.75_f64 * 39.375 / 15_120.0).ln();
    for node in [[0, 1, 1, 0, 1], [1, 1, 1, 0, 0], [0, 0, 1, 1, 1]] {
        let out = dirichlet_logdensity(&node, &[], 2, ALPHA_STAR_DEFAULT).unwrap();
        let total: f64 = out.iter().sum();
        assert!(
            (total - expect).abs() < 1e-12,
            "{node:?}: {total} vs {expect}"
        );
    }
}

/// The table of counts holds the states that occur, so its size does not follow the cardinality.
#[test]
fn a_huge_cardinality_is_scored() {
    // α₀ = 5 / 2⁶² is negligible: the repeated state scores (1 + α₀) / (1 + 5) = 1/6.
    let out = dirichlet_logdensity(&[3, 3], &[], 1 << 62, ALPHA_STAR_DEFAULT).unwrap();
    assert!((out[0] + 62.0 * 2.0_f64.ln()).abs() < 1e-12, "{out:?}");
    assert!((out[1] - (1.0_f64 / 6.0).ln()).abs() < 1e-12, "{out:?}");
}

#[test]
fn rejects_a_non_finite_concentration() {
    for alpha in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            dirichlet_logdensity(&[0, 1], &[], 2, alpha).err(),
            Some(BrcdError(BrcdErrorEnum::NonPositiveConcentration))
        );
    }
}

#[test]
fn rejects_bad_inputs() {
    assert_eq!(
        dirichlet_logdensity::<f64>(&[], &[], 2, ALPHA_STAR_DEFAULT).err(),
        Some(BrcdError(BrcdErrorEnum::EmptyData))
    );
    assert_eq!(
        dirichlet_logdensity::<f64>(&[0, 1], &[], 0, ALPHA_STAR_DEFAULT).err(),
        Some(BrcdError(BrcdErrorEnum::ZeroCardinality))
    );
    assert_eq!(
        dirichlet_logdensity::<f64>(&[0, 2], &[], 2, ALPHA_STAR_DEFAULT).err(),
        Some(BrcdError(BrcdErrorEnum::StateOutOfRange))
    );
    assert_eq!(
        dirichlet_logdensity::<f64>(&[0, 1], &[vec![0]], 2, ALPHA_STAR_DEFAULT).err(),
        Some(BrcdError(BrcdErrorEnum::DimensionMismatch))
    );
    // A non-positive concentration is rejected rather than producing NaN/inf logs.
    assert_eq!(
        dirichlet_logdensity::<f64>(&[0, 1], &[], 2, 0.0).err(),
        Some(BrcdError(BrcdErrorEnum::NonPositiveConcentration))
    );
    assert_eq!(
        dirichlet_logdensity::<f64>(&[0, 1], &[], 2, -1.0).err(),
        Some(BrcdError(BrcdErrorEnum::NonPositiveConcentration))
    );
}

#[test]
fn agrees_at_f32_and_f64() {
    let node = vec![0, 1, 0];
    let o64 = dirichlet_logdensity(&node, &[], 2, ALPHA_STAR_DEFAULT).unwrap();
    let o32 = dirichlet_logdensity(&node, &[], 2, ALPHA_STAR_DEFAULT as f32).unwrap();
    assert!((o64[1] - (2.5_f64 / 6.0).ln()).abs() < 1e-12);
    assert!((o32[1] - (2.5_f32 / 6.0).ln()).abs() < 1e-5);
}
