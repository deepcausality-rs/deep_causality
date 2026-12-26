/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! DEC-native integral diagnostics of an edge-cochain velocity field.
//!
//! All functions take the edge cochain as a raw tensor so both carriers
//! flow in without duplication: pass `state.as_one_form()` for a
//! [`deep_causality_physics::SolenoidalField`] or `v.as_tensor()` for a
//! [`deep_causality_physics::VelocityOneForm`]. The `dec_` prefix keeps the names disjoint
//! from the pointwise kernel vocabulary (`kinetic_energy`,
//! `enstrophy_density_kernel`, …) at the crate root.
//!
//! # References
//! * P. A. Davidson, "Turbulence: An Introduction for Scientists and Engineers," Oxford University
//!   Press (2004), for energy and enstrophy.
//! * H. K. Moffatt, "The degree of knottedness of tangled vortex lines," Journal of Fluid Mechanics
//!   35 (1969), 117–129, for helicity.

use alloc::format;

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{ChainComplex, LatticeCell, LatticeComplex, Manifold};

use crate::solvers::dec::DecNsScalar;
use crate::solvers::dec::dec_ns_rate::require_metric;
use crate::solvers::dec::surface_force::{axis_spacing, sample_velocity, vertex_velocity};
use deep_causality_physics::PhysicsError;

/// Validates a grade-`k` field against the manifold (length and metric)
/// before the `_of` operators evaluate it directly — no scratch
/// manifold and no data-slab copy.
fn validate_field<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    field: &[R],
    k: usize,
) -> Result<(), PhysicsError> {
    let nk = manifold.complex().num_cells(k);
    if field.len() != nk {
        return Err(PhysicsError::DimensionMismatch(format!(
            "dec diagnostics: expected {nk} grade-{k} coefficients, got {}",
            field.len()
        )));
    }
    require_metric("dec diagnostics", manifold).map(|_| ())
}

/// Kinetic energy `E = ½ Σ_e u_e (⋆u)_e` — the discrete `½ ∫ u♭ ∧ ⋆u♭`
/// through the diagonal Hodge star.
///
/// # Errors
/// `PhysicsError::DimensionMismatch` on a wrong edge count;
/// `PhysicsError::TopologyError` when the manifold has no metric or the
/// metric does not hold one length per edge.
pub fn dec_kinetic_energy<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
) -> Result<R, PhysicsError> {
    validate_field(manifold, edge_form.as_slice(), 1)?;
    let star_u = manifold.hodge_star_of(edge_form.as_slice(), 1);
    let half = R::from_f64(0.5)
        // Coverage exemption: 0.5 lifts into every real field.
        .expect("0.5 lifts into R");
    let sum = edge_form
        .as_slice()
        .iter()
        .zip(star_u.as_slice().iter())
        .fold(R::zero(), |acc, (u, su)| acc + *u * *su);
    Ok(sum * half)
}

/// Enstrophy `Z = ½ Σ_f ω_f (⋆ω)_f` with `ω = d u♭`.
///
/// # Errors
/// As [`dec_kinetic_energy`].
pub fn dec_enstrophy<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
) -> Result<R, PhysicsError> {
    validate_field(manifold, edge_form.as_slice(), 1)?;
    let du = manifold.exterior_derivative_of(edge_form.as_slice(), 1);
    let star_w = manifold.hodge_star_of(du.as_slice(), 2);
    let half = R::from_f64(0.5)
        // Coverage exemption: 0.5 lifts into every real field.
        .expect("0.5 lifts into R");
    let sum = du
        .as_slice()
        .iter()
        .zip(star_w.as_slice().iter())
        .fold(R::zero(), |acc, (w, sw)| acc + *w * *sw);
    Ok(sum * half)
}

/// Helicity `H = Σ_c (u♭ ∧ du♭)_c` — the top-form cochain of the wedge,
/// whose coefficients are already cell integrals. Three-dimensional flows
/// only: in any other dimension the quantity is meaningless and the call
/// is rejected.
///
/// # Errors
/// `PhysicsError::DimensionMismatch` when `D != 3` or on a wrong edge
/// count; `PhysicsError::TopologyError` when the manifold has no metric or
/// the metric does not hold one length per edge.
pub fn dec_helicity<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
) -> Result<R, PhysicsError> {
    if D != 3 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "helicity is a 3D invariant (u♭ ∧ du♭ is a 3-form); got D = {D}"
        )));
    }
    validate_field(manifold, edge_form.as_slice(), 1)?;
    let du = manifold.exterior_derivative_of(edge_form.as_slice(), 1);
    let h = manifold
        .wedge(edge_form, 1, &du, 2)
        .map_err(|e| PhysicsError::TopologyError(format!("helicity wedge failed: {e}")))?;
    Ok(h.as_slice().iter().fold(R::zero(), |acc, x| acc + *x))
}

/// Maximum pointwise speed: `sharp` recovers vertex vectors
/// (layout `vertex * D + axis`), the maximum Euclidean norm is returned.
/// Vertices inside an immersed body do not count: next to its surface they
/// carry the extension of the flow that vanishes at the wall, not a flow speed.
///
/// # Errors
/// * `PhysicsError::TopologyError` wrapping a `sharp` failure (wrong edge
///   count), when the manifold has no metric, or when the metric does not
///   hold one length per edge.
/// * `PhysicsError::NumericalInstability` when a squared speed is not
///   finite.
pub fn dec_max_speed<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
) -> Result<R, PhysicsError> {
    require_metric("dec_max_speed", manifold)?;
    let vertex_vectors = manifold
        .sharp(edge_form)
        .map_err(|e| PhysicsError::TopologyError(format!("sharp failed: {e}")))?;
    let v = vertex_vectors.as_slice();
    let complex = manifold.complex();
    let registry = manifold.metric().and_then(|m| m.cut_registry());
    // Each cell around the vertex counts alike. A plane surface then leaves at least half of them
    // wet exactly when the vertex is in the fluid: on equal cells for every plane, on graded cells
    // for a plane along the grid. Weights by volume would fail there. On a domain boundary only the
    // cells of the domain count, which gives the same answer for a surface perpendicular to the
    // boundary. A body smaller than the cells around a vertex does not hide it, so the maximum can
    // include the value at its centre and is then too large, not too small.
    let is_in_the_fluid = |vertex: &LatticeCell<D>| {
        registry.is_none_or(|registry| {
            let (mut wet, mut whole) = (R::zero(), R::zero());
            for corner in 0..1usize << D {
                let mut base = *vertex.position();
                let inside = (0..D).all(|a| {
                    let extent = complex.shape()[a];
                    if (corner >> a) & 1 == 1 {
                        if base[a] == 0 && !complex.periodic()[a] {
                            return false;
                        }
                        base[a] = (base[a] + extent - 1) % extent;
                    }
                    complex.periodic()[a] || base[a] + 1 < extent
                });
                if inside {
                    wet += registry.top_cell_fluid_fraction(complex, base);
                    whole += R::one();
                }
            }
            wet + wet >= whole
        })
    };
    let mut max_sq = R::zero();
    for (chunk, vertex) in v.as_chunks::<D>().0.iter().zip(complex.iter_cells(0)) {
        let norm_sq = chunk.iter().fold(R::zero(), |acc, x| acc + *x * *x);
        if !norm_sq.is_finite() {
            return Err(PhysicsError::NumericalInstability(
                "dec_max_speed: the velocity field is not finite".into(),
            ));
        }
        if norm_sq > max_sq && is_in_the_fluid(&vertex) {
            max_sq = norm_sq;
        }
    }
    Ok(max_sq.sqrt())
}

/// The velocity vector at the physical point `p` (in spacing units), by `sharp`-
/// reconstructing the vertex vector field and multilinearly interpolating. Used by the
/// CfdFlow wake-probe (Strouhal signal) and centerline (Ghia profile) observations; a
/// read-only point query, not on the step hot path. Along a periodic axis the point is
/// moved into the domain. Along an open axis, corners outside the domain contribute zero
/// (the wall / no-slip value at a boundary line).
///
/// # Errors
/// * `PhysicsError::NumericalInstability` when a coordinate of `p` is not finite.
/// * `PhysicsError::TopologyError` wrapping a `sharp` failure, or when the manifold's
///   geometry is not axis-aligned (no single per-axis spacing) or a spacing is not finite
///   and positive.
pub fn dec_sample_velocity<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
    p: &[R; D],
) -> Result<[R; D], PhysicsError> {
    let dx = axis_spacing("dec_sample_velocity", manifold)?;
    let velocity = vertex_velocity(manifold, edge_form)?;
    sample_velocity(&velocity, p, &dx, manifold.complex())
}

/// Post-projection divergence residual `‖δu♭‖_∞` — the projection-
/// exactness witness.
///
/// # Errors
/// As [`dec_kinetic_energy`], and `PhysicsError::NumericalInstability` when
/// the divergence is not finite.
pub fn dec_divergence_residual<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
) -> Result<R, PhysicsError> {
    validate_field(manifold, edge_form.as_slice(), 1)?;
    let div = manifold.codifferential_of(edge_form.as_slice(), 1);
    div.as_slice().iter().try_fold(R::zero(), |acc, x| {
        if !x.is_finite() {
            return Err(PhysicsError::NumericalInstability(
                "dec_divergence_residual: the divergence is not finite".into(),
            ));
        }
        Ok(if x.abs() > acc { x.abs() } else { acc })
    })
}
