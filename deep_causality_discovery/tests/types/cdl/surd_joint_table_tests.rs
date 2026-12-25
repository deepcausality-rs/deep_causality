/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The SURD pipeline against closed forms. The tables hold every combination of the sources
//! equally often, so each information quantity is known exactly.

use deep_causality_algorithms::feature_selection::mrmr::MrmrResult;
use deep_causality_discovery::{
    CDL, CdlBuilder, CdlConfigBuilder, CdlEffect, CdlError, CdlWarning, MaxOrder,
    OptionNoneDataCleaner, Precision, PreprocessError, SurdAnalyzeConfig, SurdFeatures,
    SurdLoaderConfig, SurdResults,
};
use deep_causality_num::{BFloat16, Float106};
use deep_causality_tempfile::NamedTempFile;
use deep_causality_tensor::CausalTensor;
use std::fmt::Debug;
use std::io::Write;

fn write_csv(content: &str) -> NamedTempFile {
    let mut f = NamedTempFile::with_suffix(".csv").unwrap();
    f.write_all(content.as_bytes()).unwrap();
    f
}

fn config<T>(
    file: &NamedTempFile,
    target: usize,
    features: usize,
    bins: usize,
) -> Result<SurdLoaderConfig<T>, CdlError> {
    CdlConfigBuilder::build_surd_config::<T>()
        .with_path(file.path().to_str().unwrap())
        .with_target_index(target)
        .with_num_features(features)
        .with_num_bins(bins)
        .with_max_order(MaxOrder::Max)
        .with_analyze(SurdAnalyzeConfig::default())
        .build()
}

/// Runs the pipeline with every column except the last, the target, as a feature.
///
/// The features are set here in file order, because mRMR refuses features without any
/// correlation, and the balanced tables hold only those.
fn discover<T: Precision + Debug + 'static>(
    csv: &str,
    bins: usize,
) -> CdlEffect<CDL<SurdResults<T>>> {
    let file = write_csv(csv);
    let features = csv.lines().next().unwrap().split(',').count() - 1;
    let state = CdlBuilder::build_surd(&config::<T>(&file, features, features, bins).unwrap())
        .surd_load_input()
        .clean_data(OptionNoneDataCleaner)
        .inner
        .unwrap()
        .state;
    let rows = state.records_count;
    let cell = |row: usize, column: usize| *state.tensor.get(&[row, column]).unwrap();
    let selected = (0..rows).flat_map(|r| (0..features).map(move |c| (r, c)));
    let mut variables = vec![state.column_names[features].clone()];
    variables.extend_from_slice(&state.column_names[..features]);
    CDL {
        state: SurdFeatures {
            tensor: CausalTensor::new(
                selected.map(|(r, c)| cell(r, c)).collect(),
                vec![rows, features],
            )
            .unwrap(),
            target: (0..rows).map(|r| cell(r, features)).collect(),
            variables,
            selection_result: MrmrResult::new((0..features).map(|c| (c, 1.0)).collect()),
            records_count: rows,
            config: state.config,
        },
    }
    .surd_discover()
}

/// Every combination of two binary sources, four times, with the target in the last column.
fn table(target: fn(u8, u8) -> u8) -> String {
    let mut csv = String::from("x,y,t\n");
    for _ in 0..4 {
        for (x, y) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            csv.push_str(&format!("{x},{y},{}\n", target(x, y)));
        }
    }
    csv
}

/// Returns `[unique x, unique y, redundant, synergistic, leak]`.
fn decompose<T: Precision + Debug + 'static>(csv: &str) -> [f64; 5] {
    let effect = discover::<T>(csv, 2);
    assert!(effect.warnings.entries.is_empty());
    let state = effect.inner.unwrap().state;
    assert_eq!(state.variables[0], "t");
    let axis = |name: &str| state.variables.iter().position(|v| v == name).unwrap();
    let redundant = state.surd_result.redundant_info();
    // SURD lists no entry for a quantity that is zero.
    let f = |v: Option<&T>| v.map_or(0.0, |v| v.to_f64().unwrap());
    [
        f(redundant.get(&vec![axis("x")])),
        f(redundant.get(&vec![axis("y")])),
        f(redundant.get(&vec![1, 2])),
        f(state.surd_result.synergistic_info().get(&vec![1, 2])),
        state.surd_result.info_leak().to_f64().unwrap(),
    ]
}

fn assert_close(actual: &[f64], expected: &[f64], tolerance: f64) {
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() <= tolerance, "{actual:?}, not {expected:?}");
    }
}

fn check_closed_forms<T: Precision + Debug + 'static>(tolerance: f64) {
    // A copy of one source: that source alone holds the one bit of the target.
    let copy_x = decompose::<T>(&table(|x, _| x));
    assert_close(&copy_x, &[1.0, 0.0, 0.0, 0.0, 0.0], tolerance);
    let copy_y = decompose::<T>(&table(|_, y| y));
    assert_close(&copy_y, &[0.0, 1.0, 0.0, 0.0, 0.0], tolerance);
    // Exclusive or: only both sources together hold the bit.
    let xor = decompose::<T>(&table(|x, y| x ^ y));
    assert_close(&xor, &[0.0, 0.0, 0.0, 1.0, 0.0], tolerance);
}

#[test]
fn test_surd_attributes_the_target_to_its_sources() {
    check_closed_forms::<f64>(1e-12);
    check_closed_forms::<f32>(1e-5);
    check_closed_forms::<Float106>(1e-12);
    check_closed_forms::<BFloat16>(0.05);
}

/// A target that equals its only source has the entropy of the discretized column as unique
/// information.
fn entropy_of_copy(values: &[f64], bins: usize) -> f64 {
    let mut csv = String::from("x,t\n");
    for v in values {
        csv.push_str(&format!("{v},{v}\n"));
    }
    let state = discover::<f64>(&csv, bins).inner.unwrap().state;
    state.surd_result.redundant_info()[&vec![1]]
}

#[test]
fn test_surd_bins_a_continuous_column_by_equal_width() {
    // Two bins of equal width hold seven values and one value. Equal frequency would give 1 bit.
    let values = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 100.0];
    let expected = -(7.0 / 8.0 * f64::log2(7.0 / 8.0) + 1.0 / 8.0 * f64::log2(1.0 / 8.0));
    assert_close(&[entropy_of_copy(&values, 2)], &[expected], 1e-12);
}

#[test]
fn test_surd_keeps_the_values_of_a_column_with_few_levels() {
    // Three bins of equal width would join 0 and 1.
    let values = [0.0, 1.0, 100.0, 0.0, 1.0, 100.0];
    assert_close(&[entropy_of_copy(&values, 3)], &[f64::log2(3.0)], 1e-12);
}

#[test]
fn test_surd_leaves_out_rows_with_a_missing_value() {
    let mut csv = table(|x, _| x);
    csv.push_str("NaN,1,1\n0,NaN,1\n0,0,NaN\n");
    let effect = discover::<f64>(&csv, 2);
    assert_eq!(
        effect.warnings.entries,
        [CdlWarning::DataIssue(
            "SURD left out 3 of 19 rows with a missing value".to_string()
        )]
    );
    let state = effect.inner.unwrap().state;
    let x = state.variables.iter().position(|v| v == "x").unwrap();
    assert_close(
        &[state.surd_result.redundant_info()[&vec![x]]],
        &[1.0],
        1e-12,
    );
}

#[test]
fn test_surd_warns_about_too_few_rows() {
    // Eight cells for four rows; `decompose` covers eight cells for sixteen rows.
    let effect = discover::<f64>("x,y,t\n0,0,0\n0,1,1\n1,0,1\n1,1,0\n", 2);
    match effect.warnings.entries.as_slice() {
        [CdlWarning::DataIssue(m)] => {
            assert!(
                m.starts_with("4 rows are too few for 8 combinations"),
                "{m}"
            )
        }
        other => panic!("expected one warning, got {other:?}"),
    }
    // As many cells as rows is accepted: the source and the target have two states each.
    let effect = discover::<f64>("x,t\n0,0\n1,1\n0,0\n1,1\n", 2);
    assert!(effect.inner.is_ok() && effect.warnings.entries.is_empty());
}

#[test]
fn test_surd_refuses_a_table_without_a_complete_row() {
    let effect = discover::<f64>("x,y,t\n1,NaN,1\nNaN,2,3\n4,5,NaN\n", 2);
    match effect.inner.map(|_| ()) {
        Err(CdlError::PreprocessError(PreprocessError::BinningError(m))) => {
            assert!(m.starts_with("no row has a value"), "{m}")
        }
        other => panic!("expected a BinningError, got {other:?}"),
    }
}

#[test]
fn test_surd_refuses_an_infinite_value() {
    let effect = discover::<f64>("x,t\n0,0\ninf,1\n1,1\n", 2);
    match effect.inner.map(|_| ()) {
        Err(CdlError::PreprocessError(PreprocessError::BinningError(m))) => {
            assert!(m.contains("infinite"), "{m}")
        }
        other => panic!("expected a BinningError, got {other:?}"),
    }
}

#[test]
fn test_surd_config_needs_two_bins() {
    let file = write_csv("x,t\n0,0\n1,1\n");
    assert_eq!(config::<f64>(&file, 1, 1, 2).unwrap().num_bins(), 2);
    for bins in [0, 1] {
        assert!(matches!(
            config::<f64>(&file, 1, 1, bins),
            Err(CdlError::PreprocessError(PreprocessError::ConfigError(_)))
        ));
    }
}

fn report(csv: &str, analyze: SurdAnalyzeConfig, has_header: bool) -> String {
    let file = write_csv(csv);
    let config = CdlConfigBuilder::build_surd_config::<f64>()
        .with_path(file.path().to_str().unwrap())
        .with_target_index(2)
        .with_num_features(2)
        .with_num_bins(2)
        .with_max_order(MaxOrder::Max)
        .with_analyze(analyze)
        .with_csv(deep_causality_discovery::CsvConfig::new(
            has_header,
            b',',
            0,
            None,
            None,
            None,
            vec![],
        ))
        .build()
        .unwrap();
    CdlBuilder::build_surd(&config)
        .surd_load_input()
        .clean_data(OptionNoneDataCleaner)
        .feature_select()
        .surd_discover()
        .surd_analyze()
        .finalize()
        .inner
        .unwrap()
        .to_string()
}

#[test]
fn test_surd_report_names_the_columns_and_applies_the_thresholds() {
    // One more row, so that the sources are not exactly uncorrelated and mRMR accepts them.
    let csv = table(|_, y| y) + "0,0,0\n";
    let text = report(&csv, SurdAnalyzeConfig::default(), true);
    assert!(text.contains("Target: t\n"), "{text}");
    assert!(
        text.contains("Strong unique influence from {y}: 0.9"),
        "{text}"
    );
    // The same result below a higher threshold.
    let text = report(&csv, SurdAnalyzeConfig::new(2.0, 2.0, 2.0), true);
    assert!(
        text.contains("No strong unique influences found above threshold."),
        "{text}"
    );
    // Without a header the columns carry their position in the file.
    let rows = csv.trim_start_matches("x,y,t\n");
    let text = report(rows, SurdAnalyzeConfig::default(), false);
    assert!(text.contains("Target: column 2\n"), "{text}");
    assert!(text.contains("influence from {column 1}: 0.9"), "{text}");
}
