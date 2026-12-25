/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::SpacetimeVector;
use alloc::{format, vec, vec::Vec};

use crate::PhaseAngle;
use crate::error::PhysicsError;
use crate::utils::row_major::row_major;
use deep_causality_algebra::{Field, RealField};
use deep_causality_multivector::{CausalMultiVector, Metric, MultiVector};
use deep_causality_num::{Float, FromPrimitive, lift};

// Kernels

/// Calculates the spacetime interval $s^2 = g_{\mu\nu} x^\mu x^\nu$ (squared magnitude in metric).
///
/// # Arguments
/// * `x` - Spacetime vector.
/// * `metric` - Expected metric (checked against vector's internal metric).
///
/// # Returns
/// * `Ok(R)` - Spacetime interval $s^2$.
///
/// # Errors
/// * [`PhysicsError::MetricSingularity`] if `metric` is not the metric of `x`.
/// * [`PhysicsError::NumericalInstability`] if a component of `x` or the interval is not finite.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eqs. (1.3) and (1.9).
pub fn spacetime_interval_kernel<R>(
    x: &CausalMultiVector<R>,
    metric: &Metric,
) -> Result<R, PhysicsError>
where
    R: RealField,
{
    // s^2 = g_uv x^u x^v
    // Validate that the vector's internal metric matches the context metric.
    // CausalMultiVector stores its immutable metric.
    if x.metric() != *metric {
        return Err(PhysicsError::MetricSingularity(format!(
            "Spacetime Interval Metric Mismatch: Vector has {:?}, Context expects {:?}",
            x.metric(),
            metric
        )));
    }

    let interval = x.squared_magnitude();
    if !(interval.is_finite() && x.data().iter().all(|v| v.is_finite())) {
        return Err(PhysicsError::NumericalInstability(
            "Spacetime interval is not finite".into(),
        ));
    }
    Ok(interval)
}

/// Calculates Time Dilation Angle (Rapidity $\eta$).
///
/// $\cosh(\eta) = \gamma = \frac{t_1 \cdot t_2}{|t_1| |t_2|}$.
///
/// Use `PhaseAngle` here to represent the hyperbolic angle.
///
/// # Arguments
/// * `t1` - Spacetime vector 1 (Timelike).
/// * `t2` - Spacetime vector 2 (Timelike).
///
/// # Returns
/// * `Result<PhaseAngle, PhysicsError>` - Rapidity $\eta$.
///
/// # Errors
/// * [`PhysicsError::MetricSingularity`] if the metrics differ or are not Minkowski.
/// * [`PhysicsError::PhysicalInvariantBroken`] if the inner product has a non-scalar part beyond
///   rounding, as for a bivector input.
/// * [`PhysicsError::CausalityViolation`] if a vector is not timelike, or the two lie in opposite
///   light cones.
/// * [`PhysicsError::NumericalInstability`] if the magnitudes are not finite.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eqs. (1.18)–(1.20): the boost parameter `φ` with `v = tanh φ`.
pub fn time_dilation_angle_kernel<R>(
    t1: &CausalMultiVector<R>,
    t2: &CausalMultiVector<R>,
) -> Result<PhaseAngle<R>, PhysicsError>
where
    R: RealField,
{
    // Ensure compatible Minkowski metric
    if t1.metric() != t2.metric() {
        return Err(PhysicsError::MetricSingularity(
            "Metric mismatch between vectors".into(),
        ));
    }
    if let Metric::Minkowski(_) = t1.metric() {
    } else {
        return Err(PhysicsError::MetricSingularity(
            "Time dilation requires Minkowski metric".into(),
        ));
    }

    // Inner product must yield a scalar
    let inner = t1.inner_product(t2);
    if inner.data().is_empty() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Inner product did not yield any data".into(),
        ));
    }

    // Verify that non-scalar components (index > 0) are effectively zero
    // In dense representation (e.g. 16 dims), inner product of vectors should be scalar (index 0).
    let mut non_scalar_magnitude = R::zero();
    for v in inner.data().iter().skip(1) {
        non_scalar_magnitude += v.abs();
    }
    let dot = inner.data()[0];

    // The grade test is relative to the scalar part, so it does not depend on the units of the
    // vectors or on the precision of the scalar type. The inner product of two vectors has no
    // non-scalar part at all.
    let eps_rel = R::epsilon().sqrt();
    if non_scalar_magnitude > eps_rel * dot.abs() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Inner product did not yield scalar grade".into(),
        ));
    }

    // Timelike check: squared magnitudes strictly positive in (+---)
    let s1 = t1.squared_magnitude();
    let s2 = t2.squared_magnitude();
    let zero = R::zero();
    if !(s1 > zero && s2 > zero) {
        return Err(PhysicsError::CausalityViolation(
            "Non-timelike vector encountered".into(),
        ));
    }
    let mag1 = s1.sqrt();
    let mag2 = s2.sqrt();

    let denom = mag1 * mag2;
    if denom == zero || !denom.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Invalid normalization in gamma computation".into(),
        ));
    }

    // Clamp gamma to handle floating-point noise near 1.0. The tolerance is
    // sqrt(epsilon) — the natural first-order precision around unity — so the
    // clamp adapts to f32 / f64 / Float106 without false-failing near-1 gammas
    // at lower precisions.
    let one = R::one();
    let mut gamma = dot / denom;
    if gamma < one && (one - gamma) <= eps_rel {
        gamma = one;
    }
    if gamma < one {
        return Err(PhysicsError::CausalityViolation(
            "Invalid Lorentz factor < 1.0".into(),
        ));
    }

    // acosh(gamma) = ln(gamma + sqrt(gamma^2 - 1))
    let eta = (gamma + (gamma * gamma - one).sqrt()).ln();
    PhaseAngle::new(eta)
}

/// Calculates the oriented 3-volume $a \wedge b \wedge c$ spanned by three spacetime vectors.
///
/// The result is a trivector: it is zero if the vectors are linearly dependent and changes sign when
/// two of them are exchanged.
///
/// # Arguments
/// * `a` - 1st Vector.
/// * `b` - 2nd Vector.
/// * `c` - 3rd Vector.
///
/// # Returns
/// * `Result<SpacetimeVector, PhysicsError>` - Trivector result (wrapped).
///
/// # Errors
/// * [`PhysicsError::MetricSingularity`] if the three metrics are not equal.
/// * [`PhysicsError::NumericalInstability`] if a component of an input or of the result is not finite.
///
/// # References
/// * Doran, C., & Lasenby, A., "Geometric Algebra for Physicists," Cambridge University Press (2003),
///   Sec. 1.6 (the outer product) and Ch. 5 (relativity and spacetime).
pub fn chronometric_volume_kernel<R>(
    a: &CausalMultiVector<R>,
    b: &CausalMultiVector<R>,
    c: &CausalMultiVector<R>,
) -> Result<SpacetimeVector<R>, PhysicsError>
where
    R: RealField,
{
    // Volume formed by trivector a ^ b ^ c
    // V = a ^ b ^ c

    // Ensure all inputs share the same metric
    if a.metric() != b.metric() || a.metric() != c.metric() {
        return Err(PhysicsError::MetricSingularity(
            "chronometric_volume requires all vectors to share the same metric".into(),
        ));
    }

    let v = a.outer_product(b).outer_product(c);
    if ![a, b, c, &v]
        .iter()
        .all(|m| m.data().iter().all(|x| x.is_finite()))
    {
        return Err(PhysicsError::NumericalInstability(
            "Chronometric volume is not finite".into(),
        ));
    }
    Ok(SpacetimeVector(v))
}

/// Generates a Schwarzschild-like 4D metric tensor.
///
/// Signature: (- + + +) standard GR convention.
/// Returns a diagonal metric tensor.
///
/// # Arguments
/// * `g_00` - Time dilation component (usually $-(1 - r_s/r)$).
/// * `g_11` - Radial stretching component (usually $(1 - r_s/r)^{-1}$).
/// * `g_22` - Angular component (e.g., $r^2$).
/// * `g_33` - Angular component (e.g., $r^2 \sin^2\theta$).
///
/// # Returns
/// * `Result<CausalTensor<T>, PhysicsError>` - The metric tensor.
///
/// # Errors
/// [`PhysicsError::NumericalInstability`] if a component is not finite. The signature and
/// degenerate components are not checked.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eq. (7.29).
pub fn generate_schwarzschild_metric<T>(
    g_00: T,
    g_11: T,
    g_22: T,
    g_33: T,
) -> Result<deep_causality_tensor::CausalTensor<T>, PhysicsError>
where
    T: Field + Float,
{
    if ![g_00, g_11, g_22, g_33].iter().all(|g| g.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Metric components must be finite".into(),
        ));
    }
    let metric_data = vec![
        g_00,
        T::zero(),
        T::zero(),
        T::zero(),
        T::zero(),
        g_11,
        T::zero(),
        T::zero(),
        T::zero(),
        T::zero(),
        g_22,
        T::zero(),
        T::zero(),
        T::zero(),
        T::zero(),
        g_33,
    ];

    deep_causality_tensor::CausalTensor::new(metric_data, vec![4, 4]).map_err(PhysicsError::from)
}

/// Parallel transports a vector along a discrete path using Christoffel symbols.
///
/// Solves: $\frac{Dv^\mu}{d\lambda} = \frac{dv^\mu}{d\lambda} + \Gamma^\mu_{\nu\rho} \frac{dx^\nu}{d\lambda} v^\rho = 0$
///
/// Uses Euler method for simplicity along discretized path segments.
///
/// # Arguments
/// * `initial_vector` - Vector $v_0^\mu$ to transport.
/// * `path` - List of positions along the path (each position is a slice of coordinates).
/// * `christoffel` - Christoffel symbols $\Gamma^\mu_{\nu\rho}$ (Rank 3 tensor [dim, dim, dim]).
///
/// # Returns
/// * `Ok(Vec<T>)` - The parallel-transported vector at the end of the path.
///
/// # Errors
/// * [`PhysicsError::DimensionMismatch`] if the path has fewer than two points, or a shape differs from
///   the above.
/// * [`PhysicsError::NumericalInstability`] if the transported vector is not finite.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eq. (3.32).
pub fn parallel_transport_kernel<T>(
    initial_vector: &[T],
    path: &[Vec<T>],
    christoffel: &deep_causality_tensor::CausalTensor<T>,
) -> Result<Vec<T>, PhysicsError>
where
    T: Field + Float + FromPrimitive + Copy,
{
    if path.len() < 2 {
        return Err(PhysicsError::DimensionMismatch(
            "Path must have at least 2 points".into(),
        ));
    }

    let dim = initial_vector.len();
    if christoffel.num_dim() != 3 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Christoffel symbols must be rank 3, got {}",
            christoffel.num_dim()
        )));
    }

    let shape = christoffel.shape();
    if shape[0] != dim || shape[1] != dim || shape[2] != dim {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Christoffel shape {:?} incompatible with dimension {}",
            shape, dim
        )));
    }

    // Validate path dimensions
    for (i, point) in path.iter().enumerate() {
        if point.len() != dim {
            return Err(PhysicsError::DimensionMismatch(format!(
                "Path point {} has dimension {}, expected {}",
                i,
                point.len(),
                dim
            )));
        }
    }

    let christoffel_data = row_major(christoffel);
    let mut v = initial_vector.to_vec();

    // Transport along each segment
    for i in 0..path.len() - 1 {
        // Compute tangent vector dx^nu (difference between consecutive points)
        let dx: Vec<T> = path[i + 1]
            .iter()
            .zip(path[i].iter())
            .map(|(x1, x0)| *x1 - *x0)
            .collect();

        // Update: dv^mu = -Gamma^mu_nu_rho * dx^nu * v^rho
        let mut dv = vec![T::zero(); dim];
        for mu in 0..dim {
            for nu in 0..dim {
                for rho in 0..dim {
                    let gamma = christoffel_data[mu * dim * dim + nu * dim + rho];
                    dv[mu] -= gamma * dx[nu] * v[rho];
                }
            }
        }

        // Euler step: v_new = v + dv
        for mu in 0..dim {
            v[mu] += dv[mu];
        }

        // Check for numerical instability
        if v.iter().any(|x| !x.is_finite()) {
            return Err(PhysicsError::NumericalInstability(format!(
                "Parallel transport diverged at segment {}",
                i
            )));
        }
    }

    Ok(v)
}

/// Computes the proper time along a discrete worldline.
///
/// $\tau = \int \sqrt{-g_{\mu\nu} \frac{dx^\mu}{d\lambda} \frac{dx^\nu}{d\lambda}} \, d\lambda$
///
/// For a discrete path, sums the proper time increments between consecutive points. The metric is
/// taken constant along the path.
///
/// Both signature conventions are accepted, so the sign of $ds^2$ alone does not tell a timelike
/// segment from a spacelike one: a path whose segments are all spacelike returns its proper length.
///
/// # Arguments
/// * `path` - List of spacetime positions along the worldline.
/// * `metric` - Metric tensor $g_{\mu\nu}$ (Rank 2 tensor [dim, dim]).
///
/// # Returns
/// * `Ok(T)` - Total proper time along the path; zero for fewer than two points.
///
/// # Errors
/// * [`PhysicsError::DimensionMismatch`] if the metric is not square or a point has another dimension.
/// * [`PhysicsError::CausalityViolation`] if some segments are timelike and others spacelike.
/// * [`PhysicsError::NumericalInstability`] if an input or the proper time is not finite.
///
/// # References
/// * Carroll, S. M., "Lecture Notes on General Relativity," arXiv:gr-qc/9712019 (1997),
///   Eqs. (1.97) and (3.48).
pub fn proper_time_kernel<T>(
    path: &[Vec<T>],
    metric: &deep_causality_tensor::CausalTensor<T>,
) -> Result<T, PhysicsError>
where
    T: Field + Float + FromPrimitive + Copy,
{
    if metric.num_dim() != 2 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric must be rank 2, got {}",
            metric.num_dim()
        )));
    }

    let shape = metric.shape();
    let dim = shape[0];
    if shape[1] != dim {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Metric must be square, got {:?}",
            shape
        )));
    }

    // Validate path dimensions
    for (i, point) in path.iter().enumerate() {
        if point.len() != dim {
            return Err(PhysicsError::DimensionMismatch(format!(
                "Path point {} has dimension {}, expected {}",
                i,
                point.len(),
                dim
            )));
        }
    }

    let metric_data = row_major(metric);
    if !metric_data
        .iter()
        .chain(path.iter().flatten())
        .all(|x| x.is_finite())
    {
        return Err(PhysicsError::NumericalInstability(
            "Metric and path must be finite".into(),
        ));
    }
    let rounding = lift::<T>(16.0) * T::epsilon();
    let mut total_tau = T::zero();
    // Sign of ds² on the first segment that is not null.
    let mut timelike_sign = None;

    for i in 0..path.len().saturating_sub(1) {
        // Compute displacement dx^mu
        let dx: Vec<T> = path[i + 1]
            .iter()
            .zip(path[i].iter())
            .map(|(x1, x0)| *x1 - *x0)
            .collect();

        // Compute ds^2 = g_mu_nu dx^mu dx^nu
        let mut ds_squared = T::zero();
        // The part of ds² that rounding can account for.
        let mut noise = T::zero();
        // The coordinates carry rounding relative to their own size, which a displacement inherits.
        let blur = |mu: usize| rounding * path[i + 1][mu].abs() + rounding * path[i][mu].abs();
        for mu in 0..dim {
            for nu in 0..dim {
                let g = metric_data[mu * dim + nu];
                let term = g * dx[mu] * dx[nu];
                ds_squared += term;
                // The small factor `rounding` goes in before the products, which can overflow without it.
                noise += rounding * term.abs()
                    + (g * dx[mu]).abs() * blur(nu)
                    + (g * dx[nu]).abs() * blur(mu);
            }
        }

        // ds² is negative on a timelike segment in the (-+++) convention and positive in (+---).
        let dtau = ds_squared.abs().sqrt();

        if !dtau.is_finite() {
            return Err(PhysicsError::NumericalInstability(format!(
                "Non-finite proper time increment at segment {}",
                i
            )));
        }

        // A segment is null when its terms cancel to the rounding of the terms and of the coordinates.
        if ds_squared.abs() > noise {
            let sign = ds_squared > T::zero();
            if *timelike_sign.get_or_insert(sign) != sign {
                return Err(PhysicsError::CausalityViolation(format!(
                    "Segment {} and an earlier one lie on opposite sides of the light cone",
                    i
                )));
            }
        }

        total_tau += dtau;
    }
    if !total_tau.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Total proper time is not finite".into(),
        ));
    }

    Ok(total_tau)
}
