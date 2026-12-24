/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::ops::{Add, Mul};
use deep_causality_algebra::Real;
use deep_causality_calculus::{EndoArrow, Euler, Rk4, Scalar};
use deep_causality_haft::Arrow;
use deep_causality_num::Float106;
use deep_causality_num_dual::Dual;
use std::cell::RefCell;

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
fn test_rk4_is_fourth_order() {
    let err = |dt: f64, n: usize| (Rk4::new(dt, |y: &f64| *y).iterate_n(1.0, n) - E).abs();
    let e1 = err(0.1, 10);
    let e2 = err(0.05, 20);
    let ratio = e1 / e2; // ≈ 16 for fourth order
    assert!((10.0..=22.0).contains(&ratio), "ratio {ratio}");
}

#[test]
fn test_rk4_beats_euler_at_fixed_dt() {
    let euler = (Euler::new(0.1_f64, |y: &f64| *y).iterate_n(1.0, 10) - E).abs();
    let rk4 = (Rk4::new(0.1_f64, |y: &f64| *y).iterate_n(1.0, 10) - E).abs();
    assert!(rk4 < euler / 1000.0);
}

#[test]
fn test_accuracy_is_a_type_swap() {
    // Same rate field and call shape; only the stepper differs.
    let by_euler = Euler::new(0.01_f64, |y: &f64| *y).iterate_n(1.0, 100);
    let by_rk4 = Rk4::new(0.01_f64, |y: &f64| *y).iterate_n(1.0, 100);
    assert!((by_rk4 - E).abs() < (by_euler - E).abs());
}

#[test]
fn test_rk4_conserves_harmonic_oscillator_energy() {
    // SHM (x, v) carried in a Dual's two channels: x' = v, v' = −x. Energy x² + v² conserved.
    // The same stepper marches a non-scalar module state.
    let step = Rk4::new(0.01_f64, |s: &Dual<f64>| {
        Dual::new(s.derivative(), -s.value())
    });
    let start = Dual::new(1.0_f64, 0.0); // x = 1, v = 0
    let e0 = start.value().powi(2) + start.derivative().powi(2);
    let end = step.iterate_n(start, 1000);
    let e = end.value().powi(2) + end.derivative().powi(2);
    assert!((e - e0).abs() < 1e-6, "energy drift {}", (e - e0).abs());
}

// ============================================================================
// One step against the Butcher tableau
// ============================================================================

fn assert_linear_step_is_the_taylor_polynomial<R: Scalar + core::fmt::Debug>() {
    // On y' = y one step multiplies y by 1 + h + h²/2 + h³/6 + h⁴/24, the degree-4 Taylor polynomial
    // of eʰ. At h = 1 that is 65/24; at h = −2 it is 1 − 2 + 2 − 4/3 + 2/3 = 1/3.
    for (h, num, den) in [(1.0, 65.0, 24.0), (-2.0, 1.0, 3.0)] {
        let got = Rk4::new(lift::<R>(h), |y: &R| *y).run(R::one());
        let want = lift::<R>(num) / lift(den);
        // Rounding of terms up to 4 in size.
        assert!(
            (got - want).abs() < lift::<R>(16.0) * R::epsilon(),
            "h = {h}: {got:?}, want {want:?}"
        );
    }
}

#[test]
fn test_rk4_linear_step_is_the_taylor_polynomial() {
    assert_linear_step_is_the_taylor_polynomial::<f32>();
    assert_linear_step_is_the_taylor_polynomial::<f64>();
    assert_linear_step_is_the_taylor_polynomial::<Float106>();
}

#[test]
fn test_rk4_stages_and_weights_of_one_nonlinear_step() {
    // y' = y², y = 1, h = 1, by hand from the classical tableau; every stage is exact in binary:
    //   k₁ = 1² = 1
    //   k₂ = (1 + 1/2)² = 2.25
    //   k₃ = (1 + 2.25/2)² = 2.125² = 4.515625
    //   k₄ = (1 + 4.515625)² = 5.515625² = 30.422119140625
    //   y₁ = 1 + (1 + 4.5 + 9.03125 + 30.422119140625)/6 = 1 + 44.953369140625/6
    let seen = RefCell::new(Vec::new());
    let step = Rk4::new(1.0_f64, |y: &f64| {
        seen.borrow_mut().push(*y);
        y * y
    });
    let y1 = step.run(1.0);
    assert_eq!(*seen.borrow(), [1.0, 1.5, 2.125, 5.515625]);
    assert!((y1 - (1.0 + 44.953369140625 / 6.0)).abs() < 1e-14);
}

#[test]
fn test_rk4_is_exact_for_cubic_rates_only() {
    // The state is (t, y) with t' = 1, so the step reduces to Simpson's rule on y'(t).
    // y' = 4t³: (0 + 4·½ + 4)/6 = 1 = y(1).
    // y' = 5t⁴: (0 + 4·5/16 + 5)/6 = 25/24, above y(1) = 1 by 1/24.
    let cubic = Rk4::new(1.0_f64, |s: &Pair<f64>| Pair(1.0, 4.0 * s.0.powi(3)));
    let end = cubic.run(Pair(0.0, 0.0));
    assert!((end.0 - 1.0).abs() < 1e-15);
    assert!((end.1 - 1.0).abs() < 1e-15);
    let quartic = Rk4::new(1.0_f64, |s: &Pair<f64>| Pair(1.0, 5.0 * s.0.powi(4)));
    let end = quartic.run(Pair(0.0, 0.0));
    assert!((end.1 - 25.0 / 24.0).abs() < 1e-15);
}

#[test]
fn test_rk4_step_size_derivative() {
    // d/dh of 1 + h + h²/2 + h³/6 + h⁴/24 is 1 + h + h²/2 + h³/6 = 79/48 at h = 1/2.
    let step = Rk4::new(Dual::variable(0.5_f64), |y: &Dual<f64>| *y);
    let y = step.run(Dual::constant(1.0));
    assert!((y.value() - 633.0 / 384.0).abs() < 1e-15);
    assert!((y.derivative() - 79.0 / 48.0).abs() < 1e-15);
}

// ============================================================================
// Coupled and non-autonomous systems against closed forms
// ============================================================================

#[test]
fn test_rk4_harmonic_oscillator_phase() {
    // x' = v, v' = −x from (1, 0): x = cos t, v = −sin t. Energy is blind to the direction of
    // rotation; the phase is not.
    let step = Rk4::new(0.01_f64, |s: &Pair<f64>| Pair(s.1, -s.0));
    let end = step.iterate_n(Pair(1.0, 0.0), 200);
    // Phase error t·h⁴/120 ≈ 1.7e-10 at t = 2.
    assert!((end.0 - 2.0_f64.cos()).abs() < 1e-9);
    assert!((end.1 + 2.0_f64.sin()).abs() < 1e-9);
}

/// Error at `t = 1` on `s' = A·s`, `A = [[−1, 3], [0, −2]]`, `s₀ = (2, 1)`, in the first component.
///
/// Closed form: `x(t) = (x₀ + 3y₀)e⁻ᵗ − 3y₀e⁻²ᵗ`.
fn non_normal_error<R: Scalar>(n: usize) -> R {
    let exact = lift::<R>(5.0) * lift::<R>(-1.0).exp() - lift::<R>(3.0) * lift::<R>(-2.0).exp();
    let step = Rk4::new(lift::<R>(1.0) / lift(n as f64), |s: &Pair<R>| {
        Pair(-s.0 + lift::<R>(3.0) * s.1, lift::<R>(-2.0) * s.1)
    });
    (step.iterate_n(Pair(lift(2.0), lift(1.0)), n).0 - exact).abs()
}

/// Error at `t = 1` on the non-autonomous, nonlinear `y' = −2t·y²`, `y(0) = 1`, carried as the
/// state `(t, y)`. Closed form: `y(t) = 1/(1 + t²)`, so `y(1) = 1/2`.
fn non_autonomous_error<R: Scalar>(n: usize) -> R {
    let step = Rk4::new(lift::<R>(1.0) / lift(n as f64), |s: &Pair<R>| {
        Pair(R::one(), lift::<R>(-2.0) * s.0 * s.1 * s.1)
    });
    (step.iterate_n(Pair(R::zero(), R::one()), n).1 - lift(0.5)).abs()
}

#[test]
fn test_rk4_is_fourth_order_on_a_non_normal_system() {
    // Halving h divides the error by 2⁴, up to an O(h) correction. The f32 run stays coarse, because
    // its error reaches rounding level at n = 16.
    let r = non_normal_error::<f32>(4) / non_normal_error::<f32>(8);
    assert!((14.0..=22.0).contains(&r), "f32 ratio {r}");
    let r = non_normal_error::<f64>(64) / non_normal_error::<f64>(128);
    assert!((15.5..=16.5).contains(&r), "f64 ratio {r}");
    let r = non_normal_error::<Float106>(512) / non_normal_error::<Float106>(1024);
    assert!(
        (r - Float106::from(16.0)).abs() < Float106::from(0.1),
        "Float106 ratio {r:?}"
    );
}

#[test]
fn test_rk4_is_fourth_order_on_a_non_autonomous_nonlinear_rate() {
    let r = non_autonomous_error::<f64>(64) / non_autonomous_error::<f64>(128);
    assert!((15.0..=17.0).contains(&r), "f64 ratio {r}");
    let r = non_autonomous_error::<Float106>(512) / non_autonomous_error::<Float106>(1024);
    assert!(
        (r - Float106::from(16.0)).abs() < Float106::from(0.2),
        "Float106 ratio {r:?}"
    );
}
