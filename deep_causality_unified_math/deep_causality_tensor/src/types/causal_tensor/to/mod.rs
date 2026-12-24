/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::CausalTensor;
use crate::types::causal_tensor::row_major_strides;
use alloc::vec;
use alloc::vec::Vec;

impl<T> CausalTensor<T> {
    /// Creates a tensor from its elements in row-major order and its shape.
    ///
    /// # Panics
    ///
    /// Panics when the length of `data` is not the element count of `shape`.
    pub fn from_vec(data: Vec<T>, shape: &[usize]) -> Self {
        Self::new(data, shape.to_vec()).unwrap()
    }

    /// Consumes the tensor and returns the underlying data as stored.
    ///
    /// For a tensor returned by `permute_axes` that is not the row-major order of its shape.
    pub fn into_vec(self) -> Vec<T> {
        self.data
    }

    /// Alias for [`into_vec`](Self::into_vec).
    pub fn to_vec(self) -> Vec<T> {
        self.data
    }

    /// Consumes the tensor and returns its elements in the row-major order of its shape.
    pub(crate) fn into_row_major_vec(self) -> Vec<T> {
        if self.strides == row_major_strides(&self.shape) {
            return self.data;
        }
        let offsets = self.row_major_offsets();
        let mut slots: Vec<Option<T>> = self.data.into_iter().map(Some).collect();
        offsets
            .into_iter()
            .map(|offset| {
                slots[offset]
                    .take()
                    .expect("the strides visit each offset exactly once")
            })
            .collect()
    }

    /// The position in the buffer of each element, in the row-major order of the shape.
    pub(in crate::types::causal_tensor) fn row_major_offsets(&self) -> Vec<usize> {
        // An extent before the zero one can be of any size.
        if self.data.is_empty() {
            return Vec::new();
        }
        let mut offsets = vec![0];
        for (&extent, &stride) in self.shape.iter().zip(&self.strides) {
            offsets = offsets
                .iter()
                .flat_map(|&base| (0..extent).map(move |i| base + i * stride))
                .collect();
        }
        offsets
    }
}

impl<T> CausalTensor<T>
where
    T: Copy,
{
    /// Applies `f` to every element and keeps the shape and the strides.
    pub(in crate::types::causal_tensor) fn map_in_place_order<F>(&self, f: F) -> Self
    where
        F: Fn(T) -> T,
    {
        Self {
            data: self.data.iter().map(|&x| f(x)).collect(),
            shape: self.shape.clone(),
            strides: self.strides.clone(),
        }
    }
}
