/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Analytic immersed-surface primitives a cut-cell registry can be built from.

use super::source_geometry::SourceGeometry;
use crate::TopologyError;
use deep_causality_algebra::RealField;
/// An analytic immersed surface bounding a **solid** region; the fluid is the complement.
///
/// Group A ships the closed-form analytic primitives (STL / triangle meshes are postponed —
/// design D3). Convention: the *solid body* is the region named below; the fluid is
/// everything else, and a cut-face fragment's outward normal points from the solid into the
/// fluid.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive<const D: usize, R: RealField> {
    /// Half-space solid `{ x : normal · x ≤ offset }` with a **unit** `normal`. The fluid is
    /// `{ normal · x ≥ offset }`.
    Halfspace { normal: [R; D], offset: R },
    /// Solid circular cylinder, infinite along `axis`, of the given `radius`, whose centre
    /// line passes through `center` (the `axis` component of `center` is ignored). Supported
    /// for `D = 3` (the two non-`axis` coordinates form the disk cross-section).
    Cylinder {
        axis: usize,
        center: [R; D],
        radius: R,
    },
    /// Solid ball `{ x : |x − center| ≤ radius }`. Supported for `D = 2` (a disk); the 3D ball
    /// closed form is deferred (off the cylinder-validation path).
    Ball { center: [R; D], radius: R },
}

impl<const D: usize, R: RealField> Primitive<D, R> {
    /// A half-space solid `{ normal · x ≤ offset }`, normalising `normal` to a unit vector.
    /// Returns the input unchanged (no normalisation) if `normal` is the zero vector.
    pub fn halfspace(normal: [R; D], offset: R) -> Self {
        // Scaling by the largest component keeps the squares in range at every magnitude.
        let mut scale = R::zero();
        for &c in &normal {
            if c.abs() > scale {
                scale = c.abs();
            }
        }
        if scale == R::zero() {
            return Self::Halfspace { normal, offset };
        }
        let mut norm2 = R::zero();
        for &c in &normal {
            norm2 += (c / scale) * (c / scale);
        }
        let norm = norm2.sqrt();
        // `norm ≥ 1`, so dividing by it first stays in range where `offset / scale` does not.
        let mut unit_offset = offset / scale / norm;
        if !unit_offset.is_finite() {
            unit_offset = offset / norm / scale;
        }
        let mut unit = normal;
        for c in &mut unit {
            *c = *c / scale / norm;
        }
        Self::Halfspace {
            normal: unit,
            offset: unit_offset,
        }
    }

    /// A solid circular cylinder along `axis` of the given `radius` through `center`.
    pub fn cylinder(axis: usize, center: [R; D], radius: R) -> Self {
        Self::Cylinder {
            axis,
            center,
            radius,
        }
    }

    /// A solid ball of the given `radius` centred at `center`.
    pub fn ball(center: [R; D], radius: R) -> Self {
        Self::Ball { center, radius }
    }

    /// The copies of the body that reach the domain `[0, period)` when it repeats along every
    /// axis with a period. The first has its centre in the domain. A half-space does not repeat
    /// and is returned as it is, and so is a cylinder along its own axis.
    pub(super) fn periodic_images(
        &self,
        periods: &[Option<R>; D],
    ) -> Result<Vec<Self>, TopologyError> {
        let (center, radius, along) = match self {
            Primitive::Halfspace { .. } => return Ok(vec![self.clone()]),
            Primitive::Cylinder {
                axis,
                center,
                radius,
            } => (*center, *radius, Some(*axis)),
            Primitive::Ball { center, radius } => (*center, *radius, None),
        };

        let mut centers = vec![center];
        for (a, period) in periods.iter().enumerate() {
            let Some(period) = *period else { continue };
            if along == Some(a) {
                continue;
            }
            if radius + radius > period {
                return Err(TopologyError::InvalidInput(format!(
                    "the body is wider than the periodic axis {a} and overlaps itself"
                )));
            }
            let c = wrap_into_period(center[a], period);
            for image in &mut centers {
                image[a] = c;
            }
            let shifted = if c - radius < R::zero() {
                c + period
            } else if c + radius > period {
                c - period
            } else {
                continue;
            };
            let copies: Vec<[R; D]> = centers
                .iter()
                .map(|image| {
                    let mut copy = *image;
                    copy[a] = shifted;
                    copy
                })
                .collect();
            centers.extend(copies);
        }

        Ok(centers
            .into_iter()
            .map(|center| match along {
                Some(axis) => Self::cylinder(axis, center, radius),
                None => Self::ball(center, radius),
            })
            .collect())
    }

    /// The [`SourceGeometry`] tag for fragments clipped from this primitive.
    pub fn source(&self) -> SourceGeometry {
        match self {
            Primitive::Halfspace { .. } => SourceGeometry::Plane,
            Primitive::Cylinder { .. } => SourceGeometry::Cylinder,
            Primitive::Ball { .. } => SourceGeometry::Sphere,
        }
    }
}

/// The coordinate in `[0, period)` that lies a whole number of periods from `x`; `period` itself
/// where the distance below it is under the rounding of the period. A non-finite `x` is returned
/// as it is.
///
/// The remainder is taken by subtracting `period · 2ᵏ` in descending `k`. Every step is exact, so
/// the phase of `x` survives at any ratio of `x` to `period`.
fn wrap_into_period<R: RealField>(x: R, period: R) -> R {
    if !x.is_finite() {
        return x;
    }
    let mut rest = x.abs();
    let mut step = period;
    while step <= rest - step {
        step += step;
    }
    loop {
        if rest >= step {
            rest -= step;
        }
        if step <= period {
            break;
        }
        step /= R::one() + R::one();
    }
    if x < R::zero() && rest > R::zero() {
        period - rest
    } else {
        rest
    }
}
