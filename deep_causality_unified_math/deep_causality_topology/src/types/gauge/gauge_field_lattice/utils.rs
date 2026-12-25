/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::traits::cellular_complex::CellularComplex;
use crate::{GaugeGroup, LatticeCell, LatticeComplex, LatticeGaugeField, LinkVariable};
use deep_causality_algebra::Field;
use deep_causality_algebra::{ComplexField, DivisionAlgebra, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive};
use std::fmt::Debug;

impl<
    G: GaugeGroup,
    const D: usize,
    M: Field + Copy + Default + PartialOrd + Debug + ComplexField<R> + DivisionAlgebra<R>,
    R: RealField + FromPrimitive + ToPrimitive,
    S,
> LatticeGaugeField<G, D, M, R, S>
{
    /// Get a link, returning identity if not found.
    pub(crate) fn get_link_or_identity(&self, edge: &LatticeCell<D>) -> LinkVariable<G, M, R> {
        self.link(edge)
            .cloned()
            .unwrap_or_else(LinkVariable::identity)
    }

    /// Every plaquette of the lattice once, as `(site, mu, nu)` with `mu < nu`.
    ///
    /// Sites come in the order of `lattice.cells(0)`. On a non-periodic axis the plaquettes that
    /// would leave the lattice are omitted.
    pub(crate) fn plaquettes(&self) -> impl Iterator<Item = ([usize; D], usize, usize)> + '_ {
        self.lattice().cells(0).flat_map(move |cell| {
            let site = *cell.position();
            (0..D)
                .flat_map(move |mu| ((mu + 1)..D).map(move |nu| (site, mu, nu)))
                .filter(|(site, mu, nu)| rectangle_fits(self.lattice(), site, (*mu, 1), (*nu, 1)))
        })
    }
}

/// Whether the rectangle spanned from `site` by `(axis, length)` in two directions lies on the
/// lattice. A periodic axis takes any length; an open axis `d` only up to its last site.
#[inline]
pub(crate) fn rectangle_fits<const D: usize, R: RealField>(
    lattice: &LatticeComplex<D, R>,
    site: &[usize; D],
    (mu, len_mu): (usize, usize),
    (nu, len_nu): (usize, usize),
) -> bool {
    let shape = lattice.shape();
    let periodic = lattice.periodic();
    let axis_fits = |d: usize, len: usize| periodic[d] || len < shape[d] - site[d];
    (0..D).all(|d| site[d] < shape[d]) && axis_fits(mu, len_mu) && axis_fits(nu, len_nu)
}

// ============================================================================
// Flat link indexing
//
// A 1-cell is a base position plus an orientation with exactly one bit set, which maps to
// `site_offset * D + mu`, `site_offset` being row-major over the lattice shape. The index is
// O(1) and needs no hashing, and storing links in it makes iteration ordered: sites in row-major
// order (last axis fastest), and at each site the directions in ascending axis order. That is not
// the order of `lattice.cells(1)`, which is direction-major with axis 0 fastest.
//
// The table has one slot per site per direction. On a non-periodic axis the last site's slot in
// that axis's direction names no edge, and `link_index` rejects it.
// ============================================================================

/// The flat index of an edge, or `None` if it is not a 1-cell of this lattice.
///
/// An edge along a non-periodic axis `mu` whose base sits on the last site of that axis would
/// leave the lattice, so it is rejected, exactly as `lattice.cells(1)` omits it.
#[inline]
pub(crate) fn link_index<const D: usize, R: RealField>(
    lattice: &LatticeComplex<D, R>,
    edge: &LatticeCell<D>,
) -> Option<usize> {
    // A link extends in exactly one dimension. Anything else is a cell of another grade.
    let orientation = edge.orientation();
    if orientation.count_ones() != 1 {
        return None;
    }
    let mu = orientation.trailing_zeros() as usize;
    if mu >= D {
        return None;
    }

    let shape = lattice.shape();
    let pos = edge.position();
    let mut offset = 0usize;
    for d in 0..D {
        if pos[d] >= lattice.valid_positions(d, orientation) {
            return None;
        }
        offset = offset * shape[d] + pos[d];
    }
    Some(offset * D + mu)
}

/// The edge a flat index names. Inverse of [`link_index`] on the valid range.
#[inline]
pub(crate) fn link_cell<const D: usize>(shape: &[usize; D], index: usize) -> LatticeCell<D> {
    let mu = index % D;
    let mut site = index / D;
    let mut position = [0usize; D];
    for d in (0..D).rev() {
        position[d] = site % shape[d];
        site /= shape[d];
    }
    LatticeCell::edge(position, mu)
}

/// The number of slots a lattice of this shape needs: one per site per direction.
#[inline]
pub(crate) fn link_slots<const D: usize>(shape: &[usize; D]) -> usize {
    shape.iter().product::<usize>() * D
}

/// An empty slot table sized for this lattice.
#[inline]
pub(crate) fn alloc_slots<const D: usize, G: GaugeGroup, M, R: RealField>(
    shape: &[usize; D],
) -> Vec<Option<LinkVariable<G, M, R>>> {
    let mut v = Vec::new();
    v.resize_with(link_slots(shape), || None);
    v
}

/// Fold a caller-supplied edge map into the flat table. The map's own iteration order cannot
/// matter, because every entry is written to the slot its edge names. Entries whose key is not an
/// edge of the lattice are dropped.
#[inline]
pub(crate) fn slots_from_map<const D: usize, G: GaugeGroup, M, R: RealField>(
    lattice: &LatticeComplex<D, R>,
    map: std::collections::HashMap<LatticeCell<D>, LinkVariable<G, M, R>>,
) -> Vec<Option<LinkVariable<G, M, R>>> {
    let mut slots = alloc_slots(lattice.shape());
    for (cell, link) in map {
        if let Some(i) = link_index(lattice, &cell) {
            slots[i] = Some(link);
        }
    }
    slots
}
