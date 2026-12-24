/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use alloc::borrow::Cow;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::types::causal_tensor::{element_count, row_major_strides};
use crate::{CausalTensor, CausalTensorError};

impl<T> CausalTensor<T>
where
    T: Clone,
{
    pub(in crate::types::causal_tensor) fn reshape_impl(
        &self,
        new_shape: &[usize],
    ) -> Result<Self, CausalTensorError> {
        if element_count(new_shape) != Some(self.len()) {
            return Err(CausalTensorError::ShapeMismatch);
        }

        let data = self.row_major_data().into_owned();
        Ok(Self::from_vec_and_shape_unchecked(data, new_shape))
    }

    /// The elements in the row-major order of the current shape.
    ///
    /// Borrows the buffer when it is already in that order, and copies the elements out through
    /// the strides when it is not, as after `permute_axes`. An operation that indexes elements by
    /// their row-major position must read them from here: `as_slice()` is the physical order.
    pub(crate) fn row_major_data(&self) -> Cow<'_, [T]> {
        if self.is_contiguous() {
            return Cow::Borrowed(&self.data);
        }

        let offsets = self.row_major_offsets().into_iter();
        Cow::Owned(offsets.map(|offset| self.data[offset].clone()).collect())
    }

    /// Whether the physical buffer is in the logical row-major order of the current shape.
    ///
    /// `pub(crate)` so `extensions::ext_linear` can gate its `to_row_major` fast path on it:
    /// `permute_axes` restrides without moving data, so `as_slice()` is the logical row-major
    /// order only when this holds.
    pub(crate) fn is_contiguous(&self) -> bool {
        self.strides == row_major_strides(&self.shape)
    }

    pub(in crate::types::causal_tensor) fn ravel_impl(self) -> Self {
        let len = self.len();
        Self::from_vec_and_shape_unchecked(self.into_row_major_vec(), &[len])
    }

    pub(in crate::types::causal_tensor) fn permute_axes_impl(
        &self,
        axes: &[usize],
    ) -> Result<Self, CausalTensorError> {
        if axes.len() != self.num_dim() {
            return Err(CausalTensorError::DimensionMismatch);
        }

        // Validate axes uniqueness and bounds
        let mut seen_axes = vec![false; self.num_dim()];
        for &axis in axes {
            if axis >= self.num_dim() || seen_axes[axis] {
                return Err(CausalTensorError::InvalidParameter(
                    "Invalid axes permutation".to_string(),
                ));
            }
            seen_axes[axis] = true;
        }

        let mut new_shape = Vec::with_capacity(self.num_dim());
        let mut new_strides = Vec::with_capacity(self.num_dim());

        for &axis in axes {
            new_shape.push(self.shape[axis]);
            // This creates a correct strided view of the original data.
            new_strides.push(self.strides[axis]);
        }

        Ok(Self {
            data: self.data.clone(),
            shape: new_shape,
            strides: new_strides,
        })
    }
}
