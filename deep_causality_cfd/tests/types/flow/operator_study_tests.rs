/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The operator-accuracy CfdFlow solver kind: the viscous DEC operator `δd` swept over a resolution
//! ladder reports its (second-order) convergence without marching a field.

use deep_causality_cfd::{CfdFlow, Operator};

#[test]
fn viscous_operator_converges_at_second_order() {
    let report = CfdFlow::operator_study::<f64>("viscous-order")
        .operator(Operator::Viscous)
        .resolutions([16, 32, 64, 128])
        .run()
        .expect("operator study runs");

    let errors = report
        .series("operator_error")
        .expect("operator_error series");
    let orders = report
        .series("convergence_order")
        .expect("convergence_order series");

    assert_eq!(errors.len(), 4, "one error per resolution");
    assert_eq!(orders.len(), 3, "one order between each consecutive pair");

    // The discrete δd reproduces the eigenvalue to O(h²): the error shrinks monotonically and the
    // observed order sits near 2.
    for w in errors.windows(2) {
        assert!(w[1] < w[0], "error decreases with resolution: {errors:?}");
    }
    for &order in orders {
        assert!(
            (order - 2.0).abs() < 0.25,
            "viscous operator order {order} is not near 2: {orders:?}"
        );
    }
}

#[test]
fn operator_study_requires_at_least_two_resolutions() {
    let result = CfdFlow::operator_study::<f64>("too-few")
        .resolutions([16])
        .run();
    assert!(result.is_err(), "a single resolution has no defined order");
}

/// On `u = (cos x sin y, −sin x cos y)` the diagonal-Hodge `δd` acts with the five-point eigenvalue
/// in each axis, so against the exact factor 2 the relative error is `1 − (sin(h/2)/(h/2))²`.
#[test]
fn the_error_matches_the_closed_form_and_the_order_is_ladder_independent() {
    let ladder = [16usize, 24, 40, 32];
    let report = CfdFlow::operator_study::<f64>("uneven")
        .resolutions(ladder)
        .run()
        .expect("operator study runs");
    let exact: Vec<f64> = ladder
        .iter()
        .map(|&n| {
            let half_h = std::f64::consts::PI / n as f64;
            1.0 - (half_h.sin() / half_h).powi(2)
        })
        .collect();
    let errors = report.series("operator_error").unwrap();
    for (e, x) in errors.iter().zip(&exact) {
        assert!((e - x).abs() < 1e-10, "{e} against {x}");
    }
    let orders = report.series("convergence_order").unwrap();
    assert_eq!(orders.len(), 3);
    for order in orders {
        assert!((order - 2.0).abs() < 0.01, "second order: {orders:?}");
    }
}

#[test]
fn a_ladder_without_a_defined_order_is_refused() {
    let run = |ladder: [usize; 2]| {
        CfdFlow::operator_study::<f64>("bad")
            .resolutions(ladder)
            .run()
    };
    assert!(run([16, 16]).is_err(), "equal resolutions");
    assert!(run([1, 16]).is_err(), "one cell carries no wave");
}

#[test]
fn two_resolutions_give_one_order() {
    let report = CfdFlow::operator_study::<f32>("pair")
        .resolutions([8, 16])
        .run()
        .expect("two resolutions define an order");
    let orders = report.series("convergence_order").unwrap();
    assert_eq!(orders.len(), 1);
    assert!((orders[0] - 2.0).abs() < 0.05, "{orders:?}");
}
