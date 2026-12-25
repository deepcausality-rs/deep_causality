/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Conversions between CausalMultiField and other representations.
//!
//! - `from_coefficients`: Create from CausalMultiVector collection
//! - `to_coefficients`: Extract CausalMultiVector collection
//! - Factory methods: `zeros`, `ones`

use crate::types::multifield::ops::gamma;
use crate::{CausalMultiField, CausalMultiVector, CausalMultiVectorError};
use alloc::vec::Vec;
use deep_causality_algebra::{DivisibleByIntegers, Field};
use deep_causality_metric::Metric;
use deep_causality_tensor::{CausalTensor, Tensor};

impl<T> CausalMultiField<T>
where
    T: Field + Copy + Default + PartialOrd,
{
    /// Creates a field filled with zero multivectors.
    ///
    /// # Arguments
    /// * `shape` - Grid dimensions [Nx, Ny, Nz]
    /// * `metric` - The metric signature of the algebra
    /// * `dx` - Grid spacing [dx, dy, dz]
    ///
    /// # Errors
    ///
    /// Returns an error for a metric other than a Euclidean one of dimension 0 to 3.
    pub fn zeros(
        shape: [usize; 3],
        metric: Metric,
        dx: [T; 3],
    ) -> Result<Self, CausalMultiVectorError> {
        gamma::check_metric(&metric)?;
        let matrix_dim = Self::compute_matrix_dim(metric.dimension());
        let full_shape = [shape[0], shape[1], shape[2], matrix_dim, matrix_dim];
        let data = CausalTensor::<T>::zeros(&full_shape);

        Ok(Self {
            data,
            metric,
            dx,
            shape,
        })
    }

    /// Creates a field filled with identity matrices (scalar 1).
    ///
    /// Each cell contains the identity element of the algebra.
    ///
    /// # Errors
    ///
    /// Returns an error for a metric other than a Euclidean one of dimension 0 to 3.
    pub fn ones(
        shape: [usize; 3],
        metric: Metric,
        dx: [T; 3],
    ) -> Result<Self, CausalMultiVectorError> {
        gamma::check_metric(&metric)?;
        let matrix_dim = Self::compute_matrix_dim(metric.dimension());
        let full_shape = [shape[0], shape[1], shape[2], matrix_dim, matrix_dim];

        // Create identity matrices for each cell
        let data = CausalTensor::<T>::from_shape_fn(&full_shape, |idx| {
            // Identity matrix: 1 on diagonal, 0 elsewhere
            if idx[3] == idx[4] {
                T::one()
            } else {
                T::zero()
            }
        });

        Ok(Self {
            data,
            metric,
            dx,
            shape,
        })
    }

    /// Creates a field from a collection of CausalMultiVectors.
    ///
    /// # Arguments
    /// * `mvs` - Flat array of multivectors in row-major order
    /// * `shape` - Grid dimensions [Nx, Ny, Nz]
    /// * `dx` - Grid spacing [dx, dy, dz]
    ///
    /// # Errors
    ///
    /// Returns an error if `mvs` is empty, if its length is not the number of cells, if the metrics
    /// of the multivectors differ, or if their metric is not a Euclidean one of dimension 0 to 3.
    pub fn from_coefficients(
        mvs: &[CausalMultiVector<T>],
        shape: [usize; 3],
        dx: [T; 3],
    ) -> Result<Self, CausalMultiVectorError>
    where
        T: core::ops::Neg<Output = T>,
    {
        let expected_len = shape[0] * shape[1] * shape[2];
        if mvs.len() != expected_len {
            return Err(CausalMultiVectorError::data_length_mismatch(
                expected_len,
                mvs.len(),
            ));
        }
        let metric = mvs
            .first()
            .ok_or_else(CausalMultiVectorError::empty_multivector)?
            .metric();
        if let Some(other) = mvs.iter().find(|mv| mv.metric() != metric) {
            return Err(CausalMultiVectorError::metric_mismatch(
                metric,
                other.metric(),
            ));
        }
        gamma::check_metric(&metric)?;
        let matrix_dim = Self::compute_matrix_dim(metric.dimension());
        let num_blades = 1 << metric.dimension();

        // Flatten all multivector data into a single vector
        let mut flat_data = Vec::with_capacity(mvs.len() * num_blades);
        for mv in mvs {
            flat_data.extend_from_slice(&mv.data);
        }

        let coeffs_shape = [mvs.len(), num_blades];
        let coeffs_tensor = CausalTensor::from_slice(&flat_data, &coeffs_shape);

        // Generate all basis matrices Γ_I [NumBlades, MatrixDim, MatrixDim]
        let basis_tensor = gamma::basis_gammas::<T>(metric.dimension());
        let basis_flat = basis_tensor
            .reshape(&[num_blades, matrix_dim * matrix_dim])
            .expect("reshape failed");

        // Compute M = Σ c_I Γ_I via Matrix Multiplication
        // [Batch, Blades] @ [Blades, D*D] -> [Batch, D*D]
        let matrices_flat = coeffs_tensor.matmul(&basis_flat).expect("matmul failed");

        // Reshape to [Nx, Ny, Nz, D, D]
        let full_shape = [shape[0], shape[1], shape[2], matrix_dim, matrix_dim];
        let data = matrices_flat.reshape(&full_shape).expect("reshape failed");

        Ok(Self {
            data,
            metric,
            dx,
            shape,
        })
    }

    /// Downloads the field to a collection of `CausalMultiVector`s.
    ///
    /// Converts from Matrix Representation back to coefficient form using trace projection.
    ///
    /// Bounded on [`DivisibleByIntegers`] because the trace projection divides by
    /// `d = 2^ceil(dim/2)`. In a field of characteristic 2 that divisor is zero for every
    /// `dim >= 1`, so the scaling step below would divide by zero. `Field` alone does not exclude
    /// such a scalar — it is blanket-implemented and admits every finite field automatically.
    ///
    /// # Panics
    ///
    /// Panics if the metric is not a Euclidean one of dimension 0 to 3 or if the tensor does not
    /// hold one matrix per cell, which only happens for a field built from its carrier tuple.
    pub fn to_coefficients(&self) -> Vec<CausalMultiVector<T>>
    where
        T: core::ops::Neg<Output = T> + DivisibleByIntegers,
    {
        self.assert_matrix_representation();
        let num_cells = self.num_cells();
        let num_blades = 1 << self.metric.dimension();
        let matrix_dim = Self::compute_matrix_dim(self.metric.dimension());

        // Convert matrix_dim to T using Ring arithmetic
        let exponent = self.metric.dimension().div_ceil(2);
        let mut d_val = T::one();
        let two = T::one() + T::one();

        for _ in 0..exponent {
            d_val = d_val * two;
        }

        let scale = T::one() / d_val;

        // Flatten field data to [Batch, D*D]
        let field_flat = self
            .data
            .reshape(&[num_cells, matrix_dim * matrix_dim])
            .expect("reshape failed");

        // Generate inverse basis matrices (Γ_I)⁻¹
        let basis_dual_tensor = gamma::dual_basis_gammas::<T>(self.metric.dimension());
        let basis_dual_flat = basis_dual_tensor
            .reshape(&[num_blades, matrix_dim * matrix_dim])
            .expect("reshape failed");

        // Transpose to [D*D, NumBlades]
        let basis_dual_t = basis_dual_flat
            .permute_axes(&[1, 0])
            .expect("permute failed");

        // Project: Coeffs = Field @ BasisDual_T
        let coeffs_raw = field_flat.matmul(&basis_dual_t).expect("matmul failed");

        // Scale by 1/d
        let scale_tensor = CausalTensor::<T>::from_shape_fn(&[1], |_| scale);
        let coeffs = &coeffs_raw * &scale_tensor;

        // Download and chunk into Multivectors
        let flat_coeffs = coeffs.into_vec();

        flat_coeffs
            .chunks(num_blades)
            .map(|chunk| CausalMultiVector::unchecked(chunk.to_vec(), self.metric))
            .collect()
    }

    /// The field on the same grid with one multivector of `mvs` per cell. A field without cells is
    /// returned unchanged.
    pub(crate) fn with_coefficients(&self, mvs: &[CausalMultiVector<T>]) -> Self
    where
        T: core::ops::Neg<Output = T>,
    {
        if self.num_cells() == 0 {
            return self.clone();
        }
        Self::from_coefficients(mvs, self.shape, self.dx)
            .expect("a field holds one multivector per cell, of a metric with matrices")
    }

    /// Computes the matrix dimension for a given algebra dimension.
    ///
    /// For Cl(p,q,r), the matrix dimension is 2^⌈N/2⌉ where N = p + q + r.
    pub fn compute_matrix_dim(n: usize) -> usize {
        1 << n.div_ceil(2)
    }
}
