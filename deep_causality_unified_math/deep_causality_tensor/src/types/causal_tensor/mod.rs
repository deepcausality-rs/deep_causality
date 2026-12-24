/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use alloc::vec;
use alloc::vec::Vec;

use crate::CausalTensorError;

mod algebra;
mod api;
mod arithmetic;
mod display;
mod eq;
mod from;
mod getters;
mod ops;

pub(crate) use ops::tensor_eigen::sym_eig;
mod to;

pub use ops::tensor_ein_sum::ein_sum_op::{EinSumAST, EinSumOp};

/// `CausalTensor` is a low-dimensional (up to ~5-25 dimensions recommended) tensor
/// backed by a single, contiguous `Vec<T>`. It uses a stride-based memory layout
/// for efficient, cache-friendly access and manipulation.
///
/// **Operation Semantics:**
/// Operations on `CausalTensor` generally fall into two categories regarding data handling:
///
/// 1.  **Metadata-Only Operations (e.g., `reshape`, `permute_axes`, `ravel`):**
///     These operations create a new `CausalTensor` instance but do *not* physically reorder
///     or reallocate the underlying data in memory. Instead, they create a *cloned* copy of the
///     original flat data and only modify the `shape` and `strides` metadata to provide a new
///     logical view of the data. This makes them very efficient as they avoid large data movements.
///     A tensor returned by `permute_axes` is a strided view: its buffer is not in the row-major
///     order of its shape. `get` reads through the strides, `as_slice` returns the buffer as stored.
///
/// 2.  **Data-Copying Operations (e.g., `slice`, binary operations like `add`, `sub`, `mul`, `div`,
///     reduction operations like `sum_axes`, `mean_axes`):**
///     These operations create a new `CausalTensor` instance with newly allocated data.
///     The data is either a subset of the original, a transformation of the original, or a result
///     of combining multiple tensors. These operations involve iterating through and copying/computing
///     values into a new `Vec<T>`.
///
/// Two tensors are equal when their shapes are equal and every index holds equal elements, whatever
/// the strides of either.
#[derive(Debug, Clone, Default)]
pub struct CausalTensor<T> {
    pub(crate) data: Vec<T>,
    shape: Vec<usize>,
    strides: Vec<usize>,
}

/// The number of elements a shape implies, or `None` when it cannot be represented.
///
/// The product is taken over the non-zero extents, so a shape with a zero extent is refused as well
/// when its other extents overflow. Every stride of an accepted shape is then representable too.
fn element_count(shape: &[usize]) -> Option<usize> {
    let non_zero = shape
        .iter()
        .filter(|&&extent| extent != 0)
        .try_fold(1usize, |count, &extent| count.checked_mul(extent))?;
    Some(if shape.contains(&0) { 0 } else { non_zero })
}

/// The strides of a buffer in the row-major order of `shape`.
fn row_major_strides(shape: &[usize]) -> Vec<usize> {
    let mut strides = vec![0; shape.len()];
    let mut current_stride = 1;
    // Iterate from the last dimension to the first
    for i in (0..shape.len()).rev() {
        strides[i] = current_stride;
        current_stride *= shape[i];
    }
    strides
}

/// [`element_count`] for the constructors that return no `Result`.
///
/// # Panics
///
/// Panics when the element count of `shape` overflows `usize`.
fn expect_element_count(shape: &[usize]) -> usize {
    element_count(shape).expect("the element count of the shape overflows usize")
}

impl<T> CausalTensor<T> {
    /// Creates a tensor from its elements in row-major order and its shape.
    ///
    /// This constructor validates that the total number of elements implied by the `shape`
    /// matches the length of the provided `data` vector. It also internally calculates
    /// the strides for efficient memory access based on the given `shape`.
    ///
    /// # Arguments
    ///
    /// * `data` - A `Vec<T>` containing the tensor's elements in row-major order.
    /// * `shape` - A `Vec<usize>` defining the dimensions of the tensor.
    ///
    /// # Returns
    ///
    /// A `Result` which is:
    /// * `Ok(Self)` if the `data` length matches the `shape`'s total elements.
    /// * `Err(CausalTensorError::ShapeMismatch)` if the lengths do not match, or if the element
    ///   count of the `shape` overflows `usize`.
    pub fn new(data: Vec<T>, shape: Vec<usize>) -> Result<Self, CausalTensorError> {
        if element_count(&shape) != Some(data.len()) {
            return Err(CausalTensorError::ShapeMismatch);
        }

        // Calculate strides internally, which is the core safety improvement.
        let strides = row_major_strides(&shape);

        Ok(Self {
            data,
            shape,
            strides,
        })
    }

    /// Creates a tensor from a function applied to each index.
    ///
    /// # Arguments
    /// * `shape` - Dimensions of the tensor
    /// * `f` - Function mapping indices to values
    ///
    /// # Panics
    ///
    /// Panics when the element count of `shape` overflows `usize`.
    pub fn from_shape_fn<F>(shape: &[usize], mut f: F) -> Self
    where
        F: FnMut(&[usize]) -> T,
    {
        let total_elements = expect_element_count(shape);
        let mut data = Vec::with_capacity(total_elements);

        if total_elements == 0 {
            return Self::from_vec_and_shape_unchecked(data, shape);
        }

        let rank = shape.len();
        let mut index = vec![0; rank];

        for _ in 0..total_elements {
            data.push(f(&index));

            // Increment index in row-major order
            for i in (0..rank).rev() {
                index[i] += 1;
                if index[i] < shape[i] {
                    break;
                }
                index[i] = 0;
            }
        }

        Self::from_vec_and_shape_unchecked(data, shape)
    }

    /// Internal constructor that calculates strides.
    /// Call only when shape is known to be valid.
    pub(super) fn from_vec_and_shape_unchecked(data: Vec<T>, shape: &[usize]) -> Self {
        let strides = row_major_strides(shape);
        Self {
            data,
            shape: shape.to_vec(),
            strides,
        }
    }
}

impl<T> CausalTensor<T>
where
    T: Clone,
{
    /// Creates a tensor from a slice, cloning the data.
    ///
    /// # Panics
    ///
    /// Panics when the length of `data` is not the element count of `shape`.
    pub fn from_slice(data: &[T], shape: &[usize]) -> Self {
        Self::new(data.to_vec(), shape.to_vec()).unwrap()
    }
}

impl<T> CausalTensor<T>
where
    T: Clone + Default,
{
    /// Creates a tensor of `T::default()` with the given shape, which is zero for every numeric type.
    ///
    /// # Panics
    ///
    /// Panics when the element count of `shape` overflows `usize`.
    pub fn zeros(shape: &[usize]) -> Self {
        let total_elements = expect_element_count(shape);
        let data = vec![T::default(); total_elements];
        Self::from_vec_and_shape_unchecked(data, shape)
    }
}
