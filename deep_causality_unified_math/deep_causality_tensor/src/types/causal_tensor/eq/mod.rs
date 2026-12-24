/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::CausalTensor;

impl<T> PartialEq for CausalTensor<T>
where
    T: PartialEq,
{
    /// Compares shapes, then elements index by index.
    ///
    /// The strides take no part: a permuted view equals the same tensor built directly.
    fn eq(&self, other: &Self) -> bool {
        if self.shape != other.shape {
            return false;
        }
        if self.strides == other.strides {
            return self.data == other.data;
        }
        self.row_major_offsets()
            .into_iter()
            .zip(other.row_major_offsets())
            .all(|(a, b)| self.data[a] == other.data[b])
    }
}
