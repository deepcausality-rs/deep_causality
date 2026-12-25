/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Differential operators for CausalMultiField.
//!
//! Implements curl, divergence, and gradient using central-difference stencils.

use crate::CausalMultiField;
use crate::types::multifield::ops::gamma;
use alloc::vec;
use deep_causality_algebra::{DivisibleByIntegers, Ring};
use deep_causality_tensor::{CausalTensor, Tensor};

/// Axis enumeration for differential operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X = 0,
    Y = 1,
    Z = 2,
}

impl Axis {
    fn index(self) -> usize {
        self as usize
    }
}

impl<T> CausalMultiField<T>
where
    T: DivisibleByIntegers + Copy + Default + PartialOrd,
{
    /// Computes the curl: ∇ × F.
    ///
    /// Returns the grade-2 component of the gradient ∇F.
    pub fn curl(&self) -> Self
    where
        T: Ring + core::ops::Neg<Output = T>,
    {
        self.gradient().grade_project(2)
    }

    /// Computes the divergence: ∇ · F.
    ///
    /// Returns the scalar part (Grade 0) of the gradient ∇F.
    pub fn divergence(&self) -> Self
    where
        T: Ring + core::ops::Neg<Output = T>,
    {
        self.gradient().grade_project(0)
    }

    /// Computes the gradient: ∇F.
    ///
    /// Returns the full geometric derivative field (all grades), `Σ γᵢ ∂ᵢF` over the generators of
    /// the algebra, at most three. In `Cl(0)`, which has none, it is zero.
    ///
    /// # Panics
    ///
    /// Panics if the metric is not a Euclidean one of dimension 0 to 3 or if the tensor does not
    /// hold one matrix per cell.
    pub fn gradient(&self) -> Self
    where
        T: Ring + core::ops::Neg<Output = T>,
    {
        self.assert_matrix_representation();
        let n = self.metric.dimension();
        let gammas = gamma::gammas::<T>(n);
        let data = [Axis::X, Axis::Y, Axis::Z]
            .into_iter()
            .take(n)
            .enumerate()
            .map(|(i, axis)| self.apply_gamma(&gammas, i, &self.partial_derivative(axis)))
            .reduce(|sum, term| &sum + &term)
            .unwrap_or_else(|| CausalTensor::zeros(self.data.shape()));

        Self {
            data,
            metric: self.metric,
            dx: self.dx,
            shape: self.shape,
        }
    }

    /// Computes the partial derivative along a given axis.
    ///
    /// Uses central difference: ∂F/∂x ≈ (F[x+1] - F[x-1]) / (2dx)
    ///
    /// This implementation works on the flat data vector to avoid
    /// needing range-based slice operations.
    pub fn partial_derivative(&self, axis: Axis) -> CausalTensor<T>
    where
        T: Ring,
    {
        let axis_idx = axis.index();
        let n = self.shape[axis_idx];

        if n < 3 {
            return CausalTensor::<T>::zeros(self.data.shape());
        }

        let shape = self.data.shape().to_vec();
        let total_elements: usize = shape.iter().product();

        // Compute strides for indexing
        let mut strides = vec![1usize; shape.len()];
        for i in (0..shape.len() - 1).rev() {
            strides[i] = strides[i + 1] * shape[i + 1];
        }

        // `reshape` puts a permuted tensor into the row-major order the strides describe.
        let data_vec = self.data.reshape(&shape).expect("reshape failed").to_vec();
        let axis_stride = strides[axis_idx];
        let two_dx = self.dx[axis_idx] + self.dx[axis_idx];
        let inv_two_dx = T::one() / two_dx;

        // Compute central differences
        let mut result_vec = vec![T::zero(); total_elements];

        for (flat_idx, val) in result_vec.iter_mut().enumerate() {
            // Convert flat index to multi-index
            let mut multi_idx = vec![0usize; shape.len()];
            let mut remainder = flat_idx;
            for d in 0..shape.len() {
                multi_idx[d] = remainder / strides[d];
                remainder %= strides[d];
            }

            let i = multi_idx[axis_idx];

            // Central difference: skip boundaries
            if i >= 1 && i < n - 1 {
                // Calculate indices for i+1 and i-1
                let forward_idx = flat_idx + axis_stride;
                let backward_idx = flat_idx - axis_stride;

                let diff = data_vec[forward_idx] - data_vec[backward_idx];
                *val = diff * inv_two_dx;
            }
            // Boundary points (i=0 or i=n-1) are left as zero
        }

        CausalTensor::from_slice(&result_vec, &shape)
    }

    /// Multiplies the matrix of every cell of `t` by the gamma matrix `gamma_idx` from the left.
    fn apply_gamma(
        &self,
        gammas: &CausalTensor<T>,
        gamma_idx: usize,
        t: &CausalTensor<T>,
    ) -> CausalTensor<T>
    where
        T: Ring,
    {
        let d = self.matrix_dim();
        let gamma_mat = gammas.slice(0, gamma_idx).expect("slice gamma failed");
        let gamma_data = gamma_mat.to_vec();
        let t_data = t.as_slice();

        let mut result = vec![T::zero(); t_data.len()];
        for (cell, out) in t_data.chunks(d * d).zip(result.chunks_mut(d * d)) {
            for i in 0..d {
                for j in 0..d {
                    out[i * d + j] = (0..d).fold(T::zero(), |sum, k| {
                        sum + gamma_data[i * d + k] * cell[k * d + j]
                    });
                }
            }
        }
        CausalTensor::from_slice(&result, t.shape())
    }
}
