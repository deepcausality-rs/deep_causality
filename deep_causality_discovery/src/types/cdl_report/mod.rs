/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::types::analysis::surd_result_analyzer::format_variables;
use crate::types::cdl_discovery_outcome::CdlDiscoveryOutcome;
use crate::{Precision, ProcessAnalysis};
use deep_causality_algorithms::feature_selection::mrmr::MrmrResult;
use std::fmt::{self, Debug, Display, Formatter};

/// Aggregates all significant findings from a CDL pipeline execution.
///
/// The report is algorithm-neutral: `causal_analysis` carries the polymorphic
/// [`CdlDiscoveryOutcome`], and `feature_selection` is present only for the SURD
/// sub-pipeline (BRCD performs no MRMR step).
#[derive(Debug)]
pub struct CdlReport<T> {
    // 1. Data Metadata
    pub dataset_path: String,
    pub records_processed: usize,

    // 2. Feature Selection Result (SURD only; `None` for BRCD).
    pub feature_selection: Option<MrmrResult>,

    // 3. Causal Discovery Result, carried at the pipeline's precision `T`.
    /// SURD: the name of the target, then the name of each source; variable `i` in the keys of
    /// the result is `variables[i]`. BRCD: empty.
    pub variables: Vec<String>,
    pub causal_analysis: CdlDiscoveryOutcome<T>,

    /// The interpretation of the result. `Display` prints it for SURD; the BRCD section already
    /// holds the full ranking.
    pub analysis: ProcessAnalysis,
}

/// The value as an `f64`; the report prints four decimals.
fn display<T: Precision>(value: T) -> f64 {
    value.to_f64().unwrap_or(f64::NAN)
}

impl<T: Precision + Debug> Display for CdlReport<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "=========================================================="
        )?;
        writeln!(
            f,
            "               DEEP CAUSALITY: ANALYSIS REPORT             "
        )?;
        writeln!(
            f,
            "=========================================================="
        )?;

        writeln!(f, "\n[1] DATASET SUMMARY")?;
        writeln!(f, "    File: .............. {}", self.dataset_path)?;
        writeln!(f, "    Records: ........... {}", self.records_processed)?;

        // Feature selection is SURD-only; BRCD reports none.
        if let Some(feature_selection) = &self.feature_selection {
            writeln!(f, "\n[2] FEATURE SELECTION (MRMR)")?;
            for (rank, (column, score)) in feature_selection.iter().enumerate() {
                match self.variables.get(rank + 1) {
                    Some(name) => writeln!(f, "    {name}: {score:.4}")?,
                    None => writeln!(f, "    column {column}: {score:.4}")?,
                }
            }
        }

        match &self.causal_analysis {
            CdlDiscoveryOutcome::Surd(surd_result) => {
                writeln!(f, "\n[3] CAUSAL DISCOVERY (SURD)")?;
                if let Some(target) = self.variables.first() {
                    writeln!(f, "    Target: {target}")?;
                }
                writeln!(
                    f,
                    "    Information leak: {:.4} of the target entropy",
                    display(surd_result.info_leak())
                )?;
                let (unique, redundant): (Vec<_>, Vec<_>) = surd_result
                    .redundant_info()
                    .iter()
                    .partition(|(vars, _)| vars.len() == 1);
                for (title, entries) in [
                    ("Unique", unique),
                    ("Redundant", redundant),
                    (
                        "Synergistic",
                        surd_result.synergistic_info().iter().collect(),
                    ),
                    ("Mutual", surd_result.mutual_info().iter().collect()),
                ] {
                    writeln!(f, "    {title} information in bits:")?;
                    for (vars, value) in entries {
                        let names = format_variables(vars, &self.variables);
                        writeln!(f, "        {{{names}}}: {:.4}", display(*value))?;
                    }
                }
                for line in &self.analysis.0 {
                    writeln!(f, "{line}")?;
                }
            }
            CdlDiscoveryOutcome::Brcd(brcd_result) => {
                writeln!(f, "\n[3] ROOT-CAUSE DISCOVERY (BRCD)")?;
                write!(f, "{}", brcd_result)?;
            }
        }

        writeln!(
            f,
            "\n=========================================================="
        )?;
        Ok(())
    }
}
