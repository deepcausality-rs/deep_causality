/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::WindowStorage;
use alloc::vec::Vec;

/// A highly optimized vector-based sliding window implementation using only safe Rust.
///
/// # Type Parameters
/// * `T` - The type of elements stored in the window. Must implement `PartialEq` and `Copy`.
///
/// # Implementation Notes
/// - The struct is aligned to a 64-byte cache line
/// - The whole capacity is allocated and filled with default values on construction
/// - A push writes at the tail; when the tail reaches the capacity, a rewind moves the window
///   to the start of the vector
#[repr(align(64))]
#[derive(Debug)]
pub struct VectorStorage<T>
where
    T: PartialEq + Copy,
{
    vec: Vec<T>,
    size: usize,
    head: usize,
    tail: usize,
    capacity: usize,
}

impl<T> VectorStorage<T>
where
    T: PartialEq + Copy + Default,
{
    /// Creates a new VectorStorage with pre-allocated capacity.
    ///
    /// # Arguments
    /// * `size` - The maximum number of elements that can be viewed in the sliding window at once
    /// * `multiple` - The capacity multiplier. Total capacity will be size * multiple
    ///
    /// # Returns
    /// A new instance of VectorStorage
    ///
    /// # Panics
    /// If `size` or `multiple` is zero, if `size * multiple` overflows `usize`, or if the storage
    /// would exceed `isize::MAX` bytes.
    ///
    /// # Implementation Notes
    /// - Pre-allocates memory for the entire capacity upfront
    /// - Initializes with default values to avoid reallocation
    /// - Aligns the structure to cache line boundaries
    #[inline(always)]
    pub fn new(size: usize, multiple: usize) -> Self {
        assert!(size > 0, "size must be greater than zero");
        assert!(multiple > 0, "multiple must be greater than zero");
        let capacity = size
            .checked_mul(multiple)
            .expect("size * multiple overflows usize");
        let mut vec = Vec::with_capacity(capacity);
        vec.resize(capacity, T::default());
        Self {
            vec,
            size,
            head: 0,
            tail: 0,
            capacity,
        }
    }
}

impl<T> WindowStorage<T> for VectorStorage<T>
where
    T: PartialEq + Copy + Default,
{
    /// Pushes a new value into the sliding window.
    ///
    /// # Arguments
    /// * `value` - The value to push into the window
    ///
    /// # Implementation Notes
    /// When the tail is at the capacity, the newest `size - 1` elements move to the start of the
    /// vector, and `value` completes the window behind them. A push therefore takes amortized
    /// constant time for a multiple of two or more. With a multiple of one, every push to a
    /// filled window moves `size - 1` elements.
    #[inline(always)]
    fn push(&mut self, value: T) {
        if self.tail == self.capacity {
            // The capacity is at least `size`, so the start index is at least one.
            self.vec
                .copy_within(self.tail - (self.size - 1)..self.tail, 0);
            self.tail = self.size - 1;
        }

        self.vec[self.tail] = value;
        self.tail += 1;
        self.head = self.tail.saturating_sub(self.size);
    }

    /// Returns the first element in the sliding window.
    ///
    /// # Returns
    /// * `Ok(T)` - The first element if the window is not empty
    /// * `Err(&'static str)` - An error message if the window is empty
    ///
    /// # Implementation Notes
    /// - Uses direct indexing for performance
    /// - Maintains safety through explicit empty check
    #[inline(always)]
    fn first(&self) -> Result<T, &'static str> {
        if self.tail == 0 {
            return Err("Vector is empty. Add some elements to the array first");
        }
        Ok(self.vec[self.head])
    }

    /// Returns the last element in the sliding window.
    ///
    /// # Returns
    /// * `Ok(T)` - The last element if the window is filled
    /// * `Err(&'static str)` - An error message if the window is not yet filled
    ///
    /// # Implementation Notes
    /// - Uses direct indexing for performance
    /// - Maintains safety through explicit filled check
    #[inline(always)]
    fn last(&self) -> Result<T, &'static str> {
        if !self.filled() {
            return Err("Vector is not yet filled. Add some elements to the array first");
        }
        Ok(self.vec[self.tail - 1])
    }

    /// Returns the current tail position of the sliding window.
    ///
    /// # Returns
    /// The current tail index
    #[inline(always)]
    fn tail(&self) -> usize {
        self.tail
    }

    /// Returns the size of the sliding window.
    ///
    /// # Returns
    /// The maximum number of elements that can be viewed in the window at once
    #[inline(always)]
    fn size(&self) -> usize {
        self.size
    }

    /// Returns a slice containing all current elements in the sliding window.
    ///
    /// # Returns
    /// A slice containing the current elements from head to tail
    ///
    /// # Implementation Notes
    /// - Uses direct slice indexing for performance
    /// - Maintains safety through proper bounds management
    #[inline(always)]
    fn get_slice(&self) -> &[T] {
        &self.vec[self.head..self.tail]
    }

    /// Checks if the sliding window is filled to its maximum size.
    ///
    /// # Returns
    /// * `true` - If the window contains the maximum number of elements
    /// * `false` - If the window holds fewer elements
    #[inline(always)]
    fn filled(&self) -> bool {
        self.tail >= self.size
    }
}
