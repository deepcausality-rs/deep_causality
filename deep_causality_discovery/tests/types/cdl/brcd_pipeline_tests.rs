/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! End-to-end BRCD pipeline: supplied-CPDAG and BOSS-fallback paths produce a
//! report, and a dimension mismatch surfaces as a pipeline error.

use deep_causality_discovery::{
    BrcdConfig, BrcdLoadError, BrcdResult, CdlBuilder, CdlConfigBuilder, CdlDiscoveryOutcome,
    CdlError, CdlReport, Precision,
};
use deep_causality_tempfile::NamedTempFile;
use std::io::Write;

fn write_chain(intercept: f64, seed: u64) -> NamedTempFile {
    let mut state = seed | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    };
    let mut csv = String::from("x,y,z\n");
    for _ in 0..120 {
        let x = next();
        let y = intercept + 1.5 * x + next();
        let z = 2.0 * y + next();
        csv.push_str(&format!("{:.6},{:.6},{:.6}\n", x, y, z));
    }
    let mut f = NamedTempFile::with_suffix(".csv").unwrap();
    f.write_all(csv.as_bytes()).unwrap();
    f
}

fn write_csv(content: &str) -> NamedTempFile {
    let mut f = NamedTempFile::with_suffix(".csv").unwrap();
    f.write_all(content.as_bytes()).unwrap();
    f
}

fn write_cpdag() -> NamedTempFile {
    write_csv("# vertices=3\nsrc,dst,mark_src,mark_dst\n0,1,Tail,Tail\n1,2,Tail,Tail\n")
}

#[test]
fn test_brcd_full_pipeline_supplied_cpdag() {
    let normal = write_chain(0.0, 0x1234_5678);
    let anomalous = write_chain(4.0, 0x9abc_def0);
    let cpdag = write_cpdag();

    let config = CdlConfigBuilder::build_brcd_config()
        .with_normal_path(normal.path().to_str().unwrap())
        .with_anomalous_path(anomalous.path().to_str().unwrap())
        .with_brcd_config(BrcdConfig::<f64>::continuous(7))
        .with_cpdag_path(cpdag.path().to_str().unwrap())
        .build()
        .expect("files exist");

    let report_effect = CdlBuilder::build_brcd(&config)
        .brcd_load_input()
        .brcd_discover()
        .brcd_analyze()
        .finalize();

    assert!(report_effect.inner.is_ok());
    let report = report_effect.inner.unwrap();
    assert!(report.feature_selection.is_none());
    // The report carries the real dataset paths, not a hard-coded label.
    assert_eq!(
        report.dataset_path,
        format!(
            "normal: {} | anomalous: {}",
            normal.path().to_str().unwrap(),
            anomalous.path().to_str().unwrap()
        )
    );
    let rendered = format!("{}", report);
    assert!(rendered.contains("ROOT-CAUSE DISCOVERY (BRCD)"));
    assert!(rendered.contains(normal.path().to_str().unwrap()));
    assert!(!rendered.contains("FEATURE SELECTION"));
}

/// Runs the whole pipeline on the chain data, with a supplied CPDAG or with BOSS.
fn run_chain(cpdag: Option<&NamedTempFile>) -> (CdlReport<f64>, BrcdResult<f64>) {
    let normal = write_chain(0.0, 0x1234_5678);
    let anomalous = write_chain(4.0, 0x9abc_def0);
    let mut config = CdlConfigBuilder::build_brcd_config()
        .with_normal_path(normal.path().to_str().unwrap())
        .with_anomalous_path(anomalous.path().to_str().unwrap())
        .with_brcd_config(BrcdConfig::<f64>::continuous(7));
    if let Some(file) = cpdag {
        config = config.with_cpdag_path(file.path().to_str().unwrap());
    }
    let report = CdlBuilder::build_brcd(&config.build().expect("files exist"))
        .brcd_load_input()
        .brcd_discover()
        .brcd_analyze()
        .finalize()
        .inner
        .unwrap();
    let CdlDiscoveryOutcome::Brcd(result) = &report.causal_analysis else {
        panic!("a BRCD run must report a BRCD outcome");
    };
    let result = result.clone();
    (report, result)
}

#[test]
fn test_brcd_full_pipeline_boss_fallback() {
    let (report, learned) = run_chain(None);
    assert_eq!(report.records_processed, 240);
    assert!(report.feature_selection.is_none());

    // The anomalous regime shifts the mechanism of y, variable 1; all three variables are ranked.
    assert_eq!(learned.top(), Some([1].as_slice()));
    let mut candidates = learned.ranks().to_vec();
    candidates.sort();
    assert_eq!(candidates, [[0], [1], [2]]);
    let posterior = learned.posterior();
    assert!(posterior[0] > posterior[1] && posterior[1] >= posterior[2]);

    // The data follow x -> y -> z, whose equivalence class is x -- y -- z. BOSS must find that
    // class, so its ranking equals the one for the supplied graph.
    let (_, supplied) = run_chain(Some(&write_cpdag()));
    assert_eq!(learned, supplied);

    let rendered = report.to_string();
    assert!(rendered.contains("Records: ........... 240"));
    assert!(rendered.contains("ROOT-CAUSE DISCOVERY (BRCD)"));
    assert!(rendered.contains("1. [1]  posterior="));
}

#[test]
fn test_brcd_refuses_missing_infinite_and_unrepresentable_values() {
    fn load<T: Precision>(normal: &str, anomalous: &str) -> Result<(), CdlError> {
        let (normal, anomalous) = (write_csv(normal), write_csv(anomalous));
        let config = CdlConfigBuilder::build_brcd_config()
            .with_normal_path(normal.path().to_str().unwrap())
            .with_anomalous_path(anomalous.path().to_str().unwrap())
            .with_brcd_config(BrcdConfig::<T>::continuous(7))
            .build()?;
        let loaded = CdlBuilder::build_brcd(&config).brcd_load_input();
        loaded.inner.map(|_| ())
    }
    let assert_refused = |result, part: &str| match result {
        Err(CdlError::BrcdLoadError(BrcdLoadError::Tensor(m))) => assert!(m.contains(part), "{m}"),
        other => panic!("expected a Tensor error with '{part}', got {other:?}"),
    };
    let good = "x,y,z\n1,2,3\n4,5,6\n";
    for bad in ["NaN", "inf", "-inf"] {
        let table = format!("x,y,z\n1,2,3\n4,5,{bad}\n");
        assert_refused(load::<f64>(&table, good), "data row 1, loaded column 2");
        assert_refused(load::<f64>(good, &table), "data row 1, loaded column 2");
    }
    let wide = "x,y,z\n1,2,3\n4,1e39,6\n";
    assert!(load::<f64>(wide, good).is_ok());
    assert_refused(load::<f32>(wide, good), "data row 1, loaded column 1");
}

#[test]
fn test_brcd_dimension_mismatch_is_error() {
    // normal has 3 columns, anomalous has 2 → load fails inside the pipeline.
    let normal = write_csv("x,y,z\n1.0,2.0,3.0\n4.0,5.0,6.0\n");
    let anomalous = write_csv("x,y\n1.0,2.0\n4.0,5.0\n");

    let config = CdlConfigBuilder::build_brcd_config()
        .with_normal_path(normal.path().to_str().unwrap())
        .with_anomalous_path(anomalous.path().to_str().unwrap())
        .with_brcd_config(BrcdConfig::<f64>::continuous(7))
        .build()
        .expect("files exist");

    let effect = CdlBuilder::build_brcd(&config).brcd_load_input();
    assert!(matches!(
        effect.inner,
        Err(CdlError::BrcdLoadError(BrcdLoadError::DimensionMismatch(_)))
    ));
}

#[test]
fn test_brcd_cpdag_vertex_count_mismatch_is_error() {
    // CPDAG declares 2 vertices but the datasets have 3 variables.
    let normal = write_chain(0.0, 0x1234);
    let anomalous = write_chain(4.0, 0x9abc);
    let bad_cpdag = write_csv("# vertices=2\nsrc,dst,mark_src,mark_dst\n0,1,Tail,Tail\n");

    let config = CdlConfigBuilder::build_brcd_config()
        .with_normal_path(normal.path().to_str().unwrap())
        .with_anomalous_path(anomalous.path().to_str().unwrap())
        .with_brcd_config(BrcdConfig::<f64>::continuous(0))
        .with_cpdag_path(bad_cpdag.path().to_str().unwrap())
        .build()
        .expect("files exist");

    let effect = CdlBuilder::build_brcd(&config).brcd_load_input();
    assert!(matches!(
        effect.inner,
        Err(CdlError::BrcdLoadError(BrcdLoadError::DimensionMismatch(_)))
    ));
}
