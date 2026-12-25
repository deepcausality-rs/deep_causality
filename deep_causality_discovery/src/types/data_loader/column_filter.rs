/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Column selection shared by the CSV and the Parquet loader.

/// Returns the file indices of the columns to load, in file order.
///
/// `names` holds the column names of the file, or `None` when the file carries none. A column is
/// kept when `selected` is `None` or lists its name, and `excluded` does not list its index.
///
/// # Errors
/// Returns a message when `excluded` holds an index outside `0..width`, when `selected` names a
/// column the file does not have or the file has no names, and when no column remains.
pub(crate) fn kept_columns(
    names: Option<&[&str]>,
    width: usize,
    selected: Option<&[String]>,
    excluded: &[usize],
) -> Result<Vec<usize>, String> {
    let is_selected: Vec<bool> = match (selected, names) {
        (None, _) => vec![true; width],
        (Some(_), None) => {
            return Err("selecting columns by name needs a header row".to_string());
        }
        (Some(selected), Some(names)) => {
            if let Some(missing) = selected.iter().find(|s| !names.contains(&s.as_str())) {
                return Err(format!("the file has no column named '{missing}'"));
            }
            names
                .iter()
                .map(|name| selected.iter().any(|s| s == name))
                .collect()
        }
    };
    if let Some(index) = excluded.iter().find(|&&i| i >= width) {
        return Err(format!(
            "excluded column index {index} is out of range for {width} columns"
        ));
    }
    let kept: Vec<usize> = (0..width)
        .filter(|i| is_selected[*i] && !excluded.contains(i))
        .collect();
    if kept.is_empty() {
        return Err("no column remains after selection and exclusion".to_string());
    }
    Ok(kept)
}
