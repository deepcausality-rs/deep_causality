/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::types::cdl::{SurdCleaned, SurdFeatures};
use crate::types::feature_selector::mrmr::retain_selected;
use crate::{CDL, CdlBuilder, CdlEffect, CdlError, FeatureSelectError, Precision};
use deep_causality_algorithms::feature_selection::mrmr::mrmr_features_selector;
use std::fmt::Debug;

impl<T: Precision + Debug + 'static> CDL<SurdCleaned<T>> {
    /// Selects features with MRMR, using the feature count and target index from
    /// the run config (no inline parameters).
    pub fn feature_select(self) -> CdlEffect<CDL<SurdFeatures<T>>> {
        let config = self.state.config;
        let tensor = self.state.tensor;

        let selection_res = mrmr_features_selector::<Option<T>, T>(
            &tensor,
            config.num_features(),
            config.target_index(),
        );

        let mrmr_result = match selection_res {
            Ok(r) => r,
            Err(e) => {
                return CdlEffect {
                    inner: Err(CdlError::FeatSelectError(FeatureSelectError::MrmrError(e))),
                    warnings: Default::default(),
                };
            }
        };

        let target_index = config.target_index();
        let target = (0..tensor.shape()[0])
            .map(|row| tensor.get(&[row, target_index]).copied().flatten())
            .collect();
        let column_names = &self.state.column_names;
        let variables = std::iter::once(target_index)
            .chain(mrmr_result.iter().map(|(column, _)| *column))
            .map(|column| match column_names.get(column) {
                Some(name) => name.clone(),
                None => format!("column {column}"),
            })
            .collect();

        match retain_selected(&tensor, &mrmr_result) {
            Ok(filtered_tensor) => CdlBuilder::pure(CDL {
                state: SurdFeatures {
                    tensor: filtered_tensor,
                    target,
                    variables,
                    selection_result: mrmr_result,
                    records_count: self.state.records_count,
                    config,
                },
            }),
            Err(e) => CdlEffect {
                inner: Err(CdlError::FeatSelectError(e)),
                warnings: Default::default(),
            },
        }
    }
}

// Fluent stage method on the effect.
impl<T: Precision + Debug + 'static> CdlEffect<CDL<SurdCleaned<T>>> {
    /// See [`CDL::<SurdCleaned<T>>::feature_select`].
    pub fn feature_select(self) -> CdlEffect<CDL<SurdFeatures<T>>> {
        self.and_then(|cdl| cdl.feature_select())
    }
}
