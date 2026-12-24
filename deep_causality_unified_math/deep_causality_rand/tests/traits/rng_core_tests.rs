/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_rand::RngCore;

// Mock RngCore for deterministic testing
struct MockRngCore {
    values_u64: Vec<u64>,
    index: usize,
}

impl MockRngCore {
    fn new(values_u64: Vec<u64>) -> Self {
        MockRngCore {
            values_u64,
            index: 0,
        }
    }
}

impl RngCore for MockRngCore {
    fn next_u64(&mut self) -> u64 {
        let val = self.values_u64[self.index];
        self.index = (self.index + 1) % self.values_u64.len();
        val
    }
}

#[test]
fn test_rng_core_next_u64() {
    let mut rng = MockRngCore::new(vec![1, 2, 3]);
    assert_eq!(rng.next_u64(), 1);
    assert_eq!(rng.next_u64(), 2);
    assert_eq!(rng.next_u64(), 3);
    assert_eq!(rng.next_u64(), 1); // Loop back
}

#[test]
fn test_rng_core_next_u32() {
    // The provided method takes the high half of one word.
    let mut rng = MockRngCore::new(vec![0x0123_4567_89AB_CDEF, 0xFEDC_BA98_7654_3210]);
    assert_eq!(rng.next_u32(), 0x0123_4567);
    assert_eq!(rng.next_u32(), 0xFEDC_BA98);
}

#[test]
fn test_rng_core_fill_bytes() {
    let mut rng = MockRngCore::new(vec![0x0102030405060708, 0x090A0B0C0D0E0F10]);
    let mut buffer = [0u8; 16];
    rng.fill_bytes(&mut buffer);
    assert_eq!(
        buffer,
        [
            0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x10, 0x0F, 0x0E, 0x0D, 0x0C, 0x0B,
            0x0A, 0x09
        ]
    );

    // Test with a smaller buffer
    let mut rng = MockRngCore::new(vec![0x1122334455667788]);
    let mut buffer_small = [0u8; 4];
    rng.fill_bytes(&mut buffer_small);
    assert_eq!(buffer_small, [0x88, 0x77, 0x66, 0x55]);

    // Test with a buffer that's not a multiple of 8
    let mut rng = MockRngCore::new(vec![0xAABBCCDDEEFF0011, 0x2233445566778899]);
    let mut buffer_odd = [0u8; 10];
    rng.fill_bytes(&mut buffer_odd);
    assert_eq!(
        buffer_odd,
        [0x11, 0x00, 0xFF, 0xEE, 0xDD, 0xCC, 0xBB, 0xAA, 0x99, 0x88]
    );
}

/// A generator whose three methods give unrelated answers, so a forwarding impl that derives one
/// from another is told apart from one that forwards.
struct DistinctMethods;

impl RngCore for DistinctMethods {
    fn next_u32(&mut self) -> u32 {
        32
    }
    fn next_u64(&mut self) -> u64 {
        64
    }
    fn fill_bytes(&mut self, dst: &mut [u8]) {
        dst.fill(8);
    }
}

/// Draws through `R` itself, so a `&mut G` argument is served by the `DerefMut` implementation.
fn all_three<R: RngCore>(mut rng: R) -> (u32, u64, [u8; 3]) {
    let mut bytes = [0u8; 3];
    rng.fill_bytes(&mut bytes);
    (rng.next_u32(), rng.next_u64(), bytes)
}

#[test]
fn test_a_mutable_reference_forwards_every_method() {
    assert_eq!(all_three(&mut DistinctMethods), (32, 64, [8; 3]));
    assert_eq!(all_three(Box::new(DistinctMethods)), (32, 64, [8; 3]));
}

#[test]
fn test_a_mutable_reference_advances_the_generator_behind_it() {
    let mut rng = MockRngCore::new(vec![1, 2, 3]);
    let (_, second, _) = all_three(&mut rng);
    assert_eq!(second, 3, "the bytes and the u32 take one word each");
    assert_eq!(rng.next_u64(), 1, "the script has wrapped around");
}
