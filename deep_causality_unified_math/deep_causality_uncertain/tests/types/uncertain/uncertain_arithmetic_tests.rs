/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_uncertain::{SampleSession, Uncertain};

#[test]
fn test_uncertain_f64_add() {
    let a = Uncertain::<f64>::point(5.0);
    let b = Uncertain::<f64>::point(3.0);
    let c = a + b;
    assert_eq!(c.sample_from_entropy().unwrap(), 8.0);
}

#[test]
fn test_uncertain_f64_sub() {
    let a = Uncertain::<f64>::point(5.0);
    let b = Uncertain::<f64>::point(3.0);
    let c = a - b;
    assert_eq!(c.sample_from_entropy().unwrap(), 2.0);
}

#[test]
fn test_uncertain_f64_mul() {
    let a = Uncertain::<f64>::point(5.0);
    let b = Uncertain::<f64>::point(3.0);
    let c = a * b;
    assert_eq!(c.sample_from_entropy().unwrap(), 15.0);
}

#[test]
fn test_uncertain_f64_div() {
    let a = Uncertain::<f64>::point(6.0);
    let b = Uncertain::<f64>::point(3.0);
    let c = a / b;
    assert_eq!(c.sample_from_entropy().unwrap(), 2.0);
}

#[test]
fn test_uncertain_f64_neg() {
    let a = Uncertain::<f64>::point(5.0);
    let b = -a;
    assert_eq!(b.sample_from_entropy().unwrap(), -5.0);

    let c = Uncertain::<f64>::point(-10.0);
    let d = -c;
    assert_eq!(d.sample_from_entropy().unwrap(), 10.0);
}

/// Every operator applies to the draws of its operands, left operand first.
#[test]
fn test_operators_act_on_the_draws_of_their_operands() {
    let session = SampleSession::seeded(0x5EED_2026);
    let x = Uncertain::<f64>::normal(5.0, 1.0);
    let y = Uncertain::<f64>::uniform(2.0, 3.0);
    let draw = |u: &Uncertain<f64>, index| u.sample_at(&session, index).expect("draw");

    let zero = Uncertain::<f64>::point(0.0);
    let second = zero * x.clone() + y.clone();
    for index in 0..32 {
        let a = draw(&x, index);
        // `y` behind `x` in the traversal, as in the graphs below.
        let b = draw(&second, index);

        assert_eq!(draw(&(x.clone() + y.clone()), index), a + b);
        assert_eq!(draw(&(x.clone() - y.clone()), index), a - b);
        assert_eq!(draw(&(x.clone() * y.clone()), index), a * b);
        assert_eq!(draw(&(x.clone() / y.clone()), index), a / b);
        assert_eq!(draw(&-x.clone(), index), -a);
        assert_eq!(draw(&(x.clone() / x.clone()), index), 1.0);
    }
}
