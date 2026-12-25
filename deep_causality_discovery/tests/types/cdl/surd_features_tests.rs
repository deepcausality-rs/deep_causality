/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_discovery::{
    CausalDiscoveryError, CdlBuilder, CdlConfigBuilder, CdlError, MaxOrder, OptionNoneDataCleaner,
    SurdAnalyzeConfig,
};
use deep_causality_tempfile::NamedTempFile;
use deep_causality_tensor::CausalTensorError;
use std::io::Write;

fn write_csv(content: &str) -> NamedTempFile {
    let mut f = NamedTempFile::with_suffix(".csv").unwrap();
    f.write_all(content.as_bytes()).unwrap();
    f
}

#[test]
fn test_surd_discover_produces_result() {
    let file = write_csv(
        "s1,s2,s3,target\n1.0,2.0,3.0,1.5\n2.0,4.1,6.0,3.6\n3.0,6.2,9.0,5.4\n4.0,8.1,12.0,7.6",
    );
    let cfg = CdlConfigBuilder::build_surd_config::<f64>()
        .with_path(file.path().to_str().unwrap())
        .with_target_index(3)
        .with_num_features(3)
        .with_num_bins(4)
        .with_max_order(MaxOrder::Max)
        .with_analyze(SurdAnalyzeConfig::new(0.01, 0.01, 0.01))
        .build()
        .expect("file exists");

    let effect = CdlBuilder::build_surd(&cfg)
        .surd_load_input()
        .clean_data(OptionNoneDataCleaner)
        .feature_select()
        .surd_discover();

    assert!(effect.inner.is_ok());
    let cdl = effect.inner.unwrap();
    assert_eq!(cdl.state.records_count, 4);
    assert_eq!(cdl.state.selection_result.len(), 3);
}

#[test]
fn test_surd_discover_refuses_an_order_beyond_the_sources() {
    let file = write_csv("a,b,t\n1,2,1.5\n2,4.1,3.6\n3,6.2,5.4\n4,8.1,7.6");
    // Two sources: order 2 is the highest that exists.
    let discover = |order| {
        let cfg = CdlConfigBuilder::build_surd_config::<f64>()
            .with_path(file.path().to_str().unwrap())
            .with_target_index(2)
            .with_num_features(2)
            .with_num_bins(4)
            .with_max_order(MaxOrder::Some(order))
            .with_analyze(SurdAnalyzeConfig::default())
            .build()
            .expect("file exists");
        CdlBuilder::build_surd(&cfg)
            .surd_load_input()
            .clean_data(OptionNoneDataCleaner)
            .feature_select()
            .surd_discover()
            .inner
    };
    assert!(discover(2).is_ok());
    assert!(matches!(
        discover(3),
        Err(CdlError::CausalDiscoveryError(
            CausalDiscoveryError::TensorError(CausalTensorError::InvalidParameter(_))
        ))
    ));
}
