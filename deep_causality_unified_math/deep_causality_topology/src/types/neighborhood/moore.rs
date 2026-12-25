/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `Moore` — Moore neighborhood on a regular grid (top-cube cells of `LatticeComplex<D>`).
//!
//! All cells at Chebyshev distance ≤ 1 from the target, excluding the target itself.
//! Yields up to `3^D − 1` neighbors per cell (8 in 2D, 26 in 3D), trimmed near open
//! boundaries. Every neighbor is listed once: on a periodic axis of one or two cells the wrapped
//! offsets coincide and the count is smaller.

use crate::traits::neighborhood::{CellId, Neighborhood};
use crate::types::lattice_complex::LatticeComplex;
use std::vec;

/// Moore neighborhood on `LatticeComplex<D>` top cells (Chebyshev distance = 1).
///
/// Grid-only by design: the regular coordinate / Chebyshev-metric structure has no
/// principled simplicial analogue (see design D5).
///
/// `Moore` is implemented only for `Neighborhood<LatticeComplex<D>>` — not for
/// `SimplicialComplex<_>` or any other chain complex. The following snippet MUST fail
/// to compile:
///
/// ```compile_fail
/// use deep_causality_topology::{Moore, Neighborhood, SimplicialComplex, SimplicialComplexBuilder, Simplex};
/// let complex: SimplicialComplex<f64> = SimplicialComplexBuilder::new(2).build().unwrap();
/// // Moore does not implement Neighborhood<SimplicialComplex<f64>>:
/// let _ = Moore.neighbors(&complex, 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moore;

/// Concrete iterator returned by `<Moore as Neighborhood<LatticeComplex<D>>>::neighbors`.
pub struct MooreIter {
    inner: vec::IntoIter<CellId>,
}

impl Iterator for MooreIter {
    type Item = CellId;
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

impl<const D: usize, R: deep_causality_algebra::RealField> Neighborhood<LatticeComplex<D, R>>
    for Moore
{
    type Iter<'a>
        = MooreIter
    where
        LatticeComplex<D, R>: 'a;

    fn neighbors<'a>(&self, complex: &'a LatticeComplex<D, R>, cell: CellId) -> Self::Iter<'a> {
        MooreIter {
            inner: super::chebyshev_neighbors(complex, cell, 1).into_iter(),
        }
    }
}
