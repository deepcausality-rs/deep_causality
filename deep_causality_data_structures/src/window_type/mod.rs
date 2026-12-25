/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use core::marker::PhantomData;

#[cfg(feature = "alloc")]
use crate::VectorStorage;
use crate::{ArrayStorage, WindowStorage};

pub(crate) mod storage;
pub(crate) mod storage_safe;

/// Returns a new sliding window with a vector storage and the size and capacity given as parameters.
///
/// # Arguments
///
/// * `size: usize` - Maximum number of elements held in the sliding window.
/// * `multiple: usize` - Multiplier to calculate capacity as size * multiple
///
/// Capacity refers to the maximum number of elements before a rewind occurs.
///
/// # Panics
///
/// If `size` or `multiple` is zero, if `size * multiple` overflows `usize`, or if the storage
/// would exceed `isize::MAX` bytes.
///
/// # Example
///
/// ```
/// use deep_causality_data_structures::{VectorStorage,window_type, SlidingWindow};
///
/// // Size refers to the maximum number of elements the sliding window can store.
/// const SIZE: usize = 4;
/// // Multiplier to calculate capacity as size * multiple.
/// const MULT: usize = 300; // Capacity: 4 * 300 = 1200
///
/// // SlidingWindow requires PartialEq + Copy + Default
/// #[derive(Default, Debug, Copy, Clone, Hash, Eq, PartialEq)]
/// pub struct Data {
///    dats: i32,
/// }
///
/// let mut window: SlidingWindow<VectorStorage<Data>, Data>=window_type::new_with_vector_storage(SIZE, MULT);
///
/// assert!(window.empty());
/// assert_eq!(window.size(), SIZE);
/// ```
#[cfg(feature = "alloc")]
pub fn new_with_vector_storage<T>(
    size: usize,
    multiple: usize,
) -> SlidingWindow<VectorStorage<T>, T>
where
    T: PartialEq + Copy + Default,
{
    let storage = VectorStorage::new(size, multiple);
    SlidingWindow::with_storage(storage)
}

/// Returns a new sliding window with an const generic array storage and
/// the size and capacity given as generic parameters.
///
/// # Const Generic Arguments
/// *  SIZE: usize - Maximum number of elements held in the sliding window
/// * `CAPACITY: usize` - Maximum number of elements before a rewind occurs
///
/// Note, CAPACITY > SIZE and capacity should be a multiple of size.
/// For example, size 4 should be stored 300 times before rewind;
/// 4 * 300 = 1200
///
/// # Panics
///
/// If SIZE is zero or CAPACITY is not greater than SIZE.
///
/// # Example
/// ```
/// use deep_causality_data_structures::{ArrayStorage, SlidingWindow,window_type};
///
/// // Size refers to the maximum number of elements the sliding window can store.
/// const SIZE: usize = 4;
/// // Capacity refers to the maximum number of elements before a rewind occurs.
/// // Note, CAPACITY > SIZE and capacity should be a multiple of size.
/// // For example, size 4 should be stored 300 times before rewind;
/// // 4 * 300 = 1200
/// const CAPACITY: usize = 1200;
///
/// // SlidingWindow requires PartialEq + Copy + Default
/// #[derive(Default, Debug, Copy, Clone, Hash, Eq, PartialEq)]
/// pub struct Data {
///    dats: i32,
/// }
///
/// // Util function that helps with type inference.
/// fn get_sliding_window() -> SlidingWindow<ArrayStorage<Data, SIZE, CAPACITY>, Data> {
///     window_type::new_with_array_storage()
/// }
///
///   let mut window = get_sliding_window();
///   assert_eq!(window.size(), SIZE);
///
/// ```
///
pub fn new_with_array_storage<T, const SIZE: usize, const CAPACITY: usize>()
-> SlidingWindow<ArrayStorage<T, SIZE, CAPACITY>, T>
where
    T: PartialEq + Copy + Default,
    [T; SIZE]: Sized,
    [T; CAPACITY]: Sized,
{
    let storage = ArrayStorage::new();
    SlidingWindow::with_storage(storage)
}

/// Returns the same sliding window as [`new_with_array_storage`], built through
/// `ArrayStorage::default`.
///
/// # Panics
///
/// If SIZE is zero or CAPACITY is not greater than SIZE.
pub fn default_array_storage<
    T: PartialEq + Copy + Default,
    const SIZE: usize,
    const CAPACITY: usize,
>() -> SlidingWindow<ArrayStorage<T, SIZE, CAPACITY>, T> {
    SlidingWindow::with_storage(ArrayStorage::default())
}

pub struct SlidingWindow<S, T>
where
    T: PartialEq + Copy + Default,
    S: WindowStorage<T>,
{
    storage: S,
    ty: PhantomData<T>,
}

impl<S, T> SlidingWindow<S, T>
where
    T: PartialEq + Copy + Default,
    S: WindowStorage<T>,
{
    pub(crate) fn with_storage(storage: S) -> Self {
        Self {
            storage,
            ty: Default::default(),
        }
    }
}

impl<S, T> SlidingWindow<S, T>
where
    T: PartialEq + Copy + Default,
    S: WindowStorage<T>,
{
    /// Appends a new element at the end of the sliding window.
    /// If the window is filled, the oldest element is dropped.
    pub fn push(&mut self, value: T) {
        self.storage.push(value)
    }
    /// Returns the first (oldest) element in the sliding window
    ///
    /// # Errors
    ///
    /// If the window is empty.
    pub fn first(&self) -> Result<T, &'static str> {
        self.storage.first()
    }
    /// Returns the last (newest) element in the sliding window
    ///
    /// # Errors
    ///
    /// If the window is not yet filled.
    pub fn last(&self) -> Result<T, &'static str> {
        self.storage.last()
    }
    /// Returns true if the window is empty.
    pub fn empty(&self) -> bool {
        self.storage.empty()
    }
    /// Returns true if the window is filled.
    pub fn filled(&self) -> bool {
        self.storage.filled()
    }
    /// Returns the window size
    pub fn size(&self) -> usize {
        self.storage.size()
    }
    /// Returns the sliding window as a fixed size static array.
    ///
    /// # Errors
    ///
    /// If the window is not yet filled, or if `SIZE` is not the window size.
    pub fn arr<const SIZE: usize>(&self) -> Result<[T; SIZE], &'static str> {
        self.storage.arr()
    }
    /// Returns sliding window as slice
    ///
    /// # Errors
    ///
    /// If the window is not yet filled.
    pub fn slice(&self) -> Result<&[T], &'static str> {
        self.storage.slice()
    }
    /// Returns the sliding window as a vector.
    ///
    /// # Errors
    ///
    /// If the window is not yet filled.
    #[cfg(feature = "alloc")]
    pub fn vec(&self) -> Result<Vec<T>, &'static str> {
        self.storage.vec()
    }
}
