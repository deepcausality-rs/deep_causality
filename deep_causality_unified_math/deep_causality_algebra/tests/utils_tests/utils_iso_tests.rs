/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The fixtures the isomorphism tests rest on. A `should_panic` test proves something only if its
//! fixture is broken in the documented place and sound everywhere else, so both wrappers are
//! checked against the arithmetic of `f64`.

use core::ops::{AddAssign, MulAssign, SubAssign};
use deep_causality_algebra::utils_tests::utils_iso_tests::{BadFieldWrap, FloatWrap};
use deep_causality_algebra::{DivisionAlgebra, Field};

/// Every operator agrees with `f64`. The operands separate the operators from each other, and
/// `7 % 2` from `7 / 2`.
fn assert_arithmetic_of_f64<W>()
where
    W: Field
        + DivisionAlgebra<f64>
        + From<f64>
        + Copy
        + PartialEq
        + core::fmt::Debug
        + AddAssign
        + SubAssign
        + MulAssign,
{
    let w = <W as From<f64>>::from;
    let (a, b) = (w(7.0), w(2.0));

    assert_eq!(a + b, w(9.0));
    assert_eq!(a - b, w(5.0));
    assert_eq!(<W as core::ops::Mul>::mul(a, b), w(14.0));
    assert_eq!(a / b, w(3.5));
    assert_eq!(-a, w(-7.0));
    assert_eq!(<W as core::ops::Mul<f64>>::mul(a, 2.0), w(14.0));

    let assigned = |op: fn(&mut W, W)| {
        let mut x = w(7.0);
        op(&mut x, w(2.0));
        x
    };
    assert_eq!(assigned(|x, y| *x += y), w(9.0));
    assert_eq!(assigned(|x, y| *x -= y), w(5.0));
    assert_eq!(assigned(<W as MulAssign>::mul_assign), w(14.0));
    assert_eq!(assigned(|x, y| *x /= y), w(3.5));
    let mut x = a;
    <W as MulAssign<f64>>::mul_assign(&mut x, 2.0);
    assert_eq!(x, w(14.0));

    assert_eq!(W::zero(), w(0.0));
    assert!(w(0.0).is_zero() && !a.is_zero());
    let mut x = a;
    x.set_zero();
    assert_eq!(x, w(0.0));
    assert_eq!(W::one(), w(1.0));
    assert!(w(1.0).is_one() && !a.is_one());

    assert_eq!(a.norm_sqr(), 49.0);
    assert_eq!(DivisionAlgebra::inverse(&w(4.0)), w(0.25));
}

#[test]
fn float_wrap_has_the_arithmetic_of_f64() {
    assert_arithmetic_of_f64::<FloatWrap>();
}

#[test]
fn bad_field_wrap_has_the_arithmetic_of_f64() {
    assert_arithmetic_of_f64::<BadFieldWrap>();
}

#[test]
fn float_wrap_converts_faithfully_and_conjugates_trivially() {
    assert_eq!(FloatWrap::from(-2.5), FloatWrap(-2.5));
    assert_eq!(f64::from(FloatWrap(-2.5)), -2.5);
    assert_eq!(FloatWrap(-2.5).conjugate(), FloatWrap(-2.5));
}

#[test]
fn bad_field_wrap_is_broken_in_the_conversion_back_and_in_conjugation() {
    assert_eq!(BadFieldWrap::from(-2.5), BadFieldWrap(-2.5));
    assert_eq!(f64::from(BadFieldWrap(-2.5)), -1.5);
    assert_eq!(BadFieldWrap(-2.5).conjugate(), BadFieldWrap(2.5));
}
