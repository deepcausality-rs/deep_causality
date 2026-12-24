/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::{Integer, One, Zero};

/// Test that constants are correct for various integer types.
#[test]
fn test_integer_constants() {
    // i32
    assert_eq!(<i32 as Integer>::MIN, i32::MIN);
    assert_eq!(<i32 as Integer>::MAX, i32::MAX);
    assert_eq!(<i32 as Integer>::BITS, 32);

    // u64
    assert_eq!(<u64 as Integer>::MIN, u64::MIN);
    assert_eq!(<u64 as Integer>::MAX, u64::MAX);
    assert_eq!(<u64 as Integer>::BITS, 64);

    // isize
    assert_eq!(<isize as Integer>::MIN, isize::MIN);
    assert_eq!(<isize as Integer>::MAX, isize::MAX);

    // usize
    assert_eq!(<usize as Integer>::MIN, usize::MIN);
    assert_eq!(<usize as Integer>::MAX, usize::MAX);
}

/// Test bit counting operations.
#[test]
fn test_bit_operations() {
    let x: u32 = 0b10101010;
    assert_eq!(Integer::count_ones(x), 4);
    assert_eq!(Integer::count_zeros(x), 28);
    assert_eq!(Integer::leading_zeros(x), 24);
    assert_eq!(Integer::trailing_zeros(x), 1);

    let y: i64 = 0x0F00;
    assert_eq!(Integer::count_ones(y), 4);
    assert_eq!(Integer::trailing_zeros(y), 8);
}

/// Test endianness conversions.
#[test]
fn test_endianness() {
    let x: u32 = 0x12345678;
    let swapped = Integer::swap_bytes(x);
    assert_eq!(swapped, 0x78563412);
    assert_eq!(Integer::swap_bytes(swapped), x);

    // Round-trip through be/le
    assert_eq!(Integer::from_be(Integer::to_be(x)), x);
    assert_eq!(Integer::from_le(Integer::to_le(x)), x);
}

/// Test checked arithmetic operations.
#[test]
fn test_checked_arithmetic() {
    // Addition overflow
    assert_eq!(Integer::checked_add(i8::MAX, 1), None);
    assert_eq!(Integer::checked_add(100i32, 50), Some(150));

    // Subtraction underflow
    assert_eq!(Integer::checked_sub(0u32, 1), None);
    assert_eq!(Integer::checked_sub(100i32, 50), Some(50));

    // Multiplication overflow
    assert_eq!(Integer::checked_mul(i8::MAX, 2), None);
    assert_eq!(Integer::checked_mul(10i32, 5), Some(50));

    // Division by zero
    assert_eq!(Integer::checked_div(10i32, 0), None);
    assert_eq!(Integer::checked_div(10i32, 2), Some(5));

    // Remainder by zero
    assert_eq!(Integer::checked_rem(10i32, 0), None);
    assert_eq!(Integer::checked_rem(10i32, 3), Some(1));
}

/// Test saturating arithmetic.
#[test]
fn test_saturating_arithmetic() {
    assert_eq!(Integer::saturating_add(i8::MAX, 10), i8::MAX);
    assert_eq!(Integer::saturating_sub(i8::MIN, 10), i8::MIN);
    assert_eq!(Integer::saturating_mul(100i16, 1000), i16::MAX); // 100000 > 32767

    assert_eq!(Integer::saturating_add(u8::MAX, 10), u8::MAX);
    assert_eq!(Integer::saturating_sub(0u8, 10), 0u8);
}

/// Test wrapping arithmetic.
#[test]
fn test_wrapping_arithmetic() {
    assert_eq!(Integer::wrapping_add(u8::MAX, 1), 0u8);
    assert_eq!(Integer::wrapping_sub(0u8, 1), u8::MAX);
    assert_eq!(Integer::wrapping_mul(128u8, 2), 0u8);

    assert_eq!(Integer::wrapping_add(i8::MAX, 1), i8::MIN);
    assert_eq!(Integer::wrapping_sub(i8::MIN, 1), i8::MAX);
}

/// Test power function.
#[test]
fn test_pow() {
    assert_eq!(Integer::pow(2i32, 10), 1024);
    assert_eq!(Integer::pow(3u64, 5), 243);
    assert_eq!(Integer::pow(-2i32, 3), -8);
    assert_eq!(Integer::pow(-2i32, 4), 16);
}

/// Test Euclidean division and remainder.
#[test]
fn test_euclidean_div_rem() {
    // For positive numbers, same as regular div/rem
    assert_eq!(Integer::div_euclid(7i32, 3), 2);
    assert_eq!(Integer::rem_euclid(7i32, 3), 1);

    // For negative dividend, result differs from truncated division
    assert_eq!(Integer::div_euclid(-7i32, 3), -3);
    assert_eq!(Integer::rem_euclid(-7i32, 3), 2); // Always non-negative

    // For negative divisor
    assert_eq!(Integer::div_euclid(7i32, -3), -2);
    assert_eq!(Integer::rem_euclid(7i32, -3), 1);
}

/// Test that Integer types have Zero and One.
#[test]
fn test_integer_identity() {
    fn check_identity<T: Integer + Zero + One>() {
        let zero = T::zero();
        let one = T::one();
        assert!(zero.is_zero());
        assert!(one.is_one());
    }

    check_identity::<i32>();
    check_identity::<u64>();
    check_identity::<isize>();
    check_identity::<usize>();
}

/// Generic function test - demonstrates using Integer bound.
#[test]
fn test_generic_function() {
    fn safe_increment<T: Integer + One>(val: T) -> Option<T> {
        val.checked_add(T::one())
    }

    assert_eq!(safe_increment(10i32), Some(11));
    assert_eq!(safe_increment(i8::MAX), None);
    assert_eq!(safe_increment(0u8), Some(1));
}
