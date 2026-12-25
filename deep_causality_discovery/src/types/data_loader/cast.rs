/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Shared cast from the file loaders' `f64` tensor into the pipeline precision `T`.

use crate::Precision;
use deep_causality_num::FromPrimitive;
use deep_causality_tensor::CausalTensor;

/// Casts a freshly-loaded `CausalTensor<f64>` (the precision the file loaders
/// produce) into the pipeline precision `T`. `NaN` is preserved as `T::nan()` so a
/// later cleaning stage can map it to `None`. The shape is preserved.
///
/// # Errors
/// Returns a message when a finite value lies outside the range of `T`.
pub(crate) fn cast_loaded_tensor<T: Precision>(
    tensor: CausalTensor<f64>,
) -> Result<CausalTensor<T>, String> {
    let shape = tensor.shape().to_vec();
    let data: Vec<T> = tensor
        .into_vec()
        .into_iter()
        .map(|v| {
            if v.is_nan() {
                return Ok(T::nan());
            }
            <T as FromPrimitive>::from_f64(v)
                .filter(|cast| cast.is_finite() || v.is_infinite())
                .ok_or_else(|| format!("the value {v:e} is outside the range of the precision"))
        })
        .collect::<Result<_, String>>()?;
    CausalTensor::new(data, shape).map_err(|e| e.to_string())
}
