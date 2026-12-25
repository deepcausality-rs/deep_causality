/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::{FeatureSelectError, FeatureSelectorConfig};
use crate::{FeatureSelector, Precision};
use deep_causality_algebra::RealField;
use deep_causality_algorithms::feature_selection::mrmr::{MrmrError, MrmrResult};
use deep_causality_algorithms::mrmr::mrmr_features_selector;
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::{CausalTensor, CausalTensorError};

/// A concrete implementation of the `FeatureSelector` trait that uses the MRMR algorithm.
pub struct MrmrFeatureSelector;

impl<T> FeatureSelector<T> for MrmrFeatureSelector
where
    T: Precision,
{
    fn select(
        &self,
        tensor: CausalTensor<Option<T>>,
        config: &FeatureSelectorConfig,
    ) -> Result<CausalTensor<Option<T>>, FeatureSelectError> {
        let FeatureSelectorConfig::Mrmr(mrmr_config) = config;

        let selection = Self::select_indices(&tensor, mrmr_config)?;
        retain_selected(&tensor, &selection)
    }
}

/// Copies the selected columns of a 2-D tensor, in selection order.
pub(crate) fn retain_selected<T: Copy>(
    tensor: &CausalTensor<Option<T>>,
    selection: &MrmrResult,
) -> Result<CausalTensor<Option<T>>, FeatureSelectError> {
    let n_rows = tensor.shape()[0];
    let mut data = Vec::with_capacity(n_rows * selection.len());
    for row in 0..n_rows {
        for &(col, _score) in selection {
            data.push(
                *tensor
                    .get(&[row, col])
                    .ok_or(CausalTensorError::AxisOutOfBounds)?,
            );
        }
    }
    Ok(CausalTensor::new(data, vec![n_rows, selection.len()])?)
}

impl MrmrFeatureSelector {
    /// Returns the raw selected indices and scores, enabling manual filtering or inspection.
    pub fn select_indices<T>(
        tensor: &CausalTensor<Option<T>>,
        config: &crate::MrmrConfig,
    ) -> Result<MrmrResult, MrmrError>
    where
        // The same `MaybeParallel` the selector itself takes: vacuous on a serial build, and
        // `Send + Sync` when `parallel` is on, where rayon shares the tensor across workers. The
        // element type here is `Option<T>`, so the bound has to be stated on `T`.
        T: RealField + FromPrimitive + MaybeParallel,
    {
        mrmr_features_selector::<_, T>(tensor, config.num_features(), config.target_col())
    }
}
