/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_num_dual::Dual;

#[test]
fn test_from_f64_is_a_constant_dual() {
    let d: Dual<f64> = Dual::from_f64(3.5).unwrap();
    assert_eq!(d.value(), 3.5);
    assert_eq!(d.derivative(), 0.0); // a constant has zero derivative
}

#[test]
fn test_from_f32_lifts_at_f32_precision() {
    // The point of FromPrimitive over From<f64>: f32 works.
    let d: Dual<f32> = Dual::from_f64(1.25).unwrap();
    assert_eq!(d.value(), 1.25_f32);
    assert_eq!(d.derivative(), 0.0_f32);
}

#[test]
fn test_from_primitive_nests_through_dual_of_dual() {
    // Dual<Dual<f32>> is FromPrimitive too — the constant lift survives nesting.
    let d: Dual<Dual<f32>> = Dual::from_f64(2.0).unwrap();
    assert_eq!(d.value().value(), 2.0_f32);
    assert_eq!(d.value().derivative(), 0.0_f32);
    assert_eq!(d.derivative().value(), 0.0_f32);
    assert_eq!(d.derivative().derivative(), 0.0_f32);
}

#[test]
fn test_from_primitive_high_precision() {
    // 0.5 is exactly representable, so the lifted value is exact at Float106 precision.
    let d: Dual<Float106> = Dual::from_f64(0.5).unwrap();
    assert_eq!(d.value(), Float106::from(0.5));
    assert_eq!(d.derivative(), Float106::from(0.0));
}

#[test]
fn test_from_integer_primitives() {
    let a: Dual<f64> = Dual::from_i32(7).unwrap();
    assert_eq!(a.value(), 7.0);
    let b: Dual<f64> = Dual::from_u64(9).unwrap();
    assert_eq!(b.value(), 9.0);
    let c: Dual<f64> = Dual::from_usize(3).unwrap();
    assert_eq!(c.value(), 3.0);
}

/// Every method lifts to a constant dual. Each argument is one that a conversion routed through a
/// narrower type, or through the other signedness, would change.
#[test]
fn test_all_from_primitive_methods_lift_constants() {
    let two = |n: i32| 2.0_f64.powi(n);
    let cases: [(&str, Option<Dual<f64>>, f64); 14] = [
        (
            "isize",
            Dual::from_isize(isize::MIN),
            -two(isize::BITS as i32 - 1),
        ),
        ("i8", Dual::from_i8(-128), -128.0),
        ("i16", Dual::from_i16(-32_768), -32_768.0),
        ("i32", Dual::from_i32(i32::MIN), -two(31)),
        ("i64", Dual::from_i64(i64::MIN), -two(63)),
        ("i128", Dual::from_i128(i128::MIN), -two(127)),
        (
            "usize",
            Dual::from_usize(1 << (usize::BITS - 1)),
            two(usize::BITS as i32 - 1),
        ),
        ("u8", Dual::from_u8(255), 255.0),
        ("u16", Dual::from_u16(65_535), 65_535.0),
        ("u32", Dual::from_u32(1 << 31), two(31)),
        ("u64", Dual::from_u64(1 << 63), two(63)),
        ("u128", Dual::from_u128(1 << 127), two(127)),
        ("f32", Dual::from_f32(-2.5), -2.5),
        ("f64", Dual::from_f64(0.1), 0.1),
    ];
    for (name, got, want) in cases {
        assert_eq!(got, Some(Dual::new(want, 0.0)), "{name}");
    }
}
