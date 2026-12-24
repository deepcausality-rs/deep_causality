/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Trait compliance tests for `DoubleFloat`.

use deep_causality_algebra::{
    AbelianGroup, Additive, Associative, Commutative, Distributive, Field, Multiplicative,
    RealField,
};
use deep_causality_num::{Float, Float106, Num, NumCast, One, ToPrimitive, Zero};

// =============================================================================
// Identity Trait Tests
// =============================================================================

#[test]
fn test_zero_trait() {
    let zero = Float106::zero();
    assert!(zero.is_zero());
    assert_eq!(zero.hi(), 0.0);
    assert_eq!(zero.lo(), 0.0);
}

#[test]
fn test_zero_set_zero() {
    let mut x = <Float106 as From<f64>>::from(42.0);
    x.set_zero();
    assert!(x.is_zero());
}

#[test]
fn test_one_trait() {
    let one = Float106::one();
    assert!(one.is_one());
    assert_eq!(one.hi(), 1.0);
    assert_eq!(one.lo(), 0.0);
}

#[test]
fn test_one_set_one() {
    let mut x = <Float106 as From<f64>>::from(42.0);
    x.set_one();
    assert!(x.is_one());
}

// =============================================================================
// Num Trait Tests
// =============================================================================

fn assert_num<T: Num>() {}

#[test]
fn test_num_trait_bound() {
    assert_num::<Float106>();
}

// =============================================================================
// Float Trait Tests
// =============================================================================

fn assert_float<T: Float>() {}

#[test]
fn test_float_trait_bound() {
    assert_float::<Float106>();
}

#[test]
fn test_is_nan() {
    assert!(<Float106 as Float>::nan().is_nan());
    assert!(!<Float106 as From<f64>>::from(1.0).is_nan());
}

#[test]
fn test_is_infinite() {
    assert!(<Float106 as Float>::infinity().is_infinite());
    assert!(<Float106 as Float>::neg_infinity().is_infinite());
    assert!(!<Float106 as From<f64>>::from(1.0).is_infinite());
}

#[test]
fn test_is_finite() {
    assert!(<Float106 as From<f64>>::from(1.0).is_finite());
    assert!(!<Float106 as Float>::infinity().is_finite());
    assert!(!<Float106 as Float>::nan().is_finite());
}

#[test]
fn test_is_normal() {
    assert!(<Float106 as From<f64>>::from(1.0).is_normal());
    assert!(!<Float106 as From<f64>>::from(0.0).is_normal());
}

#[test]
fn test_classify() {
    use core::num::FpCategory;
    assert_eq!(
        <Float106 as From<f64>>::from(1.0).classify(),
        FpCategory::Normal
    );
    assert_eq!(
        <Float106 as From<f64>>::from(0.0).classify(),
        FpCategory::Zero
    );
    assert_eq!(
        <Float106 as Float>::infinity().classify(),
        FpCategory::Infinite
    );
    assert_eq!(<Float106 as Float>::nan().classify(), FpCategory::Nan);
}

// =============================================================================
// NumCast and ToPrimitive Tests
// =============================================================================

fn assert_numcast<T: NumCast>() {}

#[test]
fn test_numcast_trait_bound() {
    assert_numcast::<Float106>();
}

#[test]
fn test_to_f64() {
    let x = <Float106 as From<f64>>::from(42.5);
    assert_eq!(ToPrimitive::to_f64(&x), Some(42.5));
}

#[test]
fn test_to_f32() {
    let x = <Float106 as From<f64>>::from(42.5);
    assert_eq!(ToPrimitive::to_f32(&x), Some(42.5_f32));
}

#[test]
fn test_to_i64() {
    let x = <Float106 as From<f64>>::from(42.0);
    assert_eq!(ToPrimitive::to_i64(&x), Some(42));
}

#[test]
fn test_to_u64() {
    let x = <Float106 as From<f64>>::from(42.0);
    assert_eq!(ToPrimitive::to_u64(&x), Some(42));
}

#[test]
fn test_numcast_from_f64() {
    let x: Float106 = NumCast::from(42.0_f64).unwrap();
    assert_eq!(x.hi(), 42.0);
}

#[test]
fn test_numcast_from_i32() {
    let x: Float106 = NumCast::from(42_i32).unwrap();
    assert_eq!(x.hi(), 42.0);
}

// =============================================================================
// Marker Trait Tests
// =============================================================================

fn assert_associative<T: Associative<Multiplicative>>() {}
fn assert_additive_associative<T: Associative<Additive>>() {}
fn assert_additive_commutative<T: Commutative<Additive>>() {}
fn assert_commutative<T: Commutative<Multiplicative>>() {}
fn assert_distributive<T: Distributive>() {}

#[test]
fn test_associative_bound() {
    assert_associative::<Float106>();
    assert_additive_associative::<Float106>();
    assert_additive_commutative::<Float106>();
}

#[test]
fn test_commutative_bound() {
    assert_commutative::<Float106>();
}

#[test]
fn test_distributive_bound() {
    assert_distributive::<Float106>();
}

// =============================================================================
// Algebra Trait Tests
// =============================================================================

fn assert_abelian_group<T: AbelianGroup>() {}
fn assert_field<T: Field>() {}
fn assert_real_field<T: RealField>() {}

#[test]
fn test_abelian_group_bound() {
    assert_abelian_group::<Float106>();
}

#[test]
fn test_field_bound() {
    assert_field::<Float106>();
}

#[test]
fn test_real_field_bound() {
    assert_real_field::<Float106>();
}

// =============================================================================
// Copy/Clone/Default Tests
// =============================================================================

#[test]
fn test_copy_and_clone_keep_both_halves() {
    fn clone_of<T: Clone>(t: &T) -> T {
        t.clone()
    }
    let x = Float106::from_raw(1.0, 1e-20);
    let copied = x;
    let cloned = clone_of(&x);
    assert_eq!((copied.hi(), copied.lo()), (1.0, 1e-20));
    assert_eq!((cloned.hi(), cloned.lo()), (1.0, 1e-20));
}

#[test]
fn test_default() {
    let x = Float106::default();
    assert_eq!(x.hi(), 0.0);
    assert_eq!(x.lo(), 0.0);
}

// =============================================================================
// Debug/Display Tests
// =============================================================================

#[test]
fn test_debug() {
    let x = <Float106 as From<f64>>::from(42.0);
    let debug_str = format!("{:?}", x);
    assert!(debug_str.contains("DoubleFloat"));
    assert!(debug_str.contains("42"));
}

#[test]
fn test_display() {
    let x = <Float106 as From<f64>>::from(42.0);
    let display_str = format!("{}", x);
    assert!(display_str.contains("42"));
}
