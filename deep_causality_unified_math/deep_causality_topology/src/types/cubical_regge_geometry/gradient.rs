/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Regge-action gradient for `CubicalReggeGeometry<D, R, S>` — Phase R6.
//!
//! Closed form on axis-aligned cubical lattices. The dihedral angle is
//! identically `π/2` regardless of edge lengths (see the `curvature` module
//! header), so the deficit angle `(4 − n) · π/2` carries no edge-length
//! sensitivity — `n` is the incident top-cube count, a purely combinatorial
//! quantity. All edge-length sensitivity of the action flows through the
//! hinge volume `vol(h)`:
//!
//! ```text
//! S_R = Σ_h  vol(h) · deficit(h)
//!
//! ∂S_R/∂L_i = Σ_{h : L_i is a factor of vol(h)}  (∂vol(h)/∂L_i) · deficit(h)
//! ```
//!
//! `vol(h)` is the product of the lengths of the edges that leave the base
//! vertex of `h` along its axes (see `cell_volume`), so `∂vol(h)/∂L_i` is the
//! product of the other factors: the volume of the face of `h` at the same
//! vertex without the axis of edge `i`. An edge of `h` that does not start at
//! the base vertex is not a factor and contributes nothing.
//!
//! ## Per-dimension behaviour
//!
//! - **D = 2** — hinges are vertices (0-cells) with empty orientation; the
//!   hinge volume is the empty product `R::one()`, so `∂vol/∂L_i = 0` for
//!   every edge and the gradient is identically zero. The 2D action depends
//!   only on the deficit pattern, not on edge lengths.
//! - **D = 3** — hinges are edges (1-cells); each hinge contributes to
//!   exactly one edge (itself) with `∂vol/∂L_h = 1`. So
//!   `gradient[edge_id] = deficit(edge_id)`.
//! - **D = 4** — hinges are squares (2-cells); each square has two axes in
//!   its orientation and contributes to the two edges at its base vertex. The
//!   contribution to each edge is the *other* axis length times the deficit.
//!
//! ## Locality
//!
//! Edge `i`'s gradient entry depends only on the `(D−1 choose D−3)` hinges that
//! share its base vertex and contain its axis.
//!
//! Property tests in
//! `tests/types/cubical_regge_geometry/regge_gradient_tests.rs` confirm the
//! closed form against a central finite-difference estimate
//! `(S(L + ε·δ_i) − S(L − ε·δ_i)) / (2ε)` to ~5 significant figures, and
//! verify the unit-edge equilibrium claim that the unit-length configuration
//! is a stationary point only when there is no boundary curvature.

use super::{CubicalReggeGeometry, Euclidean, Lorentzian, SignatureMarker};
use crate::traits::chain_complex::ChainComplex;
use crate::types::lattice_complex::{LatticeCell, LatticeComplex};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_num_complex::Complex;

impl<const D: usize, R: RealField + FromPrimitive, S: SignatureMarker>
    CubicalReggeGeometry<D, R, S>
{
    /// Real-valued hinge gradient sum, shared by the Euclidean and Lorentzian
    /// variants. Returns `∂(hinge_action_sum)/∂L_i` for every edge `i` in the
    /// lattice's canonical `iter_cells(1)` ordering.
    ///
    /// The deficit angle is signature-independent (purely combinatorial on
    /// axis-aligned cubical), so the per-edge derivative does not depend on
    /// `S`. The Euclidean wrapper returns this directly; the Lorentzian
    /// wrapper multiplies by `i` per the Wick-rotated action convention.
    pub(super) fn hinge_gradient_sum(&self, complex: &LatticeComplex<D, R>) -> Vec<R> {
        let num_edges = complex.num_cells(1);
        let mut grad = vec![R::zero(); num_edges];

        if D < 2 {
            return grad;
        }

        for (hinge_id, hinge) in complex.iter_cells(D - 2).enumerate() {
            let deficit = self.deficit_angle(complex, hinge_id);
            if deficit == R::zero() {
                continue;
            }
            let position = *hinge.position();
            let orientation = hinge.orientation();

            for axis in 0..D {
                let axis_bit = 1u32 << axis;
                if (orientation & axis_bit) != 0 {
                    let others = LatticeCell::new(position, orientation & !axis_bit);
                    let edge_id = complex.edge_index(position, axis);
                    grad[edge_id] += self.cell_volume(complex, &others) * deficit;
                }
            }
        }

        grad
    }

    /// Single-edge gradient: `∂(hinge_action_sum)/∂L_e` for one edge only.
    ///
    /// Equal to entry `edge_id` of the full gradient vector. For an edge at
    /// position `p` along axis `a`, the hinges whose volume has `L_e` as a factor
    /// are the `(D−1 choose D−3)` cells at position `p` whose `D − 2` axes include
    /// `a`: the edge itself for D = 3, three squares for D = 4. The cost does not
    /// depend on the size of the lattice, which is what `metropolis_update` needs.
    ///
    /// Returns `R::zero()` for `D < 3` (no hinge has an edge) or out-of-range
    /// `edge_id`.
    pub fn hinge_gradient_at_edge(&self, complex: &LatticeComplex<D, R>, edge_id: usize) -> R {
        if D < 3 {
            return R::zero();
        }
        let Some((position, axis)) = complex.edge_id_to_position_axis(edge_id) else {
            return R::zero();
        };

        let axis_bit = 1u32 << axis;
        let mut total = R::zero();
        for orientation in 0..(1u32 << D) {
            if (orientation & axis_bit) == 0 || orientation.count_ones() as usize != D - 2 {
                continue;
            }
            // `None` when the cell would extend past an open end of the lattice.
            let Some(hinge_id) = complex.cell_index(&LatticeCell::new(position, orientation))
            else {
                continue;
            };
            let deficit = self.deficit_angle(complex, hinge_id);
            if deficit == R::zero() {
                continue;
            }
            let others = LatticeCell::new(position, orientation & !axis_bit);
            total += self.cell_volume(complex, &others) * deficit;
        }

        total
    }
}

/// Euclidean-only `regge_gradient` returning `Vec<R>`.
impl<const D: usize, R: RealField + FromPrimitive> CubicalReggeGeometry<D, R, Euclidean> {
    /// Closed-form gradient of the discrete Regge action with respect to each
    /// edge length, indexed by `edge_index` in the lattice's canonical
    /// `iter_cells(1)` order.
    ///
    /// Result length always equals `complex.num_cells(1)`. For `D < 2` the
    /// vector is all zeros (the action is empty). For `D = 2` the vector is
    /// also all zeros (hinges are vertices with empty product volume = 1).
    /// For `D ≥ 3` the entries are generically non-zero on open lattices
    /// (where boundary hinges carry deficit) and zero on periodic lattices
    /// (where every hinge has deficit 0).
    pub fn regge_gradient(&self, complex: &LatticeComplex<D, R>) -> Vec<R> {
        self.hinge_gradient_sum(complex)
    }

    /// Single-edge `∂S_R/∂L_e`, equal to `self.regge_gradient(complex)[edge_id]`
    /// at a cost that does not depend on the size of the lattice.
    pub fn regge_gradient_at_edge(&self, complex: &LatticeComplex<D, R>, edge_id: usize) -> R {
        self.hinge_gradient_at_edge(complex, edge_id)
    }
}

/// Lorentzian-only `regge_gradient` returning `Vec<Complex<R>>`.
///
/// Under the Wick-rotated convention `S_L = i · S_E` (see
/// `regge_action_lorentzian`), the Lorentzian gradient is also purely
/// imaginary: `∂S_L/∂L_i = i · ∂S_E/∂L_i`. Every returned entry has
/// `re = 0` and `im = ∂(hinge_action_sum)/∂L_i`.
impl<const D: usize, R: RealField + FromPrimitive> CubicalReggeGeometry<D, R, Lorentzian> {
    /// Closed-form gradient of the discrete Lorentzian Regge action with
    /// respect to each edge length, indexed by `edge_index`. Purely imaginary
    /// under the chosen Wick-rotation convention.
    pub fn regge_gradient(&self, complex: &LatticeComplex<D, R>) -> Vec<Complex<R>> {
        self.hinge_gradient_sum(complex)
            .into_iter()
            .map(|im| Complex { re: R::zero(), im })
            .collect()
    }

    /// Single-edge Lorentzian gradient component; purely imaginary by
    /// construction.
    pub fn regge_gradient_at_edge(
        &self,
        complex: &LatticeComplex<D, R>,
        edge_id: usize,
    ) -> Complex<R> {
        Complex {
            re: R::zero(),
            im: self.hinge_gradient_at_edge(complex, edge_id),
        }
    }
}
