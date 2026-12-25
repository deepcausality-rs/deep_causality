/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::CausalMultiField;
use crate::types::multifield::ops::gamma;
use deep_causality_metric::Metric;
use deep_causality_tensor::CausalTensor;

impl<A, S> CausalMultiField<A, S> {
    /// Returns the metric signature of the algebra.
    #[inline]
    pub fn metric(&self) -> Metric {
        self.metric
    }

    /// Returns the grid spacing.
    #[inline]
    pub fn dx(&self) -> &[S; 3] {
        &self.dx
    }

    /// Returns the grid shape [Nx, Ny, Nz].
    #[inline]
    pub fn shape(&self) -> &[usize; 3] {
        &self.shape
    }

    /// Returns the total number of grid cells.
    #[inline]
    pub fn num_cells(&self) -> usize {
        self.shape[0] * self.shape[1] * self.shape[2]
    }

    /// Returns the matrix dimension for the algebra.
    ///
    /// For Cl(p,q,r), the matrix dimension is 2^⌈N/2⌉ where N = p + q + r.
    #[inline]
    pub fn matrix_dim(&self) -> usize {
        let n = self.metric.dimension();
        1 << n.div_ceil(2)
    }

    /// Returns a reference to the underlying tensor.
    #[inline]
    pub fn data(&self) -> &CausalTensor<A> {
        &self.data
    }
}

impl<A, S: PartialEq> CausalMultiField<A, S> {
    /// Panics unless both fields have the same metric, live on the same grid and store tensors of
    /// the same shape. Tensors of different shapes can broadcast.
    pub(crate) fn assert_same_grid(&self, rhs: &Self) {
        assert_eq!(self.metric, rhs.metric, "Metric mismatch");
        assert_eq!(self.shape, rhs.shape, "Shape mismatch");
        assert!(self.dx == rhs.dx, "Grid spacing mismatch");
        assert_eq!(self.data.shape(), rhs.data.shape(), "Tensor shape mismatch");
    }

    /// Panics unless the matrix product of the two fields is their geometric product.
    pub(crate) fn assert_same_algebra(&self, rhs: &Self) {
        self.assert_same_grid(rhs);
        self.assert_matrix_representation();
        rhs.assert_matrix_representation();
    }
}

impl<A, S> CausalMultiField<A, S> {
    /// Panics unless the field stores one matrix per cell that represents the algebra of the
    /// metric. A field built from its carrier tuple is not checked on construction.
    pub(crate) fn assert_matrix_representation(&self) {
        if let Err(e) = gamma::check_metric(&self.metric) {
            panic!("{e}");
        }
        let [nx, ny, nz] = self.shape;
        let dim = self.matrix_dim();
        assert_eq!(
            self.data.shape(),
            [nx, ny, nz, dim, dim],
            "Tensor shape mismatch"
        );
    }
}
