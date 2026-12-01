/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Replays joint tables through `surd_states` and compares every output with the values the
//! SURD-states reference implementation returned for the same table.
//!
//! The reference is `surd_states` from <https://github.com/ALD-Lab/SURD-states> (commit
//! `7f66f5f`), the code published with Martínez-Sánchez & Lozano-Durán, "Observational causality
//! by states and interaction type for scientific discovery". `data/reference_cases.txt` holds its
//! outputs; `reference/` holds the scripts that captured them.
//!
//! Compared per table: the information leak, the mutual information of every source combination,
//! every redundant, unique and synergistic increment, and the state maps. The reference returns
//! one signed state map per term, so the comparison uses `causal + non_causal`.
//!
//! Run: `cargo run -p deep_causality_algorithms --example verification_surd_reference`

mod common;

use common::{ReferenceCase, ReferenceMap, Report, load_reference_cases, manifest_dir};
use deep_causality_algorithms::surd::{MaxOrder, SurdResult, surd_states, surd_states_cdl};
use deep_causality_tensor::CausalTensor;
use std::collections::BTreeMap;

/// Absolute tolerance, in bits, between the port and the reference.
const TOLERANCE: f64 = 1e-10;

/// Largest absolute difference between the port's aggregate map and the reference's. A key the
/// port leaves out counts as zero: the port records a term only when its increment is non-zero.
fn max_abs_diff(port: &BTreeMap<Vec<usize>, f64>, reference: &BTreeMap<Vec<usize>, f64>) -> f64 {
    let from_reference = reference
        .iter()
        .map(|(key, &value)| (port.get(key).copied().unwrap_or(0.0) - value).abs());
    let port_only = port
        .iter()
        .filter(|(key, _)| !reference.contains_key(*key))
        .map(|(_, &value)| value.abs());
    from_reference.chain(port_only).fold(0.0, f64::max)
}

/// Outcome of comparing one family of state maps for one table.
#[derive(Default)]
struct MapComparison {
    /// Target-state rows on which both sides hold a map and the values agree.
    rows_matched: usize,
    /// Rows the port holds and the reference left at zero.
    rows_port_only: usize,
    /// Human-readable description of every disagreement.
    mismatches: Vec<String>,
}

/// Compares `causal + non_causal` with the reference's signed maps, one target-state row at a
/// time.
///
/// The reference fills a row only at one position of the sorted hierarchy and only for pairs of
/// variables (redundant, synergistic) or single variables (unique), so a row it left at zero is
/// counted separately instead of being treated as a disagreement.
fn compare_maps(
    causal: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
    non_causal: &BTreeMap<Vec<usize>, CausalTensor<f64>>,
    reference: &BTreeMap<Vec<usize>, ReferenceMap>,
) -> MapComparison {
    let mut out = MapComparison::default();
    for (key, ref_map) in reference {
        let n_target = ref_map.shape[0];
        let row_len = ref_map.values.len() / n_target;
        let port: Option<Vec<f64>> = match (causal.get(key), non_causal.get(key)) {
            (Some(c), Some(n)) => {
                if c.shape() != ref_map.shape.as_slice() {
                    out.mismatches.push(format!(
                        "{key:?}: shape {:?}, reference {:?}",
                        c.shape(),
                        ref_map.shape
                    ));
                    continue;
                }
                Some(
                    c.as_slice()
                        .iter()
                        .zip(n.as_slice())
                        .map(|(a, b)| a + b)
                        .collect(),
                )
            }
            _ => None,
        };
        for t in 0..n_target {
            let ref_row = &ref_map.values[t * row_len..(t + 1) * row_len];
            let ref_is_zero = ref_row.iter().all(|v| v.abs() < TOLERANCE);
            let port_row: Vec<f64> = match &port {
                Some(values) => values[t * row_len..(t + 1) * row_len].to_vec(),
                None => vec![0.0; row_len],
            };
            let port_is_zero = port_row.iter().all(|v| v.abs() < TOLERANCE);
            let diff = port_row
                .iter()
                .zip(ref_row)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            if diff < TOLERANCE {
                if !ref_is_zero {
                    out.rows_matched += 1;
                }
            } else if ref_is_zero && !port_is_zero {
                out.rows_port_only += 1;
            } else {
                out.mismatches
                    .push(format!("{key:?} target state {t}: max |diff| = {diff:.3e}"));
            }
        }
    }
    out
}

fn check_case(report: &mut Report, case: &ReferenceCase, result: &SurdResult<f64>, label: &str) {
    let name = format!("{} [{label}]", case.name);

    let leak_diff = (result.info_leak() - case.info_leak).abs();
    report.check(
        &format!("{name}: information leak (|diff| = {leak_diff:.2e})"),
        leak_diff < TOLERANCE,
    );

    let mi_diff = max_abs_diff(result.mutual_info(), &case.mutual_info);
    report.check(
        &format!("{name}: mutual information (max |diff| = {mi_diff:.2e})"),
        mi_diff < TOLERANCE,
    );

    let ir_diff = max_abs_diff(result.redundant_info(), &case.redundant_info);
    report.check(
        &format!("{name}: redundant and unique increments (max |diff| = {ir_diff:.2e})"),
        ir_diff < TOLERANCE,
    );

    let is_diff = max_abs_diff(result.synergistic_info(), &case.synergistic_info);
    report.check(
        &format!("{name}: synergistic increments (max |diff| = {is_diff:.2e})"),
        is_diff < TOLERANCE,
    );

    let families = [
        (
            "redundant",
            result.causal_redundant_states(),
            result.non_causal_redundant_states(),
            &case.redundant_states,
        ),
        (
            "unique",
            result.causal_unique_states(),
            result.non_causal_unique_states(),
            &case.unique_states,
        ),
        (
            "synergistic",
            result.causal_synergistic_states(),
            result.non_causal_synergistic_states(),
            &case.synergistic_states,
        ),
    ];
    for (family, causal, non_causal, reference) in families {
        let cmp = compare_maps(causal, non_causal, reference);
        for mismatch in &cmp.mismatches {
            println!("        {family} state map {mismatch}");
        }
        report.check(
            &format!(
                "{name}: {family} state maps ({} rows match, {} rows the reference leaves empty)",
                cmp.rows_matched, cmp.rows_port_only
            ),
            cmp.mismatches.is_empty(),
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = manifest_dir().join("verification/surd/data/reference_cases.txt");
    let cases = load_reference_cases(&path)?;
    let mut report = Report::new("port against the SURD-states reference implementation");
    println!("  {} reference tables from {}", cases.len(), path.display());

    for case in &cases {
        let dense = CausalTensor::new(case.table.clone(), case.shape.clone())?;
        match surd_states(&dense, MaxOrder::Max) {
            Ok(result) => check_case(&mut report, case, &result, "surd_states"),
            Err(e) => report.check(&format!("{}: surd_states returned {e}", case.name), false),
        }

        let optional: Vec<Option<f64>> = case.table.iter().copied().map(Some).collect();
        let optional = CausalTensor::new(optional, case.shape.clone())?;
        match surd_states_cdl(&optional, MaxOrder::Max) {
            Ok(result) => check_case(&mut report, case, &result, "surd_states_cdl"),
            Err(e) => report.check(
                &format!("{}: surd_states_cdl returned {e}", case.name),
                false,
            ),
        }
    }

    report.finish();
    Ok(())
}
