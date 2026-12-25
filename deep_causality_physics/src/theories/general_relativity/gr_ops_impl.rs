/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

// =============================================================================
// GrOps Implementation for GR (GaugeField<Lorentz, f64, f64>)
// =============================================================================

use crate::theories::general_relativity::gr_lie_mapping::expand_lie_to_riemann;
use crate::theories::general_relativity::gr_utils;
use crate::utils::row_major::row_major;
use crate::{
    GR, GrOps, PhysicsError, einstein_tensor_kernel, geodesic_deviation_kernel, proper_time_kernel,
};
use deep_causality_algebra::Field;
use deep_causality_metric::{EastCoastMetric, LorentzianMetric};
use deep_causality_num::{Float, FromPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{CurvatureSymmetry, CurvatureTensor, GaugeFieldOps, LatticeComplex};

impl<S> GrOps<S> for GR<S>
where
    S: Field + Float + Clone + FromPrimitive + Into<f64> + Copy + deep_causality_algebra::RealField,
{
    fn ricci_tensor(&self) -> Result<CausalTensor<S>, PhysicsError> {
        let lie_fs = self.field_strength();
        let dim = 4;

        // Use East Coast metric type info (structure only)
        let metric_sig = EastCoastMetric::minkowski_4d().into_metric();

        // Expand Lie-algebra storage [points, 4, 4, 6] to geometric [4, 4, 4, 4]
        let riemann = single_point_riemann(lie_fs)?;

        let ct = CurvatureTensor::<S>::new(riemann, metric_sig, CurvatureSymmetry::Riemann, dim);

        let ricci_data = ct.ricci_tensor();
        if !ricci_data.iter().all(|&x| Float::is_finite(x)) {
            return Err(PhysicsError::NumericalInstability(
                "Ricci tensor is not finite".into(),
            ));
        }
        Ok(CausalTensor::from_vec(ricci_data, &[dim, dim]))
    }

    fn ricci_scalar(&self) -> Result<S, PhysicsError> {
        contract_ricci(&self.ricci_tensor()?, self.metric_tensor())
    }

    fn einstein_tensor(&self) -> Result<CausalTensor<S>, PhysicsError> {
        let ricci = self.ricci_tensor()?;
        let scalar = contract_ricci(&ricci, self.metric_tensor())?;

        einstein_tensor_kernel(&ricci, scalar, &metric_4x4(self.metric_tensor())?)
    }

    fn kretschmann_scalar(&self) -> Result<S, PhysicsError> {
        let lie_fs = self.field_strength();
        let dim = 4;
        let metric_sig = EastCoastMetric::minkowski_4d().into_metric();

        // Expand Lie-algebra storage [points, 4, 4, 6] to geometric [4, 4, 4, 4]
        let riemann = single_point_riemann(lie_fs)?;

        // Get Inverse Metric for index raising
        let metric = self.metric_tensor();
        let inv_g = gr_utils::invert_4x4(metric)?;

        // Create CurvatureTensor and use topology's kretschmann_scalar_with_metric
        let ct = CurvatureTensor::<S>::new(riemann, metric_sig, CurvatureSymmetry::Riemann, dim);

        // Use topology method with the precomputed inverse metric
        let k = ct.kretschmann_scalar_with_metric(&inv_g);
        if !Float::is_finite(k) {
            return Err(PhysicsError::NumericalInstability(
                "Kretschmann scalar is not finite".into(),
            ));
        }
        Ok(k)
    }

    fn geodesic_deviation(&self, velocity: &[S], separation: &[S]) -> Result<Vec<S>, PhysicsError> {
        let riemann = single_point_riemann(self.field_strength())?;
        geodesic_deviation_kernel(&riemann, velocity, separation)
    }

    fn proper_time(&self, path: &[Vec<S>]) -> Result<S, PhysicsError> {
        proper_time_kernel(path, &metric_4x4(self.metric_tensor())?)
    }

    fn metric_tensor(&self) -> &CausalTensor<S> {
        self.connection()
    }

    fn compute_riemann_from_christoffel(
        &self,
        lattice: &LatticeComplex<4, S>,
        spacing: &[S; 4],
    ) -> Result<CausalTensor<S>, PhysicsError> {
        // The coupling constant for GR is effectively 1.0
        // (structure constants encode the non-abelian part)
        GaugeFieldOps::compute_field_strength_non_abelian(self, S::one(), lattice, spacing)
            .map_err(|e| PhysicsError::TopologyError(e.to_string()))
    }

    fn momentum_constraint_field(
        &self,
        extrinsic_curvature: &CausalTensor<S>,
        matter_momentum: Option<&CausalTensor<S>>,
    ) -> Result<CausalTensor<S>, PhysicsError> {
        let metric = self.metric_tensor();
        let points = match *metric.shape() {
            [points, 4, 6] => points,
            _ => {
                return Err(PhysicsError::DimensionMismatch(format!(
                    "Metric must be stored in shape [N, 4, 6], got {:?}",
                    metric.shape()
                )));
            }
        };
        let k_shape = extrinsic_curvature.shape();
        let output_shape = match *k_shape {
            [3, 3] => vec![3],
            [n, 3, 3] if n == points => vec![n, 3],
            _ => {
                return Err(PhysicsError::DimensionMismatch(format!(
                    "K_ij must have shape [3, 3] or [{points}, 3, 3], got {k_shape:?}"
                )));
            }
        };
        let components: usize = output_shape.iter().product();
        let momentum = match matter_momentum {
            Some(j) => row_major(j),
            None => vec![S::zero(); components],
        };
        if momentum.len() != components {
            return Err(PhysicsError::DimensionMismatch(format!(
                "Matter momentum j_i size mismatch: expected {}, got {}",
                components,
                momentum.len()
            )));
        }

        // The spatial metric γ_ij is the block of rows and columns 1 to 3 of g_μν.
        let gamma: Vec<S> = row_major(metric)
            .chunks(24)
            .flat_map(|g| [7, 8, 9, 13, 14, 15, 19, 20, 21].map(|i| g[i]))
            .collect();
        gr_utils::check_spatial_metric(&core::array::from_fn(|i| {
            core::array::from_fn(|j| gamma[i * 3 + j])
        }))?;
        if !is_uniform(&gamma) || !is_uniform(&row_major(extrinsic_curvature)) {
            return Err(PhysicsError::CalculationError(
                "The momentum constraint of a field that varies between points needs the grid spacing"
                    .into(),
            ));
        }

        // Every derivative of a uniform field vanishes, and with it the divergence.
        let eight_pi = lift::<S>(8.0 * std::f64::consts::PI);
        let constraint: Vec<S> = momentum
            .into_iter()
            .map(|j_i| S::zero() - eight_pi * j_i)
            .collect();
        if !constraint.iter().all(|&m| Float::is_finite(m)) {
            return Err(PhysicsError::NumericalInstability(
                "Momentum constraint is not finite".into(),
            ));
        }
        Ok(CausalTensor::from_vec(constraint, &output_shape))
    }
}

/// Whether the 3×3 matrices stored one after the other in `matrices` agree to rounding. A matrix that
/// is not finite agrees with nothing.
fn is_uniform<S: Float + Copy + FromPrimitive>(matrices: &[S]) -> bool {
    let first = &matrices[..9];
    let scale = first.iter().fold(S::zero(), |max, x| max.max(x.abs()));
    let tolerance = lift::<S>(16.0) * S::epsilon() * scale;
    matrices.chunks(9).all(|m| {
        m.iter()
            .zip(first)
            .all(|(&x, &y)| (x - y).abs() <= tolerance)
    })
}

/// The metric of a single-point field as a `[4, 4]` tensor.
fn metric_4x4<S: Copy>(metric: &CausalTensor<S>) -> Result<CausalTensor<S>, PhysicsError> {
    let block = gr_utils::metric_block(metric)?;
    Ok(CausalTensor::from_vec(
        block.into_iter().flatten().collect(),
        &[4, 4],
    ))
}

/// The Riemann tensor `[4, 4, 4, 4]` of a field with a single point.
fn single_point_riemann<S>(
    field_strength: &CausalTensor<S>,
) -> Result<CausalTensor<S>, PhysicsError>
where
    S: Field + Float + Copy,
{
    let riemann = expand_lie_to_riemann(field_strength)?.into_vec();
    if riemann.len() != 256 {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Curvature contractions need a field with a single point, got field strength shape {:?}",
            field_strength.shape()
        )));
    }
    if !riemann.iter().all(|x| x.is_finite()) {
        return Err(PhysicsError::NumericalInstability(
            "Field strength must be finite".into(),
        ));
    }
    Ok(CausalTensor::from_vec(riemann, &[4, 4, 4, 4]))
}

/// The scalar curvature `R = g^μν R_μν`, with the inverse of the given metric.
fn contract_ricci<S>(ricci: &CausalTensor<S>, metric: &CausalTensor<S>) -> Result<S, PhysicsError>
where
    S: Field + Float + Copy + FromPrimitive + Into<f64>,
{
    let inverse = gr_utils::invert_4x4(metric)?;
    let scalar = inverse
        .iter()
        .zip(ricci.as_slice())
        .fold(S::zero(), |sum, (&g, &r)| sum + g * r);
    if !scalar.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Ricci scalar is not finite".into(),
        ));
    }
    Ok(scalar)
}
