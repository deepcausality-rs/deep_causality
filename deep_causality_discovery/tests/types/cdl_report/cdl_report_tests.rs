/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algorithms::brcd::BrcdResult;
use deep_causality_algorithms::feature_selection::mrmr::MrmrResult;
use deep_causality_algorithms::surd::SurdResult;
use deep_causality_discovery::{CdlDiscoveryOutcome, CdlReport, ProcessAnalysis};
use std::collections::BTreeMap;

#[test]
fn test_surd_report_display() {
    let mrmr_res = MrmrResult::new(vec![(0, 0.9), (2, 0.8)]);
    let surd_res = SurdResult::new(
        BTreeMap::from([(vec![1], 0.5), (vec![1, 2], 0.25)]),
        BTreeMap::from([(vec![1, 2], 0.3)]),
        BTreeMap::default(),
        0.1,
        BTreeMap::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    );

    let report = CdlReport {
        dataset_path: "/tmp/test.csv".into(),
        records_processed: 100,
        feature_selection: Some(mrmr_res),
        variables: ["flow", "speed", "valve"].map(String::from).to_vec(),
        causal_analysis: CdlDiscoveryOutcome::Surd(Box::new(surd_res)),
        analysis: ProcessAnalysis(vec!["the analysis".into()]),
    };

    let s = format!("{}", report);
    assert!(s.contains("[1] DATASET SUMMARY"));
    assert!(s.contains("File: .............. /tmp/test.csv"));
    assert!(s.contains("Records: ........... 100"));
    assert!(s.contains("[2] FEATURE SELECTION (MRMR)"));
    assert!(s.contains("    speed: 0.9000\n    valve: 0.8000\n"), "{s}");
    let section = "[3] CAUSAL DISCOVERY (SURD)
    Target: flow
    Information leak: 0.1000 of the target entropy
    Unique information in bits:
        {speed}: 0.5000
    Redundant information in bits:
        {speed, valve}: 0.2500
    Synergistic information in bits:
        {speed, valve}: 0.3000
    Mutual information in bits:
the analysis
";
    assert!(s.contains(section), "{s}");
}

#[test]
fn test_brcd_report_display_has_no_feature_selection() {
    let brcd_res: BrcdResult<f64> = BrcdResult::new(vec![vec![1], vec![0]], vec![0.9, 0.1]);
    let report = CdlReport {
        dataset_path: "BRCD (normal + anomalous datasets)".into(),
        records_processed: 240,
        feature_selection: None,
        variables: vec![],
        causal_analysis: CdlDiscoveryOutcome::Brcd(brcd_res),
        analysis: ProcessAnalysis(vec![]),
    };

    let s = format!("{}", report);
    assert!(s.contains("Records: ........... 240"));
    assert!(s.contains("[3] ROOT-CAUSE DISCOVERY (BRCD)"));
    // BRCD performs no feature selection, so that section is absent.
    assert!(!s.contains("FEATURE SELECTION"));
}
