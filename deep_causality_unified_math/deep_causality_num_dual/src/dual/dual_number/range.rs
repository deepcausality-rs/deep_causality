/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::Real;

/// `true` for an infinity, for zero and for a value too small to carry all digits of the type.
///
/// One part in `1/ε` moves every other value to a neighbour.
#[inline]
pub(super) fn is_out_of_range<T: Real>(x: T) -> bool {
    x + x * T::epsilon() == x
}
