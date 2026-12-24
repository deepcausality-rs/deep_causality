/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Arithmetic written against the `Num` bound alone, at every primitive that implements it.
//!
//! The operands 7 and 3 give five different results under the five operators, so an operator
//! standing in for another changes the answer.

use deep_causality_num::{Num, NumAssign, NumAssignRef, NumRef, One, Zero};

/// `[a + b, a - b, a * b, a / b, a % b]` by value.
fn by_value<T: Num + Copy>(a: T, b: T) -> [T; 5] {
    [a + b, a - b, a * b, a / b, a % b]
}

/// The same five with the right operand by reference.
fn by_reference<T: NumRef + Copy>(a: T, b: &T) -> [T; 5] {
    [a + b, a - b, a * b, a / b, a % b]
}

/// The same five through the assignment operators.
fn by_assignment<T: NumAssign + Copy>(a: T, b: T) -> [T; 5] {
    let mut r = [a; 5];
    r[0] += b;
    r[1] -= b;
    r[2] *= b;
    r[3] /= b;
    r[4] %= b;
    r
}

/// The same five through the assignment operators with the right operand by reference.
fn by_reference_assignment<T: NumAssignRef + Copy>(a: T, b: &T) -> [T; 5] {
    let mut r = [a; 5];
    r[0] += b;
    r[1] -= b;
    r[2] *= b;
    r[3] /= b;
    r[4] %= b;
    r
}

macro_rules! test_num {
    ($name:ident, $ty:ty, $a:expr, $b:expr, $expected:expr) => {
        mod $name {
            use super::*;

            const A: $ty = $a;
            const B: $ty = $b;
            const EXPECTED: [$ty; 5] = $expected;

            #[test]
            fn test_identities() {
                let (zero, one) = (<$ty as Zero>::zero(), <$ty as One>::one());
                assert_eq!(by_value(A, zero + one)[2], A);
                assert_eq!(by_value(A, one)[3], A);
                assert_eq!(A + zero, A);
                assert_eq!(A * zero, zero);
                assert_ne!(zero, one);
            }

            #[test]
            fn test_ops() {
                assert_eq!(by_value(A, B), EXPECTED);
            }

            #[test]
            fn test_ref_ops() {
                assert_eq!(by_reference(A, &B), EXPECTED);
            }

            #[test]
            fn test_assign_ops() {
                assert_eq!(by_assignment(A, B), EXPECTED);
            }

            #[test]
            fn test_ref_assign_ops() {
                assert_eq!(by_reference_assignment(A, &B), EXPECTED);
            }
        }
    };
}

test_num!(usize_tests, usize, 7, 3, [10, 4, 21, 2, 1]);
test_num!(u8_tests, u8, 7, 3, [10, 4, 21, 2, 1]);
test_num!(u16_tests, u16, 7, 3, [10, 4, 21, 2, 1]);
test_num!(u32_tests, u32, 7, 3, [10, 4, 21, 2, 1]);
test_num!(u64_tests, u64, 7, 3, [10, 4, 21, 2, 1]);
test_num!(u128_tests, u128, 7, 3, [10, 4, 21, 2, 1]);

// Signed division truncates toward zero and the remainder takes the sign of the dividend.
test_num!(isize_tests, isize, -7, 3, [-4, -10, -21, -2, -1]);
test_num!(i8_tests, i8, -7, 3, [-4, -10, -21, -2, -1]);
test_num!(i16_tests, i16, -7, 3, [-4, -10, -21, -2, -1]);
test_num!(i32_tests, i32, -7, 3, [-4, -10, -21, -2, -1]);
test_num!(i64_tests, i64, -7, 3, [-4, -10, -21, -2, -1]);
test_num!(i128_tests, i128, -7, 3, [-4, -10, -21, -2, -1]);

// Dyadic operands, so every result is exact.
test_num!(f32_tests, f32, 7.5, 2.0, [9.5, 5.5, 15.0, 3.75, 1.5]);
test_num!(f64_tests, f64, 7.5, 2.0, [9.5, 5.5, 15.0, 3.75, 1.5]);
