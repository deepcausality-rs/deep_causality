/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::Real;
use deep_causality_calculus::{Scalar, quadrature};
use deep_causality_num::{BFloat16, Float106};
use deep_causality_num_dual::Dual;
use std::cell::RefCell;
use std::f64::consts::PI;

fn lift<R: Scalar>(x: f64) -> R {
    R::from_f64(x).expect("finite literal")
}

#[test]
fn test_quadrature_exact_on_cubic() {
    assert!((quadrature(|x: f64| x * x * x, 0.0, 1.0, 2) - 0.25).abs() < 1e-12);
    assert!((quadrature(|x: f64| x * x * x, 0.0, 1.0, 50) - 0.25).abs() < 1e-12);
}

#[test]
fn test_quadrature_odd_and_minimum_panels() {
    // n = 3 → 4; n = 0 and n = 1 → 2. Still exact on a cubic.
    assert!((quadrature(|x: f64| x * x * x, 0.0, 1.0, 3) - 0.25).abs() < 1e-12);
    assert!((quadrature(|x: f64| x * x * x, 0.0, 1.0, 0) - 0.25).abs() < 1e-12);
    assert!((quadrature(|x: f64| x * x * x, 0.0, 1.0, 1) - 0.25).abs() < 1e-12);
}

#[test]
fn test_quadrature_converges_on_sine() {
    assert!((quadrature(|x: f64| x.sin(), 0.0, PI, 100) - 2.0).abs() < 1e-6);
}

#[test]
fn test_quadrature_precision_f32() {
    assert!((quadrature(|x: f32| x * x * x, 0.0, 1.0, 8) - 0.25).abs() < 1e-6);
}

#[test]
fn test_quadrature_leibniz_naturality_over_dual() {
    // I(θ) = ∫₀¹ sin(θ·x) dx = (1 − cos θ)/θ ; dI/dθ falls out of the ε channel.
    let theta0 = 1.3_f64;
    let theta = Dual::variable(theta0);
    let i = quadrature(
        |x: Dual<f64>| (x * theta).sin(),
        Dual::constant(0.0),
        Dual::constant(1.0),
        200,
    );
    let want_value = (1.0 - theta0.cos()) / theta0;
    let want_derivative = (theta0 * theta0.sin() - (1.0 - theta0.cos())) / (theta0 * theta0);
    // The truncation error is of order θ⁴·h⁴/180 ≈ 1e-11 in both parts.
    assert!((i.value() - want_value).abs() < 1e-10);
    assert!((i.derivative() - want_derivative).abs() < 1e-10);
}

// ============================================================================
// Degree of exactness, panel normalisation, order
// ============================================================================
//
// On x⁴ the fourth derivative is the constant 24, so the composite-Simpson error formula
// (b − a)·h⁴/180·f⁗ is an identity: S(h) − ∫ = (b − a)·2h⁴/15. It pins h, and with h the panel count.

fn assert_quartic_error_pins_the_panel_count<R: Scalar + core::fmt::Debug>() {
    // (requested, used): 0 and 1 rise to 2, an odd count rises to the next even count.
    for (n, used) in [
        (0, 2),
        (1, 2),
        (2, 2),
        (3, 4),
        (4, 4),
        (5, 6),
        (6, 6),
        (7, 8),
    ] {
        let h = lift::<R>(1.0) / lift(used as f64);
        let want = lift::<R>(2.0) * h * h * h * h / lift(15.0);
        let got =
            quadrature(|x: R| x * x * x * x, R::zero(), R::one(), n) - lift::<R>(1.0) / lift(5.0);
        // Rounding of a handful of terms of size 1.
        assert!(
            (got - want).abs() < lift::<R>(4.0) * R::epsilon(),
            "n = {n}: error {got:?}, want {want:?}"
        );
    }
}

#[test]
fn test_quadrature_quartic_error_pins_the_panel_count() {
    assert_quartic_error_pins_the_panel_count::<f32>();
    assert_quartic_error_pins_the_panel_count::<f64>();
    assert_quartic_error_pins_the_panel_count::<Float106>();
}

fn assert_exact_through_cubics<R: Scalar + core::fmt::Debug>() {
    // ∫₋₁³ (4x³ − 3x² + 2x − 5) dx = [x⁴ − x³ + x² − 5x]₋₁³ = 48 − 8 = 40.
    let f = |x: R| ((lift::<R>(4.0) * x - lift(3.0)) * x + lift(2.0)) * x - lift(5.0);
    for n in [2, 4, 6, 10] {
        let got = quadrature(f, lift(-1.0), lift(3.0), n);
        // Eight relative ulp: rounding of a sum of at most eleven terms.
        assert!(
            (got - lift(40.0)).abs() < lift::<R>(320.0) * R::epsilon(),
            "n = {n}: {got:?}"
        );
    }
}

#[test]
fn test_quadrature_exact_through_cubics_on_an_asymmetric_interval() {
    assert_exact_through_cubics::<f32>();
    assert_exact_through_cubics::<f64>();
    assert_exact_through_cubics::<Float106>();
}

/// `error(n) / error(2n)` for `∫₁² eˣ dx = e² − e`.
fn error_ratio<R: Scalar>(n: usize) -> R {
    let exact = lift::<R>(2.0).exp() - lift::<R>(1.0).exp();
    let err = |n| (quadrature(|x: R| x.exp(), lift(1.0), lift(2.0), n) - exact).abs();
    err(n) / err(2 * n)
}

#[test]
fn test_quadrature_is_fourth_order() {
    // Halving h divides the error by 2⁴; the correction to 16 is O(h²). The f32 run stays coarse,
    // because its error reaches rounding level at n = 8.
    let r = error_ratio::<f32>(2);
    assert!((15.0..=17.0).contains(&r), "f32 ratio {r}");
    let r = error_ratio::<f64>(16);
    assert!((15.9..=16.1).contains(&r), "f64 ratio {r}");
    let r = error_ratio::<Float106>(64);
    assert!(
        (r - Float106::from(16.0)).abs() < Float106::from(0.01),
        "Float106 ratio {r:?}"
    );
}

// ============================================================================
// Laws of the integral
// ============================================================================

#[test]
fn test_quadrature_reversed_interval_changes_sign() {
    let f = |x: f64| x.exp();
    let forward = quadrature(f, 0.3, 1.7, 12);
    let backward = quadrature(f, 1.7, 0.3, 12);
    assert!(forward > 4.0);
    // Both sums visit the same nodes up to rounding.
    assert!((forward + backward).abs() < 1e-14);
}

#[test]
fn test_quadrature_is_additive_over_adjacent_intervals() {
    // One step size h = 1/8 throughout, so the composite rules agree term by term.
    let f = |x: f64| x.exp();
    let whole = quadrature(f, -0.5, 1.5, 16);
    let left = quadrature(f, -0.5, 0.25, 6);
    let right = quadrature(f, 0.25, 1.5, 10);
    assert!((whole - (left + right)).abs() < 1e-14);
}

#[test]
fn test_quadrature_zero_width_interval_is_zero() {
    assert_eq!(quadrature(|x: f32| x.exp(), 1.3, 1.3, 6), 0.0);
    assert_eq!(quadrature(|x: f64| x.exp(), 1.3, 1.3, 6), 0.0);
    let a = Float106::from(1.3);
    assert_eq!(
        quadrature(|x: Float106| x.exp(), a, a, 6),
        Float106::from(0.0)
    );
}

#[test]
fn test_quadrature_endpoint_derivatives_are_the_integrand() {
    // F(a, b) = ∫ₐᵇ x³ dx has ∂F/∂b = b³ and ∂F/∂a = −a³. The rule is exact on cubics, so the
    // derivative of the rule is the derivative of the integral.
    let cube = |x: Dual<f64>| x * x * x;
    let upper = quadrature(cube, Dual::constant(1.5), Dual::variable(2.0), 6);
    assert!((upper.value() - (16.0 - 5.0625) / 4.0).abs() < 1e-14);
    assert!((upper.derivative() - 8.0).abs() < 1e-13);
    let lower = quadrature(cube, Dual::variable(1.5), Dual::constant(2.0), 6);
    assert!((lower.derivative() + 3.375).abs() < 1e-13);
}

// ============================================================================
// Many panels at low precision
// ============================================================================

#[test]
fn test_quadrature_nodes_stay_evenly_spaced_in_the_interval() {
    // 100 000 panels at f32: every node lies in [1, 2] and within rounding of 1 + i/n.
    let n = 100_000;
    let nodes = RefCell::new(Vec::new());
    let length = quadrature(
        |x: f32| {
            nodes.borrow_mut().push(x);
            1.0
        },
        1.0,
        2.0,
        n,
    );
    assert!((length - 1.0).abs() < 1e-4, "{length}");
    let mut nodes = nodes.into_inner();
    nodes.sort_by(f32::total_cmp);
    assert_eq!(nodes.len(), n + 1);
    for (i, x) in nodes.iter().enumerate() {
        let want = 1.0 + i as f64 / n as f64;
        assert!((1.0..=2.0).contains(x), "node {i} = {x} left the interval");
        assert!((f64::from(*x) - want).abs() < 3e-7, "node {i} = {x}");
    }
}

#[test]
fn test_quadrature_many_panels_f32() {
    // √(1 − x) is undefined above 1, so a node past the upper limit turns the integral into NaN.
    let root = quadrature(|x: f32| (1.0 - x).sqrt(), 0.0, 1.0, 100_000);
    assert!((root - 2.0 / 3.0).abs() < 1e-4, "{root}");
    // ∫₁² x³ dx = 15/4.
    let cubic = quadrature(|x: f32| x * x * x, 1.0, 2.0, 100_000);
    assert!((cubic - 3.75).abs() < 1e-4, "{cubic}");
}

#[test]
fn test_quadrature_nodes_stay_in_the_interval_where_the_step_and_the_index_round() {
    // An 8-bit significand rounds panel indices from 256 on, and the step at almost every count. On
    // [-255, -155] with 276 panels the last unclamped node is -154.
    let real = |x: f32| BFloat16::from_f32_exact(x).expect("a small integer");
    for (a, b) in [(-255.0, -155.0), (255.0, 155.0), (0.0, 1.0), (1.0, 0.0)] {
        let (a, b) = (real(a), real(b));
        let (low, high) = if a < b { (a, b) } else { (b, a) };
        for n in (2..600).step_by(2) {
            quadrature(
                |x: BFloat16| {
                    assert!(
                        low <= x && x <= high,
                        "n = {n}: {x:?} left [{low:?}, {high:?}]"
                    );
                    x
                },
                a,
                b,
                n,
            );
        }
    }
}
