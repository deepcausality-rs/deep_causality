/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Values and symmetries of the mRMR selection. The expected values come from evaluating the
//! definition in exact rational arithmetic: relevance `F = (n - 2) r² / (1 - r²)` against the
//! target, divided by the mean `|r|` with the features selected so far, and every score divided by
//! the largest.

use deep_causality_algebra::RealField;
use deep_causality_algorithms::mrmr::{MrmrError, MrmrResult, mrmr_features_selector};
use deep_causality_num::{BFloat16, Float106, FromPrimitive, lift};
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::CausalTensor;

/// Four features and the target, by column.
const COLUMNS: [[f64; 8]; 5] = [
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
    [2.0, 1.0, 4.0, 3.0, 6.0, 5.0, 8.0, 9.0],
    [5.0, 3.0, 8.0, 1.0, 9.0, 2.0, 7.0, 4.0],
    [1.0, 4.0, 2.0, 8.0, 5.0, 7.0, 3.0, 6.0],
    [3.0, 4.0, 8.0, 9.0, 9.0, 15.0, 14.0, 17.0],
];
const TARGET: usize = 4;
const SELECTION: [(usize, f64); 4] = [
    (0, 1.0),
    (1, 0.225_861_840_601_384_37),
    (3, 0.067_738_388_160_306_07),
    (2, 0.001_231_490_404_674_190_4),
];

fn table<T: Clone>(columns: &[Vec<T>]) -> CausalTensor<T> {
    let rows = columns[0].len();
    let cells = (0..rows)
        .flat_map(|row| columns.iter().map(move |column| column[row].clone()))
        .collect();
    CausalTensor::new(cells, vec![rows, columns.len()]).expect("columns of equal length")
}

fn columns<T: RealField + FromPrimitive>() -> Vec<Vec<T>> {
    COLUMNS
        .iter()
        .map(|column| column.iter().map(|&v| lift::<T>(v)).collect())
        .collect()
}

fn select<T>(columns: &[Vec<T>], num_features: usize) -> MrmrResult
where
    T: RealField + FromPrimitive + MaybeParallel,
{
    mrmr_features_selector::<T, T>(&table(columns), num_features, TARGET).expect("a selection")
}

fn assert_selection(actual: &MrmrResult, expected: &[(usize, f64)], tolerance: f64) {
    assert_eq!(actual.len(), expected.len());
    for (&(index, score), &(expected_index, expected_score)) in actual.iter().zip(expected) {
        assert_eq!(index, expected_index, "{actual:?}");
        assert!(
            (score - expected_score).abs() <= tolerance * expected_score,
            "feature {index}: {score} vs {expected_score}"
        );
    }
}

#[test]
fn test_selection_order_and_scores() {
    assert_selection(&select(&columns::<f64>(), 4), &SELECTION, 1e-12);
    assert_selection(&select(&columns::<Float106>(), 4), &SELECTION, 1e-12);
    assert_selection(&select(&columns::<f32>(), 4), &SELECTION, 1e-4);
}

#[test]
fn test_fewer_features_are_a_prefix_of_more() {
    for count in 1..=4 {
        let selected = select(&columns::<f64>(), count);
        assert_selection(&selected, &SELECTION[..count], 1e-12);
    }
}

#[test]
fn test_missing_cells_are_deleted_pairwise() {
    let mut optional: Vec<Vec<Option<f64>>> = columns::<f64>()
        .into_iter()
        .map(|column| column.into_iter().map(Some).collect())
        .collect();
    let mut with_nan = columns::<f64>();
    for (column, row) in [(0, 2), (1, 5), (2, 0), (TARGET, 6)] {
        optional[column][row] = None;
        with_nan[column][row] = f64::NAN;
    }
    let result = mrmr_features_selector::<_, f64>(&table(&optional), 4, TARGET).unwrap();
    let expected = [
        (0, 1.0),
        (1, 0.370_760_249_150_422_3),
        (3, 0.158_466_827_629_793_25),
        (2, 0.004_408_946_390_515_211),
    ];
    assert_selection(&result, &expected, 1e-12);
    // `NaN` in a plain column means the same as `None`.
    assert_eq!(select(&with_nan, 4), result);
}

#[test]
fn test_a_complete_optional_table_gives_the_plain_result() {
    let optional: Vec<Vec<Option<f64>>> = columns::<f64>()
        .into_iter()
        .map(|column| column.into_iter().map(Some).collect())
        .collect();
    let result = mrmr_features_selector::<_, f64>(&table(&optional), 4, TARGET).unwrap();
    assert_eq!(result, select(&columns::<f64>(), 4));
}

/// Correlation changes only its sign under an affine map, and the scores use `|r|`.
#[test]
fn test_affine_maps_of_a_column_change_nothing() {
    for column in 0..COLUMNS.len() {
        for (scale, offset) in [(2.5, 0.0), (1e-6, 3.0), (1e6, -1e7), (-4.0, 11.0)] {
            let mut mapped = columns::<f64>();
            for value in &mut mapped[column] {
                *value = scale * *value + offset;
            }
            assert_selection(&select(&mapped, 4), &SELECTION, 1e-9);
        }
    }
}

#[test]
fn test_row_order_changes_nothing_and_column_order_renames_the_features() {
    let mut rotated = columns::<f64>();
    for column in &mut rotated {
        column.rotate_left(3);
    }
    assert_selection(&select(&rotated, 4), &SELECTION, 1e-12);

    // Column `c` of the reversed table is column `4 - c`; the target moves to column 0.
    let mut reversed = columns::<f64>();
    reversed.reverse();
    let result = mrmr_features_selector::<f64, f64>(&table(&reversed), 4, 0).unwrap();
    let expected = SELECTION.map(|(index, score)| (4 - index, score));
    assert_selection(&result, &expected, 1e-12);
}

/// A feature that is an affine image of the target is a perfect one in every scalar type, whatever
/// its correlation rounds to. Feature 0 is a disturbed copy of the target.
#[test]
fn test_a_perfect_feature_scores_the_same_at_every_scalar() {
    fn check<T>(slope: f64, offset: f64)
    where
        T: RealField + FromPrimitive + MaybeParallel,
    {
        let lift_all = |values: Vec<f64>| -> Vec<T> { values.into_iter().map(lift).collect() };
        let target: Vec<f64> = (0..12).map(|i| f64::from(i * i % 13)).collect();
        let near = target
            .iter()
            .enumerate()
            .map(|(i, v)| v + if i % 2 == 0 { 1.5 } else { -1.5 })
            .collect();
        let perfect: Vec<T> = target
            .iter()
            .map(|&v| lift::<T>(v) * lift::<T>(slope) + lift::<T>(offset))
            .collect();
        let columns = [lift_all(near), perfect, lift_all(target)];
        let result = mrmr_features_selector::<T, T>(&table(&columns), 2, 2).unwrap();
        assert_eq!(result.features()[0], (1, 1.0));
        // F of feature 0 is below 1e3 and that of the perfect one is at least 1e12.
        let (index, score) = result.features()[1];
        assert_eq!(index, 0);
        assert!(score > 0.0 && score < 1e-9, "{score}");
    }
    for (slope, offset) in [
        (3.0, 0.1),
        (0.7, 1.3),
        (-1.9, 5.7),
        (0.013, 0.0),
        (11.3, 2.9),
    ] {
        check::<f64>(slope, offset);
        check::<f32>(slope, offset);
        check::<Float106>(slope, offset);
    }
    check::<BFloat16>(0.5, 0.0);
}

/// On a long sample the F-statistic of a nearly perfect correlation passes 1e12. The features are
/// still taken in the order of their correlation with the target.
#[test]
fn test_nearly_perfect_features_keep_their_order_on_a_long_sample() {
    let target: Vec<f64> = (0..4000).map(f64::from).collect();
    // A disturbance d leaves 1 - r² = 12 d² / 4000²: 1.9e-9 and 1.2e-9, with F at 2.1e12 and
    // 3.3e12.
    let disturbed = |d: f64| -> Vec<f64> {
        let signs = [1.0, -1.0, -1.0, 1.0];
        let rows = target.iter().enumerate();
        rows.map(|(i, v)| v + d * signs[i % 4]).collect()
    };
    let perfect = target.iter().map(|v| 2.0 * v + 1.0).collect();
    let columns = [disturbed(0.05), disturbed(0.04), perfect, target.clone()];
    let result = mrmr_features_selector::<f64, f64>(&table(&columns), 3, 3).unwrap();
    let order: Vec<usize> = result.iter().map(|&(index, _)| index).collect();
    assert_eq!(order, [2, 1, 0], "{result:?}");
}

/// When several candidates fail, the error names the first of them in column order.
#[test]
fn test_the_first_failing_candidate_is_reported() {
    let mut constant = columns::<f64>();
    constant[1] = vec![4.0; 8];
    constant[2] = vec![7.0; 8];
    let result = mrmr_features_selector::<f64, f64>(&table(&constant), 2, TARGET);
    match result {
        Err(MrmrError::FeatureScoreError(message)) => {
            assert!(message.contains("feature 1 is NaN"), "{message}");
        }
        other => panic!("expected FeatureScoreError, got {other:?}"),
    }
}
