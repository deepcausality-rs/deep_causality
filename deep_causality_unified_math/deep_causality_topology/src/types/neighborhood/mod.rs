/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Concrete neighborhood strategies for the `Neighborhood<K: ChainComplex>` trait.
//!
//! Two layers:
//!   * **Chain-complex-generic**: `FaceAdjacent`, `CofaceAdjacent` — defined via ∂ / δ
//!     on any `ChainComplex`. Work for simplicial, cubical, and user-defined complexes.
//!   * **Grid-only**: `VonNeumann`, `Moore`, `KRing<const K>` — implemented for
//!     `LatticeComplex<D>` only. They rely on the regular-grid coordinate structure and
//!     Chebyshev metric, which have no principled simplicial analogue.
//!
//! Users add their own strategies (anisotropic LIDAR cones, half-space RF, etc.) by
//! implementing `Neighborhood<K>` for their own zero-sized types — no fork needed.

mod coface_adjacent;
mod face_adjacent;
mod k_ring;
mod moore;
mod von_neumann;

pub use coface_adjacent::{CofaceAdjacent, CofaceAdjacentIter};
pub use face_adjacent::{FaceAdjacent, FaceAdjacentIter};
pub use k_ring::{KRing, KRingIter};
pub use moore::{Moore, MooreIter};
pub use von_neumann::{VonNeumann, VonNeumannIter};

// ---------------------------------------------------------------------------
// Shared grid coordinate helpers for `LatticeComplex<D>` strategies.
//
// Top-cell linear index ↔ grid position. Convention matches `LatticeCellIterator`
// for grade D: position[0] varies fastest, then position[1], etc. Valid position
// range per dimension is `0..shape[i]` for periodic axes and `0..shape[i]-1` for
// open axes (since open top cubes need at least one cell to their right).
// ---------------------------------------------------------------------------

use crate::traits::neighborhood::CellId;
use crate::types::lattice_complex::LatticeComplex;

/// Maximum coordinate (exclusive upper bound) for top-cube positions along axis `axis`.
fn top_axis_range<const D: usize, R: deep_causality_algebra::RealField>(
    complex: &LatticeComplex<D, R>,
    axis: usize,
) -> usize {
    let shape = complex.shape()[axis];
    if complex.periodic()[axis] {
        shape
    } else if shape == 0 {
        0
    } else {
        shape - 1
    }
}

/// Linear cell_id → grid position for top cubes. `None` if `cell_id` is out of range.
#[allow(clippy::needless_range_loop)]
pub(super) fn cell_id_to_top_pos<const D: usize, R: deep_causality_algebra::RealField>(
    complex: &LatticeComplex<D, R>,
    cell_id: CellId,
) -> Option<[usize; D]> {
    let mut pos = [0usize; D];
    let mut remaining = cell_id;
    for i in 0..D {
        let dim_max = top_axis_range(complex, i);
        if dim_max == 0 {
            return None;
        }
        pos[i] = remaining % dim_max;
        remaining /= dim_max;
    }
    if remaining == 0 { Some(pos) } else { None }
}

/// Grid position → linear cell_id. `None` if any coordinate is out of range.
#[allow(clippy::needless_range_loop)]
pub(super) fn top_pos_to_cell_id<const D: usize, R: deep_causality_algebra::RealField>(
    complex: &LatticeComplex<D, R>,
    pos: [usize; D],
) -> Option<CellId> {
    let mut cell_id = 0usize;
    let mut stride = 1usize;
    for i in 0..D {
        let dim_max = top_axis_range(complex, i);
        if pos[i] >= dim_max {
            return None;
        }
        cell_id += pos[i] * stride;
        stride *= dim_max;
    }
    Some(cell_id)
}

/// Shift one coordinate by `delta`. Honors periodic vs open boundaries.
/// Returns `None` if the shifted coordinate lies outside an open boundary.
pub(super) fn shift_coord<const D: usize, R: deep_causality_algebra::RealField>(
    complex: &LatticeComplex<D, R>,
    axis: usize,
    coord: usize,
    delta: i64,
) -> Option<usize> {
    let dim_max = top_axis_range(complex, axis);
    if dim_max == 0 {
        return None;
    }
    // `i128` holds every coordinate and every sum with an offset.
    let (raw, extent) = (coord as i128 + i128::from(delta), dim_max as i128);
    if complex.periodic()[axis] {
        Some(raw.rem_euclid(extent) as usize)
    } else if raw < 0 || raw >= extent {
        None
    } else {
        Some(raw as usize)
    }
}

/// The top cells at Chebyshev distance `1..=k` from `cell`, each listed once; empty when `cell`
/// is out of range. Offsets ascend along each axis and `position[0]` varies fastest. On a periodic
/// axis shorter than `2k + 1` cells several offsets reach the same coordinate, which counts once.
pub(super) fn chebyshev_neighbors<const D: usize, R: deep_causality_algebra::RealField>(
    complex: &LatticeComplex<D, R>,
    cell: CellId,
    k: usize,
) -> Vec<CellId> {
    let Some(pos) = cell_id_to_top_pos(complex, cell) else {
        return Vec::new();
    };
    let mut ids: Vec<CellId> = vec![0];
    let mut stride = 1usize;
    for (axis, &p) in pos.iter().enumerate() {
        let extent = top_axis_range(complex, axis);
        let coords: Vec<usize> = if complex.periodic()[axis] {
            let count = k.saturating_mul(2).saturating_add(1).min(extent);
            let back = k % extent;
            let start = if p >= back {
                p - back
            } else {
                extent - (back - p)
            };
            let before_wrap = count.min(extent - start);
            (start..start + before_wrap)
                .chain(0..count - before_wrap)
                .collect()
        } else {
            (p.saturating_sub(k)..=p.saturating_add(k).min(extent - 1)).collect()
        };
        ids = coords
            .iter()
            .flat_map(|&coord| ids.iter().map(move |&id| id + coord * stride))
            .collect();
        stride *= extent;
    }
    ids.retain(|&id| id != cell);
    ids
}
