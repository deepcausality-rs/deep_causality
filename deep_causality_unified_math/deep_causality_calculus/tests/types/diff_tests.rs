/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_calculus::{Diff, DifferentiableArrow, Scalar};
use deep_causality_haft::{Arrow, Lift};
use deep_causality_num::Float106;
use deep_causality_num_dual::Dual;

struct Square;
impl DifferentiableArrow for Square {
    fn run<S: Scalar>(&self, x: S) -> S {
        x * x
    }
}
// Value view: the model is also a concrete Arrow<f64, f64>.
impl Arrow for Square {
    type In = f64;
    type Out = f64;
    fn run(&self, x: f64) -> f64 {
        DifferentiableArrow::run(self, x)
    }
}

#[test]
fn test_model_is_a_plain_arrow() {
    assert_eq!(Arrow::run(&Square, 3.0_f64), 9.0);
}

#[test]
fn test_diff_is_a_concrete_dual_arrow() {
    let d: Diff<Square, f64> = Diff::new(Square);
    let y = d.run(Dual::variable(3.0)); // x² and its derivative at 3
    assert_eq!(y.value(), 9.0);
    assert_eq!(y.derivative(), 6.0);
}

#[test]
fn test_diff_composes_with_the_strength_algebra() {
    // Diff<Square> ∘ negate  ⇒  d/dx (−x²) = −2x; at x = 3 → −6.
    let pipeline = Diff::<Square, f64>::new(Square).compose(Lift::new(|d: Dual<f64>| -d));
    let y = pipeline.run(Dual::variable(3.0));
    assert_eq!(y.value(), -9.0);
    assert_eq!(y.derivative(), -6.0);
}

struct Sine;
impl DifferentiableArrow for Sine {
    fn run<S: Scalar>(&self, x: S) -> S {
        x.sin()
    }
}

/// `sin(x²)`: the composite model, square first.
struct SineOfSquare;
impl DifferentiableArrow for SineOfSquare {
    fn run<S: Scalar>(&self, x: S) -> S {
        Sine.run(DifferentiableArrow::run(&Square, x))
    }
}

struct Identity;
impl DifferentiableArrow for Identity {
    fn run<S: Scalar>(&self, x: S) -> S {
        x
    }
}

fn assert_chain_rule<R: Scalar + core::fmt::Debug>() {
    let lift = |x: f64| R::from_f64(x).expect("finite literal");
    let (x, tangent) = (lift(1.25), lift(-3.0));
    let input = Dual::new(x, tangent);

    // Functor law: D(g ∘ f) = D(g) ∘ D(f).
    let whole = Diff::<SineOfSquare, R>::new(SineOfSquare).run(input);
    let stages = Diff::<Square, R>::new(Square)
        .compose(Diff::<Sine, R>::new(Sine))
        .run(input);
    assert_eq!(whole.value(), stages.value());
    assert_eq!(whole.derivative(), stages.derivative());

    // Chain rule: the tangent ẋ is carried to cos(x²)·2x·ẋ. The tolerance covers the rounding of a
    // few operations on terms up to 7.5 in size.
    let want = (x * x).cos() * lift(2.0) * x * tangent;
    let tol = lift(16.0) * R::epsilon();
    assert!((stages.value() - (x * x).sin()).abs() < tol);
    assert!((stages.derivative() - want).abs() < tol);
}

#[test]
fn test_diff_preserves_composition() {
    assert_chain_rule::<f32>();
    assert_chain_rule::<f64>();
    assert_chain_rule::<Float106>();
}

#[test]
fn test_diff_preserves_identity() {
    let y = Diff::<Identity, f64>::new(Identity).run(Dual::new(1.25, -3.0));
    assert_eq!(y.value(), 1.25);
    assert_eq!(y.derivative(), -3.0);
}
