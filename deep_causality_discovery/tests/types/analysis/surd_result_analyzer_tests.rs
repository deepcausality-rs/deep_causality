/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::surd::{MaxOrder, SurdResult, surd_states_cdl};
use deep_causality_discovery::{
    AnalyzeError, Precision, ProcessResultAnalyzer, SurdAnalyzeConfig, SurdResultAnalyzer,
};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_tensor::CausalTensor;
use std::collections::BTreeMap;

// Helper function to create a default SurdResult for testing
fn create_test_surd_result(
    info_leak: f64,
    synergistic_data: BTreeMap<Vec<usize>, f64>,
    mutual_data: BTreeMap<Vec<usize>, f64>,
    redundant_data: BTreeMap<Vec<usize>, f64>,
) -> SurdResult<f64> {
    SurdResult::new(
        redundant_data,
        synergistic_data,
        mutual_data,
        info_leak,
        BTreeMap::new(), // causal_redundant_states
        BTreeMap::new(), // causal_unique_states
        BTreeMap::new(), // causal_synergistic_states
        BTreeMap::new(), // non_causal_redundant_states
        BTreeMap::new(), // non_causal_unique_states
        BTreeMap::new(), // non_causal_synergistic_states
    )
}

const HIGH_LEAK: &str =
    "  (High information leak suggests significant unobserved factors or randomness.)";
const LOW_LEAK: &str =
    "  (Low information leak suggests observed factors explain most of the target's behavior.)";
const NO_SYNERGY: &str = "  No strong synergistic influences found above threshold.";
const NO_UNIQUE: &str = "  No strong unique influences found above threshold.";
const NO_REDUNDANCY: &str = "  No strong redundant influences found above threshold.";

/// The full report for a leak text, its verdict and the lines of the three sections.
fn report(leak: &str, verdict: &str, sections: [&[&str]; 3]) -> Vec<String> {
    let headings = ["Synergistic", "Unique", "Redundant"];
    let mut lines = vec![
        "--- Causal Analysis Report ---".to_string(),
        format!("\nInformation Leak: {leak} of the target entropy"),
        verdict.to_string(),
    ];
    for (heading, body) in headings.iter().zip(sections) {
        lines.push(format!("\n--- {heading} Influences ---"));
        lines.extend(body.iter().map(|l| l.to_string()));
    }
    lines
}

fn analyze<T: Precision>(result: &SurdResult<T>, config: &SurdAnalyzeConfig) -> Vec<String> {
    SurdResultAnalyzer.analyze(result, config).unwrap().0
}

#[test]
fn test_analyze_without_influences_judges_the_leak() {
    let config = SurdAnalyzeConfig::new(0.5, 0.5, 0.5);
    let none: [&[&str]; 3] = [&[NO_SYNERGY], &[NO_UNIQUE], &[NO_REDUNDANCY]];
    // One half is the first value that counts as high.
    for (leak, text, verdict) in [
        (0.6, "0.600", HIGH_LEAK),
        (0.5, "0.500", HIGH_LEAK),
        (0.3, "0.300", LOW_LEAK),
    ] {
        let result =
            create_test_surd_result(leak, BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        assert_eq!(analyze(&result, &config), report(text, verdict, none));
    }
}

#[test]
fn test_analyze_reports_each_kind_at_or_above_its_own_threshold() {
    // Three different thresholds; each map holds one value below, one at and one above its own.
    let result = create_test_surd_result(
        0.4,
        BTreeMap::from([(vec![1, 2], 0.24), (vec![1, 3], 0.25), (vec![2, 3], 0.26)]),
        // The mutual information of a variable includes what it shares with others.
        BTreeMap::from([(vec![1], 0.9), (vec![2], 0.9), (vec![3], 0.9)]),
        BTreeMap::from([
            (vec![1], 0.49),
            (vec![2], 0.5),
            (vec![3], 0.51),
            (vec![1, 2], 0.74),
            (vec![1, 3], 0.75),
            (vec![1, 2, 3], 0.76),
        ]),
    );
    let config = SurdAnalyzeConfig::new(0.25, 0.5, 0.75);
    assert_eq!(
        analyze(&result, &config),
        report(
            "0.400",
            LOW_LEAK,
            [
                &[
                    "  Strong synergy from {S1, S3}: 0.250 bits.",
                    "  Strong synergy from {S2, S3}: 0.260 bits.",
                ],
                &[
                    "  Strong unique influence from {S2}: 0.500 bits.",
                    "  Strong unique influence from {S3}: 0.510 bits.",
                ],
                &[
                    "  Strong redundant influence from {S1, S2, S3}: 0.760 bits.",
                    "  Strong redundant influence from {S1, S3}: 0.750 bits.",
                ],
            ]
        )
    );
}

/// Closed forms for a fair binary target `T` and two binary sources, on tables `p[t][s1][s2]`.
fn check_closed_forms<T: Precision>() {
    let config = SurdAnalyzeConfig::default();
    let run = |table: [f64; 8]| {
        let cells = table
            .iter()
            .map(|&p| Some(<T as FromPrimitive>::from_f64(p).unwrap()))
            .collect();
        let table = CausalTensor::new(cells, vec![2, 2, 2]).unwrap();
        analyze(&surd_states_cdl(&table, MaxOrder::Max).unwrap(), &config)
    };
    // T = S1 = S2: the one bit is shared, and neither source holds a unique part.
    assert_eq!(
        run([0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5]),
        report(
            "0.000",
            LOW_LEAK,
            [
                &[NO_SYNERGY],
                &[NO_UNIQUE],
                &["  Strong redundant influence from {S1, S2}: 1.000 bits."],
            ]
        )
    );
    // T = S2, S1 independent: the bit is unique to S2.
    assert_eq!(
        run([0.25, 0.0, 0.25, 0.0, 0.0, 0.25, 0.0, 0.25]),
        report(
            "0.000",
            LOW_LEAK,
            [
                &[NO_SYNERGY],
                &["  Strong unique influence from {S2}: 1.000 bits."],
                &[NO_REDUNDANCY],
            ]
        )
    );
    // T = S1 xor S2: the bit needs both sources.
    assert_eq!(
        run([0.25, 0.0, 0.0, 0.25, 0.0, 0.25, 0.25, 0.0]),
        report(
            "0.000",
            LOW_LEAK,
            [
                &["  Strong synergy from {S1, S2}: 1.000 bits."],
                &[NO_UNIQUE],
                &[NO_REDUNDANCY],
            ]
        )
    );
}

#[test]
fn test_analyze_names_the_kind_of_influence_of_a_real_decomposition() {
    check_closed_forms::<f64>();
    check_closed_forms::<f32>();
    check_closed_forms::<BFloat16>();
    check_closed_forms::<Float106>();
}

#[test]
fn test_analyze_refuses_a_nan_threshold() {
    let result = create_test_surd_result(0.4, BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for (s, u, r) in [
        (f64::NAN, 0.1, 0.1),
        (0.1, f64::NAN, 0.1),
        (0.1, 0.1, f64::NAN),
    ] {
        let error = SurdResultAnalyzer
            .analyze(&result, &SurdAnalyzeConfig::new(s, u, r))
            .unwrap_err();
        assert!(matches!(error, AnalyzeError::AnalysisFailed(m) if m.contains("NaN")));
    }
}
