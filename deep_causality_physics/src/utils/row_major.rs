/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use alloc::vec::Vec;
use deep_causality_tensor::{CausalTensor, Tensor};

/// The elements of `tensor` in row-major order of its shape. `CausalTensor::as_slice` returns storage
/// order, which differs for a tensor that comes from `permute_axes`.
pub(crate) fn row_major<T: Clone>(tensor: &CausalTensor<T>) -> Vec<T> {
    tensor.clone().ravel().into_vec()
}
