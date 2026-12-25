/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::theories::general_relativity::gr_utils::invert_spatial_metric;
use crate::utils::row_major::row_major;
use crate::{AdmOps, PhysicsError};
use deep_causality_algebra::Field;
use deep_causality_num::{FromPrimitive, lift};
use deep_causality_tensor::CausalTensor;
use std::marker::PhantomData;

/// Represents the state of a spatial slice in the 3+1 decomposition.
///
/// # Type Parameters
/// * `S` - Scalar type (e.g., `f32`, `f64`, `DoubleFloat`)
#[derive(Debug, Clone)]
pub struct AdmState<S>
where
    S: Field + Clone + FromPrimitive + Into<f64>,
{
    /// Spatial metric γ_ij (3x3 tensor)
    spatial_metric: CausalTensor<S>,
    /// Extrinsic curvature K_ij (3x3 tensor)
    extrinsic_curvature: CausalTensor<S>,
    /// Lapse function α (scalar field)
    lapse: CausalTensor<S>,
    /// Shift vector β^i (3-vector field)
    shift: CausalTensor<S>,
    /// Spatial Ricci scalar R (3-curvature)
    spatial_ricci_scalar: S,
    /// Pre-computed spatial Christoffel symbols ^(3)Γ^k_ij [3, 3, 3] (optional)
    spatial_christoffel: Option<CausalTensor<S>>,
    /// Phantom data for type parameter
    _marker: PhantomData<S>,
}

impl<S> Default for AdmState<S>
where
    S: Field + Clone + FromPrimitive + Into<f64> + Default,
{
    fn default() -> Self {
        let zero = lift::<S>(0.0);
        Self {
            spatial_metric: CausalTensor::zeros(&[3, 3]),
            extrinsic_curvature: CausalTensor::zeros(&[3, 3]),
            lapse: CausalTensor::from_vec(vec![lift::<S>(1.0)], &[1]),
            shift: CausalTensor::zeros(&[3]),
            spatial_ricci_scalar: zero,
            spatial_christoffel: None,
            _marker: PhantomData,
        }
    }
}

impl<S> AdmState<S>
where
    S: Field + Clone + FromPrimitive + Into<f64> + Copy,
{
    pub fn spatial_metric(&self) -> &CausalTensor<S> {
        &self.spatial_metric
    }

    pub fn extrinsic_curvature(&self) -> &CausalTensor<S> {
        &self.extrinsic_curvature
    }

    pub fn lapse(&self) -> &CausalTensor<S> {
        &self.lapse
    }

    pub fn shift(&self) -> &CausalTensor<S> {
        &self.shift
    }

    pub fn spatial_ricci_scalar(&self) -> S {
        self.spatial_ricci_scalar
    }

    pub fn spatial_christoffel(&self) -> Option<&CausalTensor<S>> {
        self.spatial_christoffel.as_ref()
    }

    pub fn new(
        spatial_metric: CausalTensor<S>,
        extrinsic_curvature: CausalTensor<S>,
        lapse: CausalTensor<S>,
        shift: CausalTensor<S>,
        spatial_ricci_scalar: S,
    ) -> Self {
        Self {
            spatial_metric,
            extrinsic_curvature,
            lapse,
            shift,
            spatial_ricci_scalar,
            spatial_christoffel: None,
            _marker: PhantomData,
        }
    }

    /// Creates an AdmState with pre-computed spatial Christoffel symbols.
    ///
    /// # Arguments
    /// * `spatial_christoffel` - Christoffel symbols ^(3)Γ^k_ij of the 3-metric, shape [3, 3, 3]
    ///
    /// With Christoffel symbols provided, `momentum_constraint()` can be computed.
    pub fn with_christoffel(
        spatial_metric: CausalTensor<S>,
        extrinsic_curvature: CausalTensor<S>,
        lapse: CausalTensor<S>,
        shift: CausalTensor<S>,
        spatial_ricci_scalar: S,
        spatial_christoffel: CausalTensor<S>,
    ) -> Self {
        Self {
            spatial_metric,
            extrinsic_curvature,
            lapse,
            shift,
            spatial_ricci_scalar,
            spatial_christoffel: Some(spatial_christoffel),
            _marker: PhantomData,
        }
    }

    /// Computes the inverse of the 3x3 spatial metric.
    fn inverse_spatial_metric(&self) -> Result<[[S; 3]; 3], PhysicsError> {
        let g = elements(&self.spatial_metric, 9, "Spatial metric")?;
        invert_spatial_metric(&core::array::from_fn(|i| {
            core::array::from_fn(|j| g[i * 3 + j])
        }))
    }

    /// The elements of K_ij in row-major order.
    fn extrinsic_curvature_elements(&self) -> Result<Vec<S>, PhysicsError> {
        elements(&self.extrinsic_curvature, 9, "Extrinsic curvature")
    }
}

/// The elements of `tensor` in row-major order, refusing any count other than `count`.
fn elements<S: Clone>(
    tensor: &CausalTensor<S>,
    count: usize,
    name: &str,
) -> Result<Vec<S>, PhysicsError> {
    let data = row_major(tensor);
    if data.len() == count {
        Ok(data)
    } else {
        Err(PhysicsError::DimensionMismatch(format!(
            "{name} must have {count} elements, got shape {:?}",
            tensor.shape()
        )))
    }
}

/// The result of an operation as a tensor, refusing a component that is not finite. Every input enters
/// the result as a term or a factor, so an input that is not finite is refused here as well.
fn finite_tensor<S: Copy + Into<f64>>(
    data: Vec<S>,
    shape: &[usize],
) -> Result<CausalTensor<S>, PhysicsError> {
    if data.iter().all(|&x| x.into().is_finite()) {
        Ok(CausalTensor::from_vec(data, shape))
    } else {
        Err(PhysicsError::NumericalInstability(
            "ADM result is not finite".into(),
        ))
    }
}

impl<S> AdmOps<S> for AdmState<S>
where
    S: Field + Clone + Copy + FromPrimitive + Into<f64>,
{
    fn hamiltonian_constraint(
        &self,
        matter_density: Option<&CausalTensor<S>>,
    ) -> Result<CausalTensor<S>, PhysicsError> {
        // H = R + K² - K_ij K^ij - 16πρ
        let inv_gamma = self.inverse_spatial_metric()?;
        let k_tensor = self.extrinsic_curvature_elements()?;

        // K_ij K^ij = (γ^ia K_ij)(γ^jb K_ab). The product of two inverse metrics, which underflows
        // `f32` from about r = 3e9 m, is not formed.
        let mut k_mixed_trace = S::zero();
        let mut k_sq_contracted = S::zero();
        for a in 0..3 {
            for j in 0..3 {
                k_mixed_trace = k_mixed_trace + inv_gamma[a][j] * k_tensor[a * 3 + j];
                let mut left = S::zero();
                let mut right = S::zero();
                for n in 0..3 {
                    left = left + inv_gamma[n][a] * k_tensor[n * 3 + j];
                    right = right + inv_gamma[j][n] * k_tensor[a * 3 + n];
                }
                k_sq_contracted = k_sq_contracted + left * right;
            }
        }

        let r = self.spatial_ricci_scalar;
        let rho = match matter_density {
            Some(t) => elements(t, 1, "Matter density")?[0],
            None => S::zero(),
        };

        let pi_16 = lift::<S>(16.0 * std::f64::consts::PI);
        let h = r + (k_mixed_trace * k_mixed_trace) - k_sq_contracted - pi_16 * rho;

        finite_tensor(vec![h], &[1])
    }

    fn momentum_constraint(
        &self,
        matter_momentum: Option<&CausalTensor<S>>,
    ) -> Result<CausalTensor<S>, PhysicsError> {
        // M_i = D_j (K^j_i - δ^j_i K) - 8πj_i
        // where D_j is the covariant derivative using spatial Christoffel symbols.
        let christoffel = self.spatial_christoffel.as_ref().ok_or_else(|| {
            PhysicsError::CalculationError(
                "Momentum constraint requires spatial Christoffel symbols. \
                 Use AdmState::with_christoffel() to provide them."
                    .into(),
            )
        })?;

        let gamma_data = elements(christoffel, 27, "Spatial Christoffel symbols")?;
        let momentum = match matter_momentum {
            Some(j) => elements(j, 3, "Matter momentum")?,
            None => vec![S::zero(); 3],
        };

        let inv_gamma = self.inverse_spatial_metric()?;
        let k_tensor = self.extrinsic_curvature_elements()?;

        // Compute K = trace of K^i_j
        let mut k_trace = S::zero();
        for i in 0..3 {
            for j in 0..3 {
                k_trace = k_trace + inv_gamma[i][j] * k_tensor[i * 3 + j];
            }
        }

        // Compute K^j_i = γ^jk K_ki
        let mut k_mixed = [[S::zero(); 3]; 3]; // K^j_i
        for j in 0..3 {
            for i in 0..3 {
                let mut sum = S::zero();
                for k in 0..3 {
                    sum = sum + inv_gamma[j][k] * k_tensor[k * 3 + i];
                }
                k_mixed[j][i] = sum;
            }
        }

        // Compute M_i = D_j (K^j_i - δ^j_i K) - 8πj_i
        let mut m = [S::zero(), S::zero(), S::zero()];

        // Helper closures
        let gamma_trace = |k: usize| -> S {
            let mut sum = S::zero();
            for j in 0..3 {
                sum = sum + gamma_data[j * 9 + j * 3 + k];
            }
            sum
        };

        let gamma = |k: usize, j: usize, i: usize| -> S { gamma_data[k * 9 + j * 3 + i] };

        for (i, m_i) in m.iter_mut().enumerate() {
            // T^j_i = K^j_i - δ^j_i K
            let t = |j: usize, i_inner: usize| -> S {
                let delta = if j == i_inner { S::one() } else { S::zero() };
                k_mixed[j][i_inner] - delta * k_trace
            };

            // Connection terms: Γ^j_jk T^k_i - Γ^k_ji T^j_k
            let mut conn_term = S::zero();
            for k in 0..3 {
                conn_term = conn_term + gamma_trace(k) * t(k, i);
            }
            for k in 0..3 {
                for j in 0..3 {
                    conn_term = conn_term - gamma(k, j, i) * t(j, k);
                }
            }

            let pi_8 = lift::<S>(8.0 * std::f64::consts::PI);
            *m_i = conn_term - pi_8 * momentum[i];
        }

        finite_tensor(m.to_vec(), &[3])
    }

    fn mean_curvature(&self) -> Result<CausalTensor<S>, PhysicsError> {
        let inv_gamma = self.inverse_spatial_metric()?;
        let k_tensor = self.extrinsic_curvature_elements()?;

        let zero = lift::<S>(0.0);
        let mut k = zero;
        for i in 0..3 {
            for j in 0..3 {
                k = k + inv_gamma[i][j] * k_tensor[i * 3 + j];
            }
        }

        finite_tensor(vec![k], &[1])
    }
}
