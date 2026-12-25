/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::CfdScalar;
use crate::solvers::dec::DecNsSolver;
use crate::types::flow_config::validate;
use deep_causality_physics::{PhysicsError, SolenoidalField};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{ChainComplex, LatticeComplex, Manifold};

/// A named initial condition. Static (no boxed closures) so a `Mesh`/case stays
/// `Clone`. The seed builds the vertex vector field and seeds it through the
/// solver's divergence-free projection.
#[derive(Debug, Clone, Copy)]
pub enum Seed {
    /// Fluid at rest (zero velocity).
    Rest,
    /// The classic 3D Taylor–Green vortex. Requires a fully periodic cube (`D == 3`, equal extents).
    TaylorGreenVortex,
    /// A uniform streamwise free-stream `u = (speed, 0, …)` — the cylinder-wake initial
    /// condition. Combined with an immersed body and inflow/outflow zones it develops the
    /// von Kármán street; the discrete cut pattern and round-off break the symmetry that
    /// triggers shedding.
    UniformX { speed: f64 },
    /// [`UniformX`](Seed::UniformX) plus a single-signed **transverse Gaussian blob** — the
    /// symmetry-breaking wake seed.
    ///
    /// A case whose discretisation, geometry and inflow are all top–bottom symmetric converges to
    /// the steady symmetric wake and never sheds, even where the wake is linearly unstable. Relying
    /// on the cut pattern and round-off to break that symmetry makes the onset of shedding a
    /// property of the grid. This variant states the perturbation instead:
    ///
    /// ```text
    /// u = speed,   v = amplitude · speed · exp(−‖x − center‖² / 2σ²).
    /// ```
    ///
    /// The seed projection makes the result divergence-free, exactly as for every other variant.
    UniformXPerturbed {
        /// The streamwise free-stream speed.
        speed: f64,
        /// Blob centre in **physical** coordinates (the same convention as
        /// [`Observe::probe`](crate::Observe::probe)); the first `D` entries are used, `D` being 2 or 3.
        center: [f64; 3],
        /// Gaussian width `σ`, in physical units.
        sigma: f64,
        /// Blob amplitude as a fraction of `speed`.
        amplitude: f64,
    },
}

impl Seed {
    /// Refuse a seed that does not fit the lattice, the dimension or the scalar type.
    ///
    /// # Errors
    /// [`PhysicsError::DimensionMismatch`] when the seed is not defined on the lattice;
    /// [`PhysicsError::PhysicalInvariantBroken`] when a setting is not finite in `R`, or the blob
    /// width `σ` or `2σ²` is not positive.
    pub(crate) fn validate<const D: usize, R: CfdScalar>(
        &self,
        shape: &[usize; D],
        periodic: &[bool; D],
    ) -> Result<(), PhysicsError> {
        match self {
            Seed::Rest => Ok(()),
            Seed::TaylorGreenVortex => {
                // The Taylor–Green vortex is a 3D field: it reads the z-position of every vertex.
                if D != 3 {
                    return Err(PhysicsError::DimensionMismatch(format!(
                        "Seed::TaylorGreenVortex requires a 3D periodic cube (D == 3), got D == {D}"
                    )));
                }
                // One wavenumber `2π/n` serves all three axes, so the field is periodic only on a cube.
                if shape.iter().any(|n| *n != shape[0]) || periodic.contains(&false) {
                    return Err(PhysicsError::DimensionMismatch(format!(
                        "Seed::TaylorGreenVortex requires a fully periodic cube, got shape \
                         {shape:?} with periodicity {periodic:?}"
                    )));
                }
                Ok(())
            }
            Seed::UniformX { speed } => {
                lift_finite::<R>("Seed::UniformX: the speed", *speed).map(|_| ())
            }
            Seed::UniformXPerturbed {
                speed,
                center,
                sigma,
                amplitude,
            } => {
                // The blob needs a transverse axis and one centre coordinate per axis.
                if D < 2 || D > center.len() {
                    return Err(PhysicsError::DimensionMismatch(format!(
                        "Seed::UniformXPerturbed requires 2 <= D <= {}, got D == {D}",
                        center.len()
                    )));
                }
                // `is_finite` first: every comparison against NaN is false.
                if !sigma.is_finite() || *sigma <= 0.0 {
                    return Err(PhysicsError::PhysicalInvariantBroken(format!(
                        "Seed::UniformXPerturbed requires a finite, positive sigma, got {sigma}"
                    )));
                }
                // The Gaussian exponent divides by 2σ².
                let two_sigma_sq: R =
                    lift_finite("Seed::UniformXPerturbed: 2σ²", 2.0 * sigma * sigma)?;
                validate::positive("Seed::UniformXPerturbed: 2σ²", two_sigma_sq)?;
                let s: R = lift_finite("Seed::UniformXPerturbed: the speed", *speed)?;
                let a: R = lift_finite("Seed::UniformXPerturbed: the amplitude", *amplitude)?;
                validate::finite("Seed::UniformXPerturbed: amplitude · speed", a * s)?;
                for x in center.iter().take(D) {
                    lift_finite::<R>("Seed::UniformXPerturbed: a centre coordinate", *x)?;
                }
                Ok(())
            }
        }
    }

    /// Build the initial divergence-free field for this seed.
    pub(crate) fn apply<const D: usize, R: CfdScalar>(
        &self,
        solver: &DecNsSolver<'_, D, R>,
        manifold: &Manifold<LatticeComplex<D, R>, R>,
    ) -> Result<SolenoidalField<R>, PhysicsError> {
        let complex = manifold.complex();
        self.validate::<D, R>(complex.shape(), complex.periodic())?;
        let n0 = complex.num_cells(0);
        let vertex = match self {
            Seed::Rest => vec![R::zero(); D * n0],
            Seed::TaylorGreenVortex => taylor_green_vertex_field::<D, R>(manifold, n0),
            Seed::UniformX { speed } => {
                let s = lift_finite("Seed::UniformX: the speed", *speed)?;
                let mut v = vec![R::zero(); D * n0];
                for chunk in v.as_chunks_mut::<D>().0 {
                    chunk[0] = s;
                }
                v
            }
            Seed::UniformXPerturbed {
                speed,
                center,
                sigma,
                amplitude,
            } => {
                // The blob is stated in physical coordinates, so the vertex lattice indices are
                // scaled by the per-axis spacing — the same convention `Observe::probe` uses.
                let dx = manifold
                    .metric()
                    .and_then(|g| g.axis_lengths())
                    .ok_or_else(|| {
                        PhysicsError::TopologyError(
                            "Seed::UniformXPerturbed requires an axis-aligned geometry \
                             (per-axis spacing)"
                                .into(),
                        )
                    })?;
                let s: R = lift_finite("Seed::UniformXPerturbed: the speed", *speed)?;
                let peak =
                    lift_finite::<R>("Seed::UniformXPerturbed: the amplitude", *amplitude)? * s;
                let two_sigma_sq: R =
                    lift_finite("Seed::UniformXPerturbed: 2σ²", 2.0 * sigma * sigma)?;
                let mut c = [R::zero(); D];
                for (c, x) in c.iter_mut().zip(center) {
                    *c = lift_finite("Seed::UniformXPerturbed: a centre coordinate", *x)?;
                }
                let mut v = vec![R::zero(); D * n0];
                for (vi, cell) in manifold.complex().iter_cells(0).enumerate() {
                    let p = cell.position();
                    let mut r2 = R::zero();
                    for j in 0..D {
                        let x = R::from_usize(p[j])
                            .expect("a lattice index lifts into every real field")
                            * dx[j];
                        let d = x - c[j];
                        r2 += d * d;
                    }
                    v[D * vi] = s;
                    v[D * vi + 1] = peak * (R::zero() - r2 / two_sigma_sq).exp();
                }
                v
            }
        };
        let tensor = CausalTensor::new(vertex, vec![D * n0])
            .map_err(|e| PhysicsError::DimensionMismatch(format!("seed tensor: {e}")))?;
        solver.seed_from_vertex_vectors(&tensor)
    }
}

/// A seed setting in the scalar type, refused when it is not finite there.
fn lift_finite<R: CfdScalar>(what: &str, x: f64) -> Result<R, PhysicsError> {
    R::from_f64(x).filter(|v| v.is_finite()).ok_or_else(|| {
        PhysicsError::PhysicalInvariantBroken(format!(
            "{what} must be finite in the scalar type, got {x}"
        ))
    })
}

/// `u = sin(kx)cos(ky)cos(kz)`, `v = -cos(kx)sin(ky)cos(kz)`, `w = 0`, `k = 2π/n`.
fn taylor_green_vertex_field<const D: usize, R: CfdScalar>(
    manifold: &Manifold<LatticeComplex<D, R>, R>,
    n0: usize,
) -> Vec<R> {
    let lift = |x: f64| R::from_f64(x).expect("specification lifts into R");
    let n = manifold.complex().shape()[0];
    let k = lift(2.0 * core::f64::consts::PI) / lift(n as f64);
    let mut v = vec![R::zero(); D * n0];
    for (vi, cell) in manifold.complex().iter_cells(0).enumerate() {
        let p = cell.position();
        let (x, y, z) = (
            k * lift(p[0] as f64),
            k * lift(p[1] as f64),
            k * lift(p[2] as f64),
        );
        v[D * vi] = x.sin() * y.cos() * z.cos();
        v[D * vi + 1] = R::zero() - x.cos() * y.sin() * z.cos();
        // w-component stays zero.
    }
    v
}
