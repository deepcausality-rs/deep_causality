/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Graded (variable-spacing) metric constructors — CFD rung R1 of
//! `variable-grid-geometry.md`.
//!
//! A graded mesh is a *metric state*, not a data structure: it is a `PerEdge` edge-length
//! assignment on an unchanged [`LatticeComplex`], so `d∘d = 0`, the discrete Stokes
//! theorem, and the divergence-free-by-construction property of the Leray projection hold
//! for *any* grading — only accuracy order is at stake, never structure (the headline
//! exactness gate). These constructors evaluate an analytic per-axis stretching law at each
//! edge and delegate to [`CubicalReggeGeometry::from_edge_lengths`]; the operators and Hodge
//! star already dispatch the `PerEdge` variant, so nothing downstream changes.
//!
//! Following the num-crate paradigm, the surface is bound on `RealField + FromPrimitive`
//! (analytic ops + lifting `usize` lattice indices into `R`) — never on the bit-level
//! `Float` trait — so a future scalar type rides these constructors unchanged.

use super::{CubicalReggeGeometry, Euclidean};
use crate::types::lattice_complex::LatticeComplex;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

impl<const D: usize, R: RealField + FromPrimitive> CubicalReggeGeometry<D, R, Euclidean> {
    /// Geometric (constant growth-ratio) graded metric.
    ///
    /// The edge at integer position `pos` along axis `a` is assigned length
    /// `base[a] · ratio[a]^pos`; `ratio[a] == 1` leaves axis `a` uniform at spacing
    /// `base[a]`. This is the standard near-wall family — growth ratios in the
    /// `1.05..1.3` range are typical industrial practice. Produces a `PerEdge` geometry
    /// over `complex` (edge lengths laid out in `iter_cells(1)` order).
    pub fn from_graded_geometric(
        complex: &LatticeComplex<D, R>,
        base: [R; D],
        ratio: [R; D],
    ) -> Self {
        let mut lengths = Vec::new();
        for cell in complex.iter_cells(1) {
            // An edge has exactly one orientation bit set; that bit is its axis.
            let axis = cell.orientation().trailing_zeros() as usize;
            let pos = cell.position()[axis];
            let exponent = R::from_usize(pos).expect("lattice position must fit in R");
            lengths.push(base[axis] * ratio[axis].powf(exponent));
        }
        Self::from_edge_lengths(lengths)
    }

    /// Two-sided hyperbolic-tangent (Vinokur-style) graded metric clustering toward both
    /// ends of a single wall-normal `axis` over a domain of length `total_length`.
    ///
    /// `beta` is the clustering strength; `beta → 0` recovers uniform spacing. The graded
    /// axis is intended to be **open** (wall-bounded); all other axes are left uniform at
    /// unit spacing. Produces a `PerEdge` geometry over `complex`.
    pub fn from_graded_tanh(
        complex: &LatticeComplex<D, R>,
        axis: usize,
        total_length: R,
        beta: R,
    ) -> Self {
        let v = complex.shape()[axis];
        let mut lengths = Vec::new();
        for cell in complex.iter_cells(1) {
            let a = cell.orientation().trailing_zeros() as usize;
            if a == axis && v >= 2 {
                let pos = cell.position()[axis];
                // Edge `pos` spans vertices `pos..pos+1`. The wrapped edge of a
                // (non-physical) periodic graded axis reuses the last spacing.
                let edge = pos.min(v - 2);
                lengths.push(tanh_spacing(edge, v - 1, total_length, beta));
            } else {
                lengths.push(R::one());
            }
        }
        Self::from_edge_lengths(lengths)
    }
}

/// Length of edge `edge` out of `edges` along an axis graded by the two-sided tanh map
/// `x(ξ) = total_length · ½ (1 + tanh(β(ξ − ½)) / tanh(β/2))`, whose vertices sit at
/// `ξ_j = j / edges`.
///
/// Evaluates `tanh a − tanh b = sinh(a − b) / (cosh a · cosh b)`, so the short edges near the
/// ends keep their relative accuracy and stay positive where `tanh` itself rounds to one.
/// Where a hyperbolic function overflows, the common exponentials are cancelled first.
/// Degenerates to uniform spacing as `β → 0`.
fn tanh_spacing<R: RealField + FromPrimitive>(
    edge: usize,
    edges: usize,
    total_length: R,
    beta: R,
) -> R {
    let two = R::one() + R::one();
    let count = R::from_usize(edges).expect("edge count fits in R");
    let half_beta = beta / two;
    let end = half_beta.tanh();
    // β → 0 makes the denominator vanish; the spacing is then uniform.
    if end.abs() < R::epsilon() {
        return total_length / count;
    }
    // |β(ξ_j − ½)|, up to the sign of β.
    let argument = |vertex: usize| {
        let offset = R::from_usize((2 * vertex).abs_diff(edges)).expect("index fits in R");
        half_beta * offset / count
    };
    let (step, a, b) = (beta / count, argument(edge), argument(edge + 1));
    let (sinh, cosh_a, cosh_b) = (step.sinh(), a.cosh(), b.cosh());
    if sinh.is_finite() && cosh_a.is_finite() && cosh_b.is_finite() {
        return total_length * (sinh / cosh_a / cosh_b) / (two * end);
    }
    let (step, a, b) = (step.abs(), a.abs(), b.abs());
    let decay = |x: R| (-(x + x)).exp();
    let ratio = two * (step - a - b).exp() * (R::one() - decay(step))
        / ((R::one() + decay(a)) * (R::one() + decay(b)));
    total_length * ratio / (two * end.abs())
}
