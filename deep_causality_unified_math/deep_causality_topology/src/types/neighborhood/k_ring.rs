/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `KRing<const K>` — Chebyshev-distance-≤-K neighborhood on `LatticeComplex<D>`.
//!
//! Generalizes `Moore` (which is `KRing<1>`): yields up to `(2K + 1)^D − 1` cells per
//! target, trimmed near open boundaries. Every neighbor is listed once: on a periodic axis shorter
//! than `2K + 1` cells the wrapped offsets coincide and the count is smaller.

use crate::traits::neighborhood::{CellId, Neighborhood};
use crate::types::lattice_complex::LatticeComplex;
use std::vec;

/// Chebyshev-distance-≤-K neighborhood on `LatticeComplex<D>` top cells.
///
/// `KRing<1>` is equivalent to `Moore`. Grid-only by design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KRing<const K: usize>;

/// Concrete iterator returned by `<KRing<K> as Neighborhood<LatticeComplex<D>>>::neighbors`.
pub struct KRingIter {
    inner: vec::IntoIter<CellId>,
}

impl Iterator for KRingIter {
    type Item = CellId;
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

impl<const K: usize, const D: usize, R: deep_causality_algebra::RealField>
    Neighborhood<LatticeComplex<D, R>> for KRing<K>
{
    type Iter<'a>
        = KRingIter
    where
        LatticeComplex<D, R>: 'a;

    fn neighbors<'a>(&self, complex: &'a LatticeComplex<D, R>, cell: CellId) -> Self::Iter<'a> {
        KRingIter {
            inner: super::chebyshev_neighbors(complex, cell, K).into_iter(),
        }
    }
}
