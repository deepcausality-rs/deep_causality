/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_fft::utils_tests::modular::mul_mod;

#[test]
fn test_mul_mod_of_small_operands() {
    assert_eq!(mul_mod(7, 8, 10), 6);
    assert_eq!(mul_mod(0, 8, 10), 0);
}

/// `2³² ≡ 1` modulo `2³² − 1`, so `(2³² − 2)² ≡ (−1)² = 1`: the largest residue of a 32-bit length.
/// `2³⁴ ≡ 1` modulo `2³⁴ − 1`, so `2³³ (2³³ + 1) = 2⁶⁶ + 2³³ ≡ 3 · 2³²`, a product
/// beyond 64 bits.
#[cfg(target_pointer_width = "64")]
#[test]
fn test_mul_mod_of_large_operands() {
    let n = (1_usize << 32) - 1;
    assert_eq!(mul_mod(n - 1, n - 1, n), 1);
    let n = (1_usize << 34) - 1;
    assert_eq!(mul_mod(1 << 33, (1 << 33) + 1, n), 3 << 32);
}
