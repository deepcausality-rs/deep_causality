/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::TopologyError;
use crate::traits::cell::Cell;
use crate::types::cell_complex::CellComplex;

use std::hash::Hash;

/// A cell in a hexagonal honeycomb lattice.
///
/// Vertices are sites. Edges are bonds. Faces are hexagons.
///
/// The unit cell `(r, c)` holds the sites `A(r, c)` and `B(r, c)`. Its bonds run from `A(r, c)` to
/// `B(r, c)`, to `B(r, c-1)` and to `B(r-1, c)`; its hexagon is the one that contains the bond
/// `A(r, c)–B(r, c)` and the unit cells `(r, c+1)`, `(r-1, c+1)` and `(r-1, c)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HoneycombCell {
    /// Dimension (0=vertex, 1=edge, 2=hexagon)
    dim: usize,
    /// Unique identifier for the cell within its dimension.
    id: usize,
    /// Coordinates: [row, col, subtype]
    /// Subtypes:
    /// Dim 0: 0=SiteA, 1=SiteB
    /// Dim 1: 0=Bond(A-B), 1=Bond(A-B_left), 2=Bond(A-B_top)
    /// Dim 2: 0=Hexagon
    coords: [usize; 3],
    /// Lattice extent [rows, cols], needed for consistent ID calculation and for wrapping.
    size: [usize; 2],
}

impl HoneycombCell {
    /// Number of cells of dimension `dim` that one unit cell labels.
    const PER_UNIT: [usize; 3] = [2, 3, 1];

    fn new(dim: usize, coords: [usize; 3], size: [usize; 2]) -> Self {
        let [r, c, subtype] = coords;
        Self {
            dim,
            id: Self::PER_UNIT[dim] * (r * size[1] + c) + subtype,
            coords,
            size,
        }
    }
}

/// The index one step before `i` on a ring of `extent` positions.
fn step_back(i: usize, extent: usize) -> usize {
    (i + extent - 1) % extent
}

impl Cell for HoneycombCell {
    fn dim(&self) -> usize {
        self.dim
    }

    /// The oriented boundary chain.
    ///
    /// A bond is oriented from its `A` site to its `B` site, so its boundary is `B - A`. A hexagon
    /// is traversed starting along the bond `A(r, c) → B(r, c)`, and the three bonds met against
    /// their orientation carry `-1`.
    fn boundary(&self) -> Vec<(Self, i8)> {
        let [r, c, subtype] = self.coords;
        let [rows, cols] = self.size;
        let site = |r, c, t| Self::new(0, [r, c, t], self.size);
        let bond = |r, c, t| Self::new(1, [r, c, t], self.size);

        match self.dim {
            1 => {
                let b = match subtype {
                    0 => site(r, c, 1),
                    1 => site(r, step_back(c, cols), 1),
                    _ => site(step_back(r, rows), c, 1),
                };
                vec![(b, 1), (site(r, c, 0), -1)]
            }
            2 => {
                let right = (c + 1) % cols;
                let above = step_back(r, rows);
                vec![
                    (bond(r, c, 0), 1),
                    (bond(r, right, 1), -1),
                    (bond(r, right, 2), 1),
                    (bond(above, right, 0), -1),
                    (bond(above, right, 1), 1),
                    (bond(r, c, 2), -1),
                ]
            }
            _ => vec![],
        }
    }
}

/// Honeycomb (hexagonal) lattice in 2D.
/// Used in graphene, Haldane model, Kitaev model.
pub struct HoneycombLattice {
    size: [usize; 2],
    periodic: [bool; 2],
}

impl HoneycombLattice {
    pub fn new(size: [usize; 2], periodic: [bool; 2]) -> Self {
        Self { size, periodic }
    }

    pub fn size(&self) -> &[usize; 2] {
        &self.size
    }

    pub fn periodic(&self) -> &[bool; 2] {
        &self.periodic
    }

    /// Convert to CellComplex for homology computations.
    ///
    /// Every unit cell contributes its two sites and the bond between them. The bond to the unit
    /// cell on the left, the bond to the one above, and the hexagon exist where all their sites do:
    /// everywhere along a periodic axis, and away from the first column, the first row, and the
    /// first row and last column respectively along an open one.
    ///
    /// The open lattice is therefore a contractible patch and the fully periodic one a torus.
    ///
    /// # Errors
    ///
    /// Those of [`CellComplex::from_cells`]. The cells generated here are closed under the
    /// boundary, so none is expected.
    pub fn as_cell_complex(&self) -> Result<CellComplex<HoneycombCell>, TopologyError> {
        let [rows, cols] = self.size;
        let [wrap_rows, wrap_cols] = self.periodic;
        let mut cells = Vec::new();

        for r in 0..rows {
            for c in 0..cols {
                let mut push = |dim, subtype| {
                    cells.push(HoneycombCell::new(dim, [r, c, subtype], self.size));
                };
                let has_left = wrap_cols || c > 0;
                let has_right = wrap_cols || c + 1 < cols;
                let has_above = wrap_rows || r > 0;

                push(0, 0);
                push(0, 1);

                push(1, 0);
                if has_left {
                    push(1, 1);
                }
                if has_above {
                    push(1, 2);
                }

                if has_above && has_right {
                    push(2, 0);
                }
            }
        }

        CellComplex::from_cells(cells)
    }
}
