/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use super::LatticeCell;
use super::LatticeComplex;

use std::sync::Arc;

/// The Poincaré dual view of a lattice.
///
/// For a D-dimensional lattice, a primal k-cell corresponds to a dual (D-k)-cell.
/// This structure is essential for discrete exterior calculus (Hodge star).
pub struct DualLatticeComplex<const D: usize, R: deep_causality_algebra::RealField> {
    primal: Arc<LatticeComplex<D, R>>,
}

impl<const D: usize, R: deep_causality_algebra::RealField> DualLatticeComplex<D, R> {
    /// Create the dual of a primal lattice.
    pub fn new(primal: LatticeComplex<D, R>) -> Self {
        Self {
            primal: Arc::new(primal),
        }
    }

    /// Create from an Arc.
    pub fn new_arc(primal: Arc<LatticeComplex<D, R>>) -> Self {
        Self { primal }
    }

    /// Access the primal lattice.
    pub fn primal(&self) -> &LatticeComplex<D, R> {
        &self.primal
    }

    /// Map a primal k-cell to its dual (D-k)-cell.
    ///
    /// The dual cell keeps the integer position and takes the complement of the orientation mask,
    /// so it spans exactly the axes the primal cell does not. The dual grid is staggered by half a
    /// cell against the primal one; that offset has no integer coordinate and is not represented.
    ///
    /// The map is an involution: `dual_cell(dual_cell(c)) == c`.
    pub fn dual_cell(&self, cell: &LatticeCell<D>) -> LatticeCell<D> {
        let dual_orientation = (!cell.orientation()) & ((1 << D) - 1);

        LatticeCell::new(*cell.position(), dual_orientation)
    }

    /// The coboundary `δc` of a primal k-cell, as a chain of the (k+1)-cells of the primal lattice.
    ///
    /// `δ` is the transpose of the boundary operator: the coefficient of `σ` in `δc` equals the
    /// coefficient of `c` in `∂σ`. For each axis `j` the cell does not span there are up to two
    /// terms, the (k+1)-cell that ends at `c` and the one that starts at `c`. With `s` the number
    /// of axes below `j` that `c` spans, they carry the signs `(-1)^s` and `-(-1)^s`.
    ///
    /// A periodic axis wraps; on an open axis a (k+1)-cell outside the lattice is omitted. A cell
    /// that is not part of the lattice has an empty coboundary. On a periodic axis of extent one
    /// both terms name the same cell and cancel, as they do in
    /// [`LatticeComplex::boundary`](crate::LatticeComplex::boundary).
    pub fn coboundary(&self, cell: &LatticeCell<D>) -> Vec<(LatticeCell<D>, i8)> {
        let mut co_chain = Vec::new();
        if self.primal.cell_index(cell).is_none() {
            return co_chain;
        }

        let mut sign: i8 = 1;
        for (axis, &extent) in self.primal.shape().iter().enumerate() {
            if cell.orientation() & (1 << axis) != 0 {
                sign = -sign;
                continue;
            }

            let orientation = cell.orientation() | (1 << axis);

            // The (k+1)-cell whose front face is `cell` starts one step before it.
            let mut before = *cell.position();
            let start = match before[axis] {
                0 if self.primal.periodic()[axis] => Some(extent - 1),
                p => p.checked_sub(1),
            };
            if let Some(start) = start {
                before[axis] = start;
                co_chain.push((LatticeCell::new(before, orientation), sign));
            }

            // The (k+1)-cell whose back face is `cell` starts at the same position.
            let after = LatticeCell::new(*cell.position(), orientation);
            if self.primal.cell_index(&after).is_some() {
                co_chain.push((after, -sign));
            }
        }

        co_chain
    }
}
