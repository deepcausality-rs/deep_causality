/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The schema-agnostic keyed lookup table (`weather-table-consumption`): value-bracketed linear
//! interpolation over sorted-unique keyed rows, with duplicate-key rejection and a clamp marker.
//! Column vectors here stand in for the weather dispersion columns (onset, exit, dwell, …) the M5
//! example binds; the keys mirror the committed table's run order (0, +20, −25, −40, −5, +5).

use deep_causality_cfd::{CfdScalar, KeyedTable};
use deep_causality_num::Float106;

/// Rows in the committed weather table's run order (not temperature order), with three stand-in
/// numeric columns per key.
fn run_order_rows() -> Vec<(f64, Vec<f64>)> {
    vec![
        (0.0, vec![10.0, 20.0, 5.0]),
        (20.0, vec![12.0, 24.0, 6.0]),
        (-25.0, vec![6.0, 14.0, 3.0]),
        (-40.0, vec![4.0, 11.0, 2.0]),
        (-5.0, vec![9.0, 18.0, 4.5]),
        (5.0, vec![11.0, 22.0, 5.5]),
    ]
}

#[test]
fn rows_are_sorted_ascending_by_key_after_load() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    let keys: Vec<f64> = table.rows().iter().map(|(k, _)| *k).collect();
    assert_eq!(keys, vec![-40.0, -25.0, -5.0, 0.0, 5.0, 20.0]);
    // The columns travel with their key: the −40 row keeps its own values after the sort.
    assert_eq!(table.rows()[0].1, vec![4.0, 11.0, 2.0]);
}

#[test]
fn a_mid_range_key_interpolates_its_true_value_neighbors() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    // dT = −15 must bracket the −25 and −5 rows (indices 1 and 2 after sorting), never file-order
    // neighbors.
    let r = table.interpolate(-15.0);
    assert!(!r.clamped());
    assert_eq!(r.lower(), 1);
    assert_eq!(r.upper(), 2);
    // Halfway between −25 and −5: every column is the midpoint of its bracketing values.
    assert_eq!(r.values(), &[7.5, 16.0, 3.75]);
    // And every interpolated column lies between its bracketing values.
    for (j, v) in r.values().iter().enumerate() {
        let lo = table.rows()[1].1[j];
        let hi = table.rows()[2].1[j];
        assert!(*v >= lo.min(hi) && *v <= lo.max(hi));
    }
}

#[test]
fn an_exact_interior_key_returns_that_row_unclamped() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    let r = table.interpolate(-5.0);
    assert!(!r.clamped());
    assert_eq!(r.values(), &[9.0, 18.0, 4.5]);
}

#[test]
fn a_key_below_the_range_clamps_to_the_first_row_with_the_marker() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    // dT = −60 is below the −40 K row: clamp to it, marker set.
    let r = table.interpolate(-60.0);
    assert!(r.clamped());
    assert_eq!(r.lower(), 0);
    assert_eq!(r.upper(), 0);
    assert_eq!(r.values(), &[4.0, 11.0, 2.0]);
}

#[test]
fn a_key_above_the_range_clamps_to_the_last_row_with_the_marker() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    let r = table.interpolate(30.0);
    assert!(r.clamped());
    assert_eq!(r.lower(), 5);
    assert_eq!(r.upper(), 5);
    assert_eq!(r.values(), &[12.0, 24.0, 6.0]);
}

#[test]
fn an_exact_end_key_is_not_clamped() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    let low = table.interpolate(-40.0);
    assert!(
        !low.clamped(),
        "the exact lowest key is a boundary, not a clamp"
    );
    assert_eq!(low.values(), &[4.0, 11.0, 2.0]);
    let high = table.interpolate(20.0);
    assert!(!high.clamped());
    assert_eq!(high.values(), &[12.0, 24.0, 6.0]);
}

#[test]
fn duplicate_keys_are_rejected() {
    let rows = vec![(1.0, vec![1.0]), (2.0, vec![2.0]), (1.0, vec![3.0])];
    let err = KeyedTable::new(rows).expect_err("duplicate key rejected");
    assert!(
        format!("{err:?}").contains("duplicate"),
        "names the duplicate: {err:?}"
    );
}

#[test]
fn an_empty_table_is_rejected() {
    assert!(KeyedTable::<f64>::new(Vec::new()).is_err());
}

#[test]
fn ragged_rows_are_rejected() {
    let rows = vec![(0.0, vec![1.0, 2.0]), (1.0, vec![3.0])];
    assert!(
        KeyedTable::new(rows).is_err(),
        "inconsistent column counts rejected"
    );
}

#[test]
fn len_and_is_empty_report_the_row_count() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    assert_eq!(table.len(), 6);
    assert!(!table.is_empty());
}

#[test]
fn a_key_between_two_rows_weights_them_by_distance() {
    // −20 lies a quarter of the way from −25 to −5: [6, 14, 3] + ¼·[3, 4, 1.5].
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    let r = table.interpolate(-20.0);
    assert_eq!((r.lower(), r.upper()), (1, 2));
    assert_eq!(r.values(), &[6.75, 15.0, 3.375]);
}

#[test]
fn interpolation_reproduces_a_linear_column_in_every_scalar_type() {
    fn check<R: CfdScalar>(tol: f64) {
        let lift = |v: f64| R::from_f64(v).expect("a finite f64 lifts into R");
        let line = |x: f64| lift(3.0) - lift(0.7) * lift(x);
        let rows = [4.0, -1.0, 0.5, 10.0].map(|k| (lift(k), vec![line(k)]));
        let table = KeyedTable::new(rows.to_vec()).expect("valid table");
        for x in [-0.9, 0.0, 0.6, 3.9, 4.1, 9.99] {
            let got = table.interpolate(lift(x)).values()[0];
            assert!((got - line(x)).abs() < lift(tol), "{got} at {x}");
        }
    }
    check::<f32>(2e-6);
    check::<f64>(4e-15);
    check::<Float106>(1e-29);
}

#[test]
fn a_tabulated_key_returns_its_row_to_the_last_bit() {
    // 1e16 + (1 − 1e16) rounds to 0, so an interpolated end point would lose the value 1.
    let rows = vec![(0.0, vec![1e16]), (1.0, vec![1.0]), (2.0, vec![5.0])];
    let table = KeyedTable::new(rows).expect("valid table");
    let r = table.interpolate(1.0);
    assert_eq!(r.values(), &[1.0]);
    assert!(!r.clamped());
}

#[test]
fn non_finite_rows_are_rejected() {
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(KeyedTable::new(vec![(bad, vec![1.0])]).is_err(), "key");
        let rows = vec![(0.0, vec![1.0, 2.0]), (1.0, vec![3.0, bad])];
        assert!(KeyedTable::new(rows).is_err(), "column value {bad}");
    }
}

#[test]
#[should_panic(expected = "key must not be NaN")]
fn a_nan_key_panics() {
    let table = KeyedTable::new(run_order_rows()).expect("valid table");
    table.interpolate(f64::NAN);
}

#[test]
fn neighbouring_rows_with_an_overflowing_difference_are_rejected() {
    let max = f64::MAX;
    let table = |k: [f64; 2], v: [f64; 2]| {
        KeyedTable::new(vec![(k[0], vec![0.0, v[0]]), (k[1], vec![0.0, v[1]])])
    };
    assert!(table([0.0, 1.0], [-max, max]).is_err(), "columns");
    assert!(table([-max, max], [1.0, 3.0]).is_err(), "keys");
    let wide = table([0.0, 1.0], [-0.25 * max, 0.25 * max]).unwrap();
    assert_eq!(wide.interpolate(0.5).values(), &[0.0, 0.0]);
}
