/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::UnsignedInt;

/// Test is_power_of_two.
#[test]
fn test_is_power_of_two() {
    assert!(UnsignedInt::is_power_of_two(1u32));
    assert!(UnsignedInt::is_power_of_two(2u32));
    assert!(UnsignedInt::is_power_of_two(4u32));
    assert!(UnsignedInt::is_power_of_two(8u32));
    assert!(UnsignedInt::is_power_of_two(16u32));
    assert!(UnsignedInt::is_power_of_two(1024u32));

    assert!(!UnsignedInt::is_power_of_two(0u32));
    assert!(!UnsignedInt::is_power_of_two(3u32));
    assert!(!UnsignedInt::is_power_of_two(5u32));
    assert!(!UnsignedInt::is_power_of_two(6u32));
    assert!(!UnsignedInt::is_power_of_two(100u32));
}

/// Test next_power_of_two.
#[test]
fn test_next_power_of_two() {
    assert_eq!(UnsignedInt::next_power_of_two(0u32), 1);
    assert_eq!(UnsignedInt::next_power_of_two(1u32), 1);
    assert_eq!(UnsignedInt::next_power_of_two(2u32), 2);
    assert_eq!(UnsignedInt::next_power_of_two(3u32), 4);
    assert_eq!(UnsignedInt::next_power_of_two(5u32), 8);
    assert_eq!(UnsignedInt::next_power_of_two(7u32), 8);
    assert_eq!(UnsignedInt::next_power_of_two(8u32), 8);
    assert_eq!(UnsignedInt::next_power_of_two(9u32), 16);
    assert_eq!(UnsignedInt::next_power_of_two(100u32), 128);
}

/// Test checked_next_power_of_two.
#[test]
fn test_checked_next_power_of_two() {
    assert_eq!(UnsignedInt::checked_next_power_of_two(0u32), Some(1));
    assert_eq!(UnsignedInt::checked_next_power_of_two(1u32), Some(1));
    assert_eq!(UnsignedInt::checked_next_power_of_two(3u32), Some(4));
    assert_eq!(UnsignedInt::checked_next_power_of_two(100u32), Some(128));

    // Overflow cases
    assert_eq!(UnsignedInt::checked_next_power_of_two(u8::MAX), None);
    assert_eq!(UnsignedInt::checked_next_power_of_two(129u8), None); // Would be 256, overflow
    assert_eq!(
        UnsignedInt::checked_next_power_of_two(u32::MAX / 2 + 2),
        None
    );
}

/// Test is_non_negative (always true for unsigned).
#[test]
fn test_is_non_negative() {
    assert!(UnsignedInt::is_non_negative(0u32));
    assert!(UnsignedInt::is_non_negative(1u32));
    assert!(UnsignedInt::is_non_negative(u32::MAX));
    assert!(UnsignedInt::is_non_negative(u64::MAX));
}

/// Test abs for unsigned (identity function).
#[test]
fn test_unsigned_abs() {
    assert_eq!(UnsignedInt::abs(0u32), 0);
    assert_eq!(UnsignedInt::abs(42u32), 42);
    assert_eq!(UnsignedInt::abs(u64::MAX), u64::MAX);
}

/// Test all unsigned types implement UnsignedInt.
#[test]
fn test_unsigned_types() {
    fn require_unsigned<T: UnsignedInt>() {}

    require_unsigned::<u8>();
    require_unsigned::<u16>();
    require_unsigned::<u32>();
    require_unsigned::<u64>();
    require_unsigned::<u128>();
    require_unsigned::<usize>();
}

/// Generic function test using UnsignedInt bound.
#[test]
fn test_generic_unsigned_function() {
    fn align_to_power_of_two<T: UnsignedInt>(val: T) -> Option<T> {
        if val.is_power_of_two() {
            Some(val)
        } else {
            val.checked_next_power_of_two()
        }
    }

    assert_eq!(align_to_power_of_two(4u32), Some(4));
    assert_eq!(align_to_power_of_two(5u32), Some(8));
    assert_eq!(align_to_power_of_two(100u64), Some(128));
    assert_eq!(align_to_power_of_two(u8::MAX), None);
}

/// Test various unsigned types with different sizes.
#[test]
fn test_various_sizes() {
    assert!(UnsignedInt::is_power_of_two(128u8));
    assert_eq!(UnsignedInt::next_power_of_two(100u16), 128);
    assert_eq!(UnsignedInt::next_power_of_two(1000u32), 1024);
    assert_eq!(UnsignedInt::next_power_of_two(1_000_000u64), 1048576);
}
