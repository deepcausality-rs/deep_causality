/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Shared helpers for the SURD verification examples. Each example uses a subset.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// This crate's directory, relative to the workspace root.
const PACKAGE_DIR: &str = "deep_causality_algorithms";

/// The directory holding this crate's `Cargo.toml`, resolved at run time.
///
/// Cargo exports `CARGO_MANIFEST_DIR` into the process it launches for `cargo run`, and Bazel
/// exports the workspace root as `BUILD_WORKSPACE_DIRECTORY`. Both land on the same directory in
/// the source tree, so the harnesses read the bundled reference tables from the same place.
pub fn manifest_dir() -> PathBuf {
    if let Some(workspace_root) = std::env::var_os("BUILD_WORKSPACE_DIRECTORY") {
        return PathBuf::from(workspace_root).join(PACKAGE_DIR);
    }

    if let Some(manifest_dir) = std::env::var_os("CARGO_MANIFEST_DIR") {
        return PathBuf::from(manifest_dir);
    }

    // Neither build system is driving: resolve against the current directory, which is the
    // workspace root for a binary invoked from there.
    PathBuf::from(PACKAGE_DIR)
}

/// A state map captured from the reference: its shape and its row-major values.
pub struct ReferenceMap {
    pub shape: Vec<usize>,
    pub values: Vec<f64>,
}

/// One joint table together with everything the reference `surd_states` returned for it.
///
/// Keys are the 1-based source-variable indices of a combination, ascending.
pub struct ReferenceCase {
    pub name: String,
    pub shape: Vec<usize>,
    pub table: Vec<f64>,
    pub info_leak: f64,
    pub mutual_info: BTreeMap<Vec<usize>, f64>,
    pub redundant_info: BTreeMap<Vec<usize>, f64>,
    pub synergistic_info: BTreeMap<Vec<usize>, f64>,
    pub redundant_states: BTreeMap<Vec<usize>, ReferenceMap>,
    pub unique_states: BTreeMap<Vec<usize>, ReferenceMap>,
    pub synergistic_states: BTreeMap<Vec<usize>, ReferenceMap>,
}

fn invalid(message: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}

fn parse_floats<'a>(fields: impl Iterator<Item = &'a str>) -> std::io::Result<Vec<f64>> {
    fields
        .map(|field| {
            field
                .parse::<f64>()
                .map_err(|e| invalid(format!("bad number '{field}': {e}")))
        })
        .collect()
}

fn parse_indices(field: &str, separator: char) -> std::io::Result<Vec<usize>> {
    field
        .split(separator)
        .map(|part| {
            part.parse::<usize>()
                .map_err(|e| invalid(format!("bad index '{part}': {e}")))
        })
        .collect()
}

/// Parses a reference capture written by `reference/capture_reference_cases.py`.
///
/// The file is a sequence of blocks. Each block opens with `case <name>` and closes with `end`;
/// in between, every line is a tag followed by its fields:
///
/// ```text
/// shape <d0> <d1> ...            dimensions of the joint table, target first
/// p <v> ...                      the table, row-major
/// leak <v>                       information leak
/// mi|ir|is <i,j,..> <v>          mutual, redundant-or-unique, synergistic information
/// rd|un|sy <i,j,..> <AxBx..> <v> ...   a state map: key, shape, row-major values
/// ```
pub fn load_reference_cases(path: &Path) -> std::io::Result<Vec<ReferenceCase>> {
    let text = std::fs::read_to_string(path)?;
    let mut cases = Vec::new();
    let mut current: Option<ReferenceCase> = None;

    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(tag) = fields.next() else {
            continue;
        };
        if tag == "case" {
            current = Some(ReferenceCase {
                name: fields.next().unwrap_or_default().to_string(),
                shape: Vec::new(),
                table: Vec::new(),
                info_leak: f64::NAN,
                mutual_info: BTreeMap::new(),
                redundant_info: BTreeMap::new(),
                synergistic_info: BTreeMap::new(),
                redundant_states: BTreeMap::new(),
                unique_states: BTreeMap::new(),
                synergistic_states: BTreeMap::new(),
            });
            continue;
        }
        if tag == "end" {
            if let Some(case) = current.take() {
                cases.push(case);
            }
            continue;
        }
        let case = current
            .as_mut()
            .ok_or_else(|| invalid(format!("'{tag}' line outside a case block")))?;
        match tag {
            "shape" => {
                case.shape = fields
                    .map(|f| {
                        f.parse::<usize>()
                            .map_err(|e| invalid(format!("bad dimension '{f}': {e}")))
                    })
                    .collect::<std::io::Result<_>>()?
            }
            "p" => case.table = parse_floats(fields)?,
            "leak" => {
                case.info_leak = parse_floats(fields)?
                    .first()
                    .copied()
                    .ok_or_else(|| invalid("leak line without a value".to_string()))?
            }
            "mi" | "ir" | "is" => {
                let key = parse_indices(fields.next().unwrap_or_default(), ',')?;
                let value = parse_floats(fields)?
                    .first()
                    .copied()
                    .ok_or_else(|| invalid(format!("'{tag}' line without a value")))?;
                match tag {
                    "mi" => case.mutual_info.insert(key, value),
                    "ir" => case.redundant_info.insert(key, value),
                    _ => case.synergistic_info.insert(key, value),
                };
            }
            "rd" | "un" | "sy" => {
                let key = parse_indices(fields.next().unwrap_or_default(), ',')?;
                let shape = parse_indices(fields.next().unwrap_or_default(), 'x')?;
                let values = parse_floats(fields)?;
                if values.len() != shape.iter().product::<usize>() {
                    return Err(invalid(format!(
                        "case {}: '{tag}' map {key:?} has {} values for shape {shape:?}",
                        case.name,
                        values.len()
                    )));
                }
                let map = ReferenceMap { shape, values };
                match tag {
                    "rd" => case.redundant_states.insert(key, map),
                    "un" => case.unique_states.insert(key, map),
                    _ => case.synergistic_states.insert(key, map),
                };
            }
            other => return Err(invalid(format!("unknown tag '{other}'"))),
        }
    }
    Ok(cases)
}

/// A pass/fail reporter that tracks an overall verdict and exits non-zero on failure, so the
/// example is usable in CI.
pub struct Report {
    label: String,
    failed: usize,
    total: usize,
}

impl Report {
    pub fn new(label: &str) -> Self {
        println!("=== SURD verification: {label} ===");
        Self {
            label: label.to_string(),
            failed: 0,
            total: 0,
        }
    }

    /// Records one check and prints its `PASS`/`FAIL` line.
    pub fn check(&mut self, what: &str, passed: bool) {
        self.total += 1;
        if passed {
            println!("  PASS  {what}");
        } else {
            self.failed += 1;
            println!("  FAIL  {what}");
        }
    }

    /// Prints the verdict and exits with status 1 when any check failed.
    pub fn finish(self) {
        if self.failed == 0 {
            println!("RESULT: PASS ({} checks) — {}", self.total, self.label);
        } else {
            println!(
                "RESULT: FAIL ({} of {} checks failed) — {}",
                self.failed, self.total, self.label
            );
            std::process::exit(1);
        }
    }
}
