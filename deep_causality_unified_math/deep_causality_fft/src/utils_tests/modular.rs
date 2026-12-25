/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Access to the index arithmetic of the twiddle tables, which is private to the crate.

use crate::utils::twiddles;

/// `a·b mod n`.
pub fn mul_mod(a: usize, b: usize, n: usize) -> usize {
    twiddles::mul_mod(a, b, n)
}
