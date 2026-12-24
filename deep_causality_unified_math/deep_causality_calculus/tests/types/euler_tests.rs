/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::ops::{Add, Mul};
use deep_causality_algebra::Real;
use deep_causality_calculus::{EndoArrow, Euler, Scalar};
use deep_causality_haft::Arrow;
use deep_causality_num::Float106;

const E: f64 = std::f64::consts::E;

/// A two-component state: a module over `R`, as the steppers require.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair<R>(R, R);

impl<R: Scalar> Add for Pair<R> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Pair(self.0 + o.0, self.1 + o.1)
    }
}

impl<R: Scalar> Mul<R> for Pair<R> {
    type Output = Self;
    fn mul(self, r: R) -> Self {
        Pair(self.0 * r, self.1 * r)
    }
}

fn lift<R: Scalar>(x: f64) -> R {
    R::from_f64(x).expect("finite literal")
}

#[test]
fn test_euler_marches_exponential() {
    // y' = y, y(0) = 1 → e at t = 1.
    let step = Euler::new(1e-4_f64, |y: &f64| *y);
    let y = step.iterate_n(1.0, 10_000);
    assert!((y - E).abs() < 1e-3);
}

#[test]
fn test_euler_is_first_order() {
    let err = |dt: f64, n: usize| (Euler::new(dt, |y: &f64| *y).iterate_n(1.0, n) - E).abs();
    let e1 = err(1e-2, 100); // to t = 1
    let e2 = err(5e-3, 200); // dt/2, to t = 1
    assert!(e2 < e1);
    let ratio = e1 / e2; // ≈ 2 for first order
    assert!((1.6..=2.4).contains(&ratio), "ratio {ratio}");
}

#[test]
fn test_euler_single_step_formula() {
    // One step of y' = y² at y = 3, dt = 0.5: 3 + 9·0.5 = 7.5.
    let step = Euler::new(0.5_f64, |y: &f64| y * y);
    assert!((step.run(3.0) - 7.5).abs() < 1e-12);
}

fn assert_linear_decay_is_geometric<R: Scalar + core::fmt::Debug>() {
    // y' = −2y with dt = 1/4 multiplies y by 1 − 2/4 = 1/2 per step: 3 → 3/16 in four steps, exact
    // in binary.
    let step = Euler::new(lift::<R>(0.25), |y: &R| -(*y + *y));
    assert_eq!(step.iterate_n(lift(3.0), 4), lift(0.1875));
}

#[test]
fn test_euler_linear_decay_is_geometric() {
    assert_linear_decay_is_geometric::<f32>();
    assert_linear_decay_is_geometric::<f64>();
    assert_linear_decay_is_geometric::<Float106>();
}

#[test]
fn test_euler_non_normal_system_single_step() {
    // s' = A·s, A = [[−1, 3], [0, −2]], s = (2, 1): A·s = (1, −2), so s + A·s/4 = (2.25, 0.5).
    let step = Euler::new(0.25_f64, |s: &Pair<f64>| Pair(-s.0 + 3.0 * s.1, -2.0 * s.1));
    assert_eq!(step.run(Pair(2.0, 1.0)), Pair(2.25, 0.5));
}

#[test]
fn test_euler_is_exact_for_constant_rates_only() {
    // The state is (t, y) with t' = 1.
    // y' = 3 gives y(1) = 3 exactly; y' = 2t gives Σ 2·(i·dt)·dt = 1 − dt, short of y(1) = 1 by dt.
    let constant = Euler::new(0.25_f64, |_: &Pair<f64>| Pair(1.0, 3.0));
    assert_eq!(constant.iterate_n(Pair(0.0, 0.0), 4), Pair(1.0, 3.0));
    let linear = Euler::new(0.25_f64, |s: &Pair<f64>| Pair(1.0, 2.0 * s.0));
    assert_eq!(linear.iterate_n(Pair(0.0, 0.0), 4), Pair(1.0, 0.75));
}

/// `error(dt = 1/n) / error(dt = 1/2n)` at `t = 1` on `s' = A·s`, `A = [[−1, 3], [0, −2]]`,
/// `s₀ = (2, 1)`, in the first component.
///
/// Closed form: `x(t) = (x₀ + 3y₀)e⁻ᵗ − 3y₀e⁻²ᵗ`.
fn error_ratio<R: Scalar>(n: usize) -> R {
    let exact = lift::<R>(5.0) * lift::<R>(-1.0).exp() - lift::<R>(3.0) * lift::<R>(-2.0).exp();
    let err = |n: usize| {
        let dt = lift::<R>(1.0) / lift(n as f64);
        let step = Euler::new(dt, |s: &Pair<R>| {
            Pair(-s.0 + lift::<R>(3.0) * s.1, lift::<R>(-2.0) * s.1)
        });
        (step.iterate_n(Pair(lift(2.0), lift(1.0)), n).0 - exact).abs()
    };
    err(n) / err(2 * n)
}

#[test]
fn test_euler_is_first_order_on_a_non_normal_system() {
    // Halving dt halves the error, up to an O(dt) correction.
    let r = error_ratio::<f32>(128);
    assert!((1.9..=2.1).contains(&r), "f32 ratio {r}");
    let r = error_ratio::<f64>(1024);
    assert!((1.99..=2.01).contains(&r), "f64 ratio {r}");
    let r = error_ratio::<Float106>(1024);
    assert!(
        (r - Float106::from(2.0)).abs() < Float106::from(0.01),
        "Float106 ratio {r:?}"
    );
}
