/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::types::causal_discovery::joint_table::joint_table;
use crate::types::cdl::{SurdFeatures, SurdResults};
use crate::{CDL, CdlEffect, CdlError, CdlWarning, CdlWarningLog, Precision};
use deep_causality_algorithms::surd::surd_states_cdl;

// After features are selected (SURD sub-pipeline)
impl<T: Precision> CDL<SurdFeatures<T>> {
    /// Decomposes the information that the selected features hold about the target.
    ///
    /// The target and the features are discretized with the number of bins from the run config and
    /// counted into a joint distribution, with the target on axis 0 and the features on the next
    /// axes in selection order. SURD-states runs on it with the max interaction order from the run
    /// config. Rows with a missing value in one of these columns are left out.
    ///
    /// The effect carries a warning if rows were left out, and if the joint distribution has more
    /// cells than rows, because information estimated from so few rows is too high.
    ///
    /// # Errors
    /// [`CdlError::PreprocessError`] if no row is complete, a value is infinite, or the joint
    /// distribution exceeds 2^24 cells; [`CdlError::CausalDiscoveryError`] if SURD refuses the max
    /// interaction order.
    pub fn surd_discover(self) -> CdlEffect<CDL<SurdResults<T>>> {
        let SurdFeatures {
            tensor,
            target,
            variables,
            selection_result,
            records_count,
            config,
        } = self.state;

        let n_rows = target.len();
        let mut columns = vec![target];
        columns.extend((0..selection_result.len()).map(|feature| {
            (0..n_rows)
                .map(|row| tensor.get(&[row, feature]).copied().flatten())
                .collect()
        }));

        let mut warnings = CdlWarningLog::default();
        let discovery = joint_table(&columns, config.num_bins())
            .map_err(CdlError::from)
            .and_then(|joint| {
                if joint.rows < n_rows {
                    warnings.entries.push(CdlWarning::DataIssue(format!(
                        "SURD left out {} of {n_rows} rows with a missing value",
                        n_rows - joint.rows
                    )));
                }
                let cells = joint.table.len();
                if cells > joint.rows {
                    warnings.entries.push(CdlWarning::DataIssue(format!(
                        "{} rows are too few for {cells} combinations of states: SURD overstates \
                         the information; use fewer bins or features",
                        joint.rows
                    )));
                }
                surd_states_cdl(&joint.table, config.max_order())
                    .map_err(|e| CdlError::CausalDiscoveryError(e.into()))
            });

        CdlEffect {
            inner: discovery.map(|surd_result| CDL {
                state: SurdResults {
                    surd_result,
                    variables,
                    selection_result,
                    records_count,
                    config,
                },
            }),
            warnings,
        }
    }
}

// Fluent stage method on the effect.
impl<T: Precision> CdlEffect<CDL<SurdFeatures<T>>> {
    /// See [`CDL::<SurdFeatures<T>>::surd_discover`].
    pub fn surd_discover(self) -> CdlEffect<CDL<SurdResults<T>>> {
        self.and_then(|cdl| cdl.surd_discover())
    }
}
