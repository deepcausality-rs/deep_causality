/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

pub mod boundary_operator;

use crate::TopologyError;
use crate::traits::cell::Cell;
use crate::traits::cellular_complex::CellularComplex;
use crate::traits::chain_complex::ChainComplex;
pub use boundary_operator::BoundaryOperator;
use deep_causality_linear::CsrMatrix;
use std::borrow::Cow;
use std::collections::HashMap;
use std::iter::Cloned;
use std::slice::Iter;

/// Concrete cell iterator returned by `<CellComplex<C> as ChainComplex>::cells`.
/// Wraps `Cloned<Iter<'a, C>>` so the GAT `type CellIter<'a>` has a nameable type.
pub struct CellComplexCellIter<'a, C: Cell>(Cloned<Iter<'a, C>>);

impl<'a, C: Cell> Iterator for CellComplexCellIter<'a, C> {
    type Item = C;
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

/// A CW complex with arbitrary cell types.
///
/// This structure holds the explicit collection of cells and their incidence relations.
/// It is more general than a LatticeComplex or SimplicialComplex, allowing for any topology
/// built from cells implementing the `Cell` trait.
pub struct CellComplex<C: Cell> {
    /// `cells[k]` holds the distinct k-cells. The position of a cell is its matrix index.
    cells: Vec<Vec<C>>,
    /// `boundaries[k]` is ∂ₖ for `0 ≤ k ≤ dimension`.
    boundaries: Vec<CsrMatrix<i8>>,
}

impl<C: Cell> CellComplex<C> {
    // --- Constructors ---

    /// Builds the complex from a collection of cells, in any order of dimension.
    ///
    /// A cell listed more than once is kept once. Within a dimension the cells keep the order of
    /// their first occurrence, which fixes the row and column indices of the boundary matrices.
    ///
    /// # Errors
    ///
    /// [`TopologyError::InvalidInput`] when the collection is not closed under the boundary: some
    /// cell names a boundary cell that is not in the collection, or one that is not exactly one
    /// dimension below it. Without that cell `∂ ∘ ∂ = 0` fails. A boundary term with the
    /// coefficient zero names no cell.
    pub fn from_cells(all_cells: Vec<C>) -> Result<Self, TopologyError> {
        // Sort cells by dimension
        let max_dim = all_cells.iter().map(|c| c.dim()).max().unwrap_or(0);
        let mut cells_by_dim: Vec<Vec<C>> = vec![Vec::new(); max_dim + 1];

        for cell in all_cells {
            cells_by_dim[cell.dim()].push(cell);
        }

        // Ensure canonical ordering (if Cell implements Ord? Spec says Eq+Hash).
        // If not Ord, we rely on insertion order.
        // It's better if we deduplicate.
        for dim_cells in cells_by_dim.iter_mut() {
            // Deduplication requires Hash/Eq
            // Efficient: convert to HashSet then back to Vec?
            // Order matters for matrix indices.
            let mut seen = std::collections::HashSet::new();
            dim_cells.retain(|c| seen.insert(c.clone()));
        }

        let boundaries = (0..cells_by_dim.len())
            .map(|k| {
                let faces = k
                    .checked_sub(1)
                    .map_or(&[][..], |below| &cells_by_dim[below]);
                boundary_from_cells(faces, &cells_by_dim[k], k)
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            cells: cells_by_dim,
            boundaries,
        })
    }

    // --- Getters ---

    pub fn cells_vec(&self, k: usize) -> &[C] {
        if k < self.cells.len() {
            &self.cells[k]
        } else {
            &[]
        }
    }

    pub fn dimension(&self) -> usize {
        self.cells.len().saturating_sub(1)
    }

    /// The boundary matrix ∂ₖ, with one row per (k−1)-cell and one column per k-cell.
    ///
    /// The degenerate grades carry the shape their dimension implies, which keeps
    /// `cols(∂ₖ) == rows(∂ₖ₊₁)` at both ends: `∂₀` has no rows and one column per 0-cell, and
    /// `∂ₖ` above the top has one row per (k−1)-cell and no columns.
    pub fn compute_boundary_matrix(&self, k: usize) -> CsrMatrix<i8> {
        self.boundary_matrix(k).into_owned()
    }
}

/// Assembles ∂ₖ of the k-cells `cells` over the (k−1)-cells `faces`.
fn boundary_from_cells<C: Cell>(
    faces: &[C],
    cells: &[C],
    k: usize,
) -> Result<CsrMatrix<i8>, TopologyError> {
    let row_of: HashMap<&C, usize> = faces.iter().enumerate().map(|(i, c)| (c, i)).collect();

    let mut triplets = Vec::new();
    for (j, cell) in cells.iter().enumerate() {
        for (face, coeff) in cell.boundary().into_iter().filter(|(_, c)| *c != 0) {
            let i = *row_of.get(&face).ok_or_else(|| {
                TopologyError::InvalidInput(format!(
                    "the boundary of {k}-cell {j} names a cell that is not among the cells one dimension below"
                ))
            })?;
            triplets.push((i, j, coeff));
        }
    }

    CsrMatrix::from_triplets(faces.len(), cells.len(), &triplets)
        .map_err(|e| TopologyError::InvalidInput(e.to_string()))
}

impl<C: Cell> CellularComplex for CellComplex<C> {
    type CellType = C;
    type CellIter<'a>
        = CellComplexCellIter<'a, C>
    where
        Self: 'a;
    type Metric = ();

    fn cells(&self, k: usize) -> Self::CellIter<'_> {
        CellComplexCellIter(self.cells_vec(k).iter().cloned())
    }
}

impl<C: Cell> ChainComplex for CellComplex<C> {
    fn num_cells(&self, k: usize) -> usize {
        self.cells_vec(k).len()
    }

    fn max_dim(&self) -> usize {
        self.dimension()
    }

    fn boundary_matrix(&self, k: usize) -> Cow<'_, CsrMatrix<i8>> {
        match self.boundaries.get(k) {
            Some(m) => Cow::Borrowed(m),
            None => {
                let rows = k.checked_sub(1).map_or(0, |below| self.num_cells(below));
                Cow::Owned(
                    CsrMatrix::from_triplets(rows, 0, &[])
                        .expect("an empty matrix of a stated shape"),
                )
            }
        }
    }

    fn coboundary_matrix(&self, k: usize) -> Cow<'_, CsrMatrix<i8>> {
        // δₖ = (∂ₖ₊₁)ᵀ, recomputed on each call. No complex reaches grade `usize::MAX`, so
        // saturating yields the same 0 × 0 shape there.
        Cow::Owned(self.boundary_matrix(k.saturating_add(1)).transpose())
    }
}
