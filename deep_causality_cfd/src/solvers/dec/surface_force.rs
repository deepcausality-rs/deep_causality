/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Surface-force diagnostics on an immersed cut body (CFD Stage-4
//! `add-slip-boundaries-and-surface-forces`).
//!
//! The hydrodynamic force on an immersed body is `F = ∮_S (−p n + μ(∇u+∇uᵀ)·n) dA`. This module
//! ships the **pressure** term — `F_p = −∮ p n dA`, integrated over the body's `CutFaceFragment`s
//! (each carrying area and outward normal) with a caller-supplied per-cell pressure — and the
//! **viscous (friction)** term `F_μ = ∮ μ(∇u+∇uᵀ)·n dA`, reconstructed from the velocity field at
//! the cut cells, plus the drag/lift coefficient helper. Both are read-only on a field snapshot;
//! neither is on the per-step hot path.
//!
//! The force a solver exerts on its body is [`DecNsSolver::body_force`](super::DecNsSolver::body_force).
//!
//! # References
//! * G. K. Batchelor, "An Introduction to Fluid Dynamics," Cambridge University Press (1967), for
//!   the stress on a surface, the force coefficient and the heat flux.
//! * M. P. Kirkpatrick, S. W. Armfield, J. H. Kent, "A representation of curved boundaries for the
//!   solution of the Navier–Stokes equations on a staggered three-dimensional Cartesian grid,"
//!   Journal of Computational Physics 184 (2003), 1–36, for the one-sided wall gradient.

use alloc::collections::BTreeMap;
use alloc::format;

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CutCellRegistry, CutFaceFragment, LatticeComplex, Manifold,
};

use crate::solvers::dec::DecNsScalar;
use deep_causality_physics::PhysicsError;

/// The **pressure** surface force on an immersed cut body: `F_p = −∮ p n dA`, summed over every
/// cut cell's fragments with the cell pressure from `cell_pressure` (keyed by the cell's
/// `iter_cells(D)` index — the registry's `CellId`).
///
/// For a closed body the net force is `−p₀ ∮ n dA = 0` under a uniform pressure `p₀` (the
/// fragment normals sum to zero), and `−∇p · V_solid` under a linear pressure field.
pub fn pressure_surface_force<const D: usize, R: DecNsScalar>(
    registry: &CutCellRegistry<D, R>,
    cell_pressure: impl Fn(usize) -> R,
) -> [R; D] {
    let mut force = [R::zero(); D];
    for (&cell_id, cut) in registry.iter() {
        let p = cell_pressure(cell_id);
        for fragment in cut.fragments() {
            let normal = fragment.outward_normal();
            let area = fragment.area();
            for (d, f) in force.iter_mut().enumerate() {
                *f -= p * normal[d] * area;
            }
        }
    }
    force
}

/// The net outward area vector `∮ n dA` of a body's fragments — zero for a closed surface (a
/// consistency check on the fragment normals, independent of any field).
pub fn fragment_area_vector<const D: usize, R: DecNsScalar>(
    registry: &CutCellRegistry<D, R>,
) -> [R; D] {
    let mut area_vector = [R::zero(); D];
    for (_, cut) in registry.iter() {
        for fragment in cut.fragments() {
            let normal = fragment.outward_normal();
            let area = fragment.area();
            for (d, a) in area_vector.iter_mut().enumerate() {
                *a += normal[d] * area;
            }
        }
    }
    area_vector
}

/// Rejects a transport coefficient that is not finite and non-negative.
fn require_coefficient<R: DecNsScalar>(name: &str, value: R) -> Result<(), PhysicsError> {
    if !value.is_finite() {
        return Err(PhysicsError::NumericalInstability(format!(
            "{name} must be finite, got {value}"
        )));
    }
    if value < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(format!(
            "{name} cannot be negative, got {value}"
        )));
    }
    Ok(())
}

/// The per-axis spacing of an axis-aligned geometry.
///
/// # Errors
/// `PhysicsError::TopologyError` when the manifold's geometry is not axis-aligned (per-edge graded
/// geometry has no single per-axis spacing) or a spacing is not finite and positive.
pub(in crate::solvers::dec) fn axis_spacing<const D: usize, R: DecNsScalar>(
    caller: &str,
    manifold: &Manifold<LatticeComplex<D, R>, R>,
) -> Result<[R; D], PhysicsError> {
    let dx = manifold
        .metric()
        .and_then(|g| g.axis_lengths())
        .ok_or_else(|| {
            PhysicsError::TopologyError(format!(
                "{caller} requires an axis-aligned geometry (per-axis spacing)"
            ))
        })?;
    if dx.iter().any(|h| !h.is_finite() || *h <= R::zero()) {
        return Err(PhysicsError::TopologyError(format!(
            "{caller} requires a finite and positive spacing on every axis, got {dx:?}"
        )));
    }
    Ok(dx)
}

/// The **viscous (friction)** surface force on an immersed cut body:
/// `F_μ = ∮_S μ(∇u + ∇uᵀ)·n dA`, summed over every cut cell's fragments.
///
/// Reference: Kirkpatrick, M. P., Armfield, S. W. & Kent, J. H., "A representation of curved
/// boundaries for the solution of the Navier–Stokes equations on a staggered three-dimensional
/// Cartesian grid", Journal of Computational Physics **184**(1):1–36, 2003
/// (`deep_causality_cfd/papers/kirkpatrick2003.pdf`).
///
/// Two deliberate departures from that paper are worth stating. First, **`Δh` here is the cell
/// support width along `n`** — `Δh = Σᵢ |nᵢ|·dxᵢ`, the projection of the cell onto the normal — not
/// the paper's node-to-wall distance, so it is a grid-scale sampling offset rather than a measured
/// surface distance. Second, the traction below **retains the wall-normal component** that the
/// paper's shear-only form drops. Both are consistent choices for the cut-cell fragments this
/// crate carries, and both change the number, so they are named rather than implied.
///
/// The velocity field is the edge 1-cochain `edge_form` (pass `state.as_one_form()`), `sharp`-
/// reconstructed to vertex vectors. The wall shear is evaluated with a **one-sided wall-normal
/// gradient over `Δh`**: for each fragment the
/// velocity is zero at the wall (no-slip, anchored at the fragment centroid `c`) and sampled by
/// multilinear interpolation at `c + Δh·n` one cell out along the outward normal `n`, so
/// `∂u/∂n ≈ u_sample / Δh`. The Kirkpatrick wall traction `t = μ S·n` with the rank-one wall-normal
/// gradient reduces to `tᵢ = μ (u_sample,i + nᵢ (u_sample·n)) / Δh`, integrated over the fragment
/// area. With `ρ = 1` the dynamic viscosity `mu` equals the kinematic `ν` the solver carries.
///
/// Unlike a central difference straddling the cut (which mixes fluid and solid-side nodes over a
/// full cell), this reads the gradient from the wall to the first fluid sample over the actual
/// perpendicular distance, so it is exact on a no-slip linear shear and far better at a curved wall.
///
/// The gradient is an average over about one cell, so the result **underestimates the friction when
/// the boundary layer is thinner than about a cell**. For the friction in a marched flow use
/// [`DecNsSolver::body_force`](super::DecNsSolver::body_force), which reads no gradient at the wall.
///
/// # Errors
/// * `PhysicsError::NumericalInstability` when `mu` or a fragment centroid is not finite.
/// * `PhysicsError::PhysicalInvariantBroken` when `mu` is negative.
/// * `PhysicsError::TopologyError` wrapping a `sharp` failure (wrong edge count or missing metric).
/// * `PhysicsError::TopologyError` when the manifold's geometry is not axis-aligned (per-edge
///   graded geometry has no single per-axis spacing for the wall-normal step) or a spacing is not
///   finite and positive.
pub fn viscous_surface_force<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    registry: &CutCellRegistry<D, R>,
    edge_form: &CausalTensor<R>,
    mu: R,
) -> Result<[R; D], PhysicsError> {
    require_coefficient("viscous_surface_force: viscosity", mu)?;
    let dx = axis_spacing("viscous_surface_force", manifold)?;

    let velocity = vertex_velocity(manifold, edge_form)?;
    let complex = manifold.complex();
    let num_top_cells = complex.num_cells(D);

    let mut force = [R::zero(); D];
    for (&cell_id, cut) in registry.iter() {
        if cell_id >= num_top_cells {
            continue;
        }
        for fragment in cut.fragments() {
            let Some(wall) = WallSample::new(fragment, &dx) else {
                continue;
            };
            let (n, area) = (wall.normal, fragment.area());
            let u_sample = sample_velocity(&velocity, &wall.point, &dx, complex)?;

            // u·n (the wall-normal component of the sampled velocity).
            let mut u_dot_n = R::zero();
            for i in 0..D {
                u_dot_n += u_sample[i] * n[i];
            }
            // Kirkpatrick rank-one wall traction tᵢ = μ (u_sample,i + nᵢ (u·n)) / Δh.
            for (i, f) in force.iter_mut().enumerate() {
                let traction_i = mu * (u_sample[i] + n[i] * u_dot_n) / wall.delta_h;
                *f += traction_i * area;
            }
        }
    }
    Ok(force)
}

/// The multilinear stencil at the physical point `p` (lattice coordinates `position · dx`): the
/// `2^D` corners of the enclosing cell with their weights. A corner outside the domain is `None`;
/// each sampler decides what it contributes.
///
/// Along a periodic axis the point is first moved into the domain, and the upper side of the last
/// cell is the first vertex, so a point on the seam reads the fluid on its other side.
///
/// # Errors
/// `PhysicsError::NumericalInstability` when a coordinate is not finite.
fn stencil<const D: usize, R: DecNsScalar>(
    p: &[R; D],
    dx: &[R; D],
    complex: &LatticeComplex<D, R>,
) -> Result<impl Iterator<Item = (Option<[usize; D]>, R)>, PhysicsError> {
    let shape = *complex.shape();
    let periodic = *complex.periodic();
    // The vertex index of the lower and the upper side per axis, and the offset from the lower.
    let mut sides = [[None; 2]; D];
    let mut frac = [R::zero(); D];
    for j in 0..D {
        let mut g = p[j] / dx[j];
        if !g.is_finite() {
            return Err(PhysicsError::NumericalInstability(format!(
                "velocity or scalar sample: coordinate {j} of the point is not finite, got {}",
                p[j]
            )));
        }
        if periodic[j]
            && let Some(cells) = R::from_usize(shape[j])
        {
            g -= cells * (g / cells).floor();
        }
        let lower = g.floor();
        frac[j] = g - lower;
        for (side, offset) in sides[j].iter_mut().zip([R::zero(), R::one()]) {
            let k = lower + offset;
            *side = if k < R::zero() {
                None
            } else if periodic[j] {
                k.to_usize().map(|k| k % shape[j])
            } else {
                k.to_usize().filter(|&k| k < shape[j])
            };
        }
    }
    Ok((0..(1usize << D)).map(move |corner| {
        let mut position = Some([0usize; D]);
        let mut weight = R::one();
        for j in 0..D {
            let bit = (corner >> j) & 1;
            weight *= if bit == 1 {
                frac[j]
            } else {
                R::one() - frac[j]
            };
            position = position.zip(sides[j][bit]).map(|(mut position, k)| {
                position[j] = k;
                position
            });
        }
        (position, weight)
    }))
}

/// The vertex velocity vectors of an edge cochain, keyed by lattice position.
///
/// # Errors
/// `PhysicsError::TopologyError` wrapping a `sharp` failure (wrong edge count or missing metric).
pub(in crate::solvers::dec) fn vertex_velocity<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    edge_form: &CausalTensor<R>,
) -> Result<BTreeMap<[usize; D], [R; D]>, PhysicsError> {
    let vertex_vectors = manifold
        .sharp(edge_form)
        .map_err(|e| PhysicsError::TopologyError(format!("sharp failed: {e}")))?;
    Ok(manifold
        .complex()
        .iter_cells(0)
        .zip(vertex_vectors.as_slice().as_chunks::<D>().0)
        .map(|(vertex, v)| (*vertex.position(), *v))
        .collect())
}

/// Multilinear interpolation of the vertex velocity field at the physical point `p`. Corners
/// outside the domain contribute the no-slip zero.
///
/// # Errors
/// As [`stencil`].
pub(in crate::solvers::dec) fn sample_velocity<const D: usize, R: DecNsScalar>(
    velocity: &BTreeMap<[usize; D], [R; D]>,
    p: &[R; D],
    dx: &[R; D],
    complex: &LatticeComplex<D, R>,
) -> Result<[R; D], PhysicsError> {
    let mut out = [R::zero(); D];
    for (corner, weight) in stencil(p, dx, complex)? {
        if let Some(v) = corner.and_then(|position| velocity.get(&position)) {
            for (o, &vi) in out.iter_mut().zip(v.iter()) {
                *o += weight * vi;
            }
        }
    }
    Ok(out)
}

/// A nondimensional force coefficient `C = F / (½ ρ U² A)` at `ρ = 1` (drag with the streamwise
/// component, lift with the transverse, given the reference speed `u_ref` and frontal area/length
/// `reference_area`). In two dimensions the force is per unit span and `reference_area` is a length.
///
/// The result is not finite when `u_ref` or `reference_area` is zero, and NaN when `½ U² A` is not
/// finite.
pub fn force_coefficient<R: DecNsScalar>(force_component: R, u_ref: R, reference_area: R) -> R {
    let half = R::from_f64(0.5).expect("0.5 lifts into every real field");
    let reference_force = half * u_ref * u_ref * reference_area;
    if !reference_force.is_finite() {
        return R::nan();
    }
    force_component / reference_force
}

/// The **Fourier-law wall heat flux** on an immersed cut body:
/// `q = −k ∮_S ∇T·n dA`, summed over every cut cell's fragments.
///
/// This is Fourier's law as an actual surface integral — a gradient, a conductivity and a wall
/// normal, integrated over the wetted area. It is the thermal counterpart of
/// [`viscous_surface_force`] and shares its geometry and its wall-normal reconstruction, so the two
/// diagnostics agree about where the wall is and how far the first fluid sample sits from it; a
/// discrepancy between friction and heat flux is then physics rather than two different wall models.
///
/// `scalar` is the temperature 0-cochain (one value per vertex) that
/// [`DecScalarRate`](crate::solvers::dec::DecScalarRate) marches, `t_wall` the temperature the body
/// is held at, and `k` the thermal conductivity. If the scalar is marched with diffusivity `κ`, the
/// physically consistent conductivity is `k = ρ·c_p·κ`; the two are separate inputs because the
/// crate carries no `c_p`, and a caller supplying both consistently gets the physical answer.
///
/// **Sign convention:** with `n` the body's **outward** normal, a positive `q` is heat flowing from
/// the wall into the fluid. A body hotter than the surrounding fluid therefore reports `q > 0`.
///
/// The wall-normal derivative is reconstructed **one-sided to the true surface distance**
/// (Kirkpatrick et al. 2003), exactly as the viscous force reconstructs the shear: the wall value
/// `t_wall` is anchored at the fragment centroid `c`, the field is sampled by multilinear
/// interpolation at `c + Δh·n` one cell out along the outward normal, and
/// `∂T/∂n ≈ (T_sample − t_wall)/Δh`. A central difference straddling the cut is not used — it mixes
/// fluid and solid-side nodes over a full cell, and the solid side is at the wall value by
/// construction, so it would systematically halve the gradient.
///
/// This is **not** the QTT path's
/// [`penalization_heat_integral`](crate::solvers::qtt::penalization_heat_integral), which is a
/// volumetric penalization rate `(1/η)∫χ(T_w−T)dV` with no gradient, conductivity or normal. That
/// quantity is not a flux and cannot be scaled into one; volume penalization has no wall surface,
/// only a mask smoothed over a numerical width. The two are not interchangeable.
///
/// Like the viscous force this is a read-only diagnostic, resolution-bound at the body.
///
/// # Errors
/// * [`PhysicsError::DimensionMismatch`] when `scalar` is not one value per vertex.
/// * [`PhysicsError::NumericalInstability`] when `k`, `t_wall` or a fragment centroid is not finite.
/// * [`PhysicsError::PhysicalInvariantBroken`] when `k` is negative.
/// * [`PhysicsError::TopologyError`] when the manifold's geometry is not axis-aligned (per-edge
///   graded geometry has no single per-axis spacing for the wall-normal step) or a spacing is not
///   finite and positive.
pub fn wall_heat_flux<const D: usize, R: DecNsScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    registry: &CutCellRegistry<D, R>,
    scalar: &CausalTensor<R>,
    t_wall: R,
    k: R,
) -> Result<R, PhysicsError> {
    require_coefficient("wall_heat_flux: conductivity", k)?;
    if !t_wall.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "wall_heat_flux: wall temperature must be finite".into(),
        ));
    }
    let complex = manifold.complex();
    let n0 = complex.num_cells(0);
    if scalar.len() != n0 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "wall_heat_flux: expected {} scalar values (one per vertex), got {}",
            n0,
            scalar.len()
        )));
    }

    let dx = axis_spacing("wall_heat_flux", manifold)?;

    // Vertex temperatures keyed by lattice position, for the multilinear sample.
    let temperature: BTreeMap<[usize; D], R> = complex
        .iter_cells(0)
        .zip(scalar.as_slice().iter())
        .map(|(vertex, &t)| (*vertex.position(), t))
        .collect();

    let num_top_cells = complex.num_cells(D);

    let mut flux = R::zero();
    for (&cell_id, cut) in registry.iter() {
        if cell_id >= num_top_cells {
            continue;
        }
        for fragment in cut.fragments() {
            let Some(wall) = WallSample::new(fragment, &dx) else {
                continue;
            };
            let t_sample = sample_scalar(&temperature, &wall.point, &dx, complex, t_wall)?;

            // ∂T/∂n from the wall to the first fluid sample, then Fourier's law. With n outward,
            // a fluid colder than the wall gives ∂T/∂n < 0 and hence q > 0 — heat leaving the wall.
            let dt_dn = (t_sample - t_wall) / wall.delta_h;
            flux += (R::zero() - k) * dt_dn * fragment.area();
        }
    }
    Ok(flux)
}

/// Multilinear interpolation of the vertex temperature field at the physical point `p`, over the
/// same [`stencil`] as [`sample_velocity`]. Corners outside the domain contribute the wall value
/// `fallback`: zero is a temperature, and using it would fabricate a gradient at a domain edge.
///
/// # Errors
/// As [`stencil`].
pub(in crate::solvers::dec) fn sample_scalar<const D: usize, R: DecNsScalar>(
    temperature: &BTreeMap<[usize; D], R>,
    p: &[R; D],
    dx: &[R; D],
    complex: &LatticeComplex<D, R>,
    fallback: R,
) -> Result<R, PhysicsError> {
    let mut out = R::zero();
    for (corner, weight) in stencil(p, dx, complex)? {
        let value = corner.and_then(|position| temperature.get(&position).copied());
        out += weight * value.unwrap_or(fallback);
    }
    Ok(out)
}

/// The wall-normal sample of a cut-face fragment: the unit outward normal `n`, the step
/// `Δh = Σᵢ |nᵢ|·dxᵢ` (the cell projected on the normal), and the point `c + Δh·n` one step into the
/// fluid from the centroid `c`. `None` for a fragment without a normal.
struct WallSample<const D: usize, R> {
    normal: [R; D],
    delta_h: R,
    point: [R; D],
}

impl<const D: usize, R: DecNsScalar> WallSample<D, R> {
    fn new(fragment: &CutFaceFragment<D, R>, dx: &[R; D]) -> Option<Self> {
        let raw = fragment.outward_normal();
        let norm_sq = raw.iter().fold(R::zero(), |acc, &c| acc + c * c);
        if norm_sq <= R::zero() {
            return None;
        }
        let inv = R::one() / norm_sq.sqrt();
        let normal: [R; D] = core::array::from_fn(|i| raw[i] * inv);
        let delta_h = (0..D).fold(R::zero(), |acc, i| acc + normal[i].abs() * dx[i]);
        let centroid = fragment.centroid();
        Some(Self {
            normal,
            delta_h,
            point: core::array::from_fn(|i| centroid[i] + delta_h * normal[i]),
        })
    }
}
