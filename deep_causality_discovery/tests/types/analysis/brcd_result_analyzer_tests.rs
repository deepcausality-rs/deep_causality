/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    BrcdAnalyzeConfig, BrcdResult, BrcdResultAnalyzer, ProcessResultAnalyzer,
};

#[test]
fn test_brcd_analyze_renders_top_k() {
    let result: BrcdResult<f64> =
        BrcdResult::new(vec![vec![1], vec![0], vec![2]], vec![0.8, 0.15, 0.05]);
    let analyzer = BrcdResultAnalyzer;
    let cfg = BrcdAnalyzeConfig::new(2);

    let analysis = analyzer.analyze(&result, &cfg).unwrap();
    assert_eq!(
        analysis.0,
        [
            "--- BRCD Root-Cause Analysis ---",
            "\nTop 2 candidate root-cause set(s) by descending posterior:",
            "  1. {V1}  posterior=0.8000",
            "  2. {V0}  posterior=0.1500",
        ]
    );
}

#[test]
fn test_brcd_analyze_reports_no_more_than_the_available_candidates() {
    let result: BrcdResult<f32> = BrcdResult::new(vec![vec![0, 2], vec![1, 2]], vec![1.0, 0.25]);
    let analysis = BrcdResultAnalyzer
        .analyze(&result, &BrcdAnalyzeConfig::default())
        .unwrap();
    assert_eq!(
        analysis.0[1..],
        [
            "\nTop 2 candidate root-cause set(s) by descending posterior:",
            "  1. {V0, V2}  posterior=1.0000",
            "  2. {V1, V2}  posterior=0.2500",
        ]
    );
}

#[test]
fn test_brcd_analyze_empty_result() {
    let result: BrcdResult<f64> = BrcdResult::new(vec![], vec![]);
    let analyzer = BrcdResultAnalyzer;
    let analysis = analyzer
        .analyze(&result, &BrcdAnalyzeConfig::default())
        .unwrap();
    assert!(analysis.0.join("\n").contains("No candidate root causes"));
}
