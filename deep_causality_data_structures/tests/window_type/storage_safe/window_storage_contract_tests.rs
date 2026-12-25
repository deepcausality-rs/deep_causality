/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! One contract for every window storage: after any number of pushes the window holds the newest
//! `size` elements, oldest first. The full push history is the reference.

#[cfg(feature = "alloc")]
use deep_causality_data_structures::VectorStorage;
use deep_causality_data_structures::{ArrayStorage, SlidingWindow, WindowStorage, window_type};

/// Asserts every accessor of `window` against the push history.
fn assert_window<S: WindowStorage<u32>, const SIZE: usize>(
    window: &SlidingWindow<S, u32>,
    history: &[u32],
) {
    let pushed = history.len();
    let expected = &history[pushed.saturating_sub(SIZE)..];

    assert_eq!(window.size(), SIZE);
    assert_eq!(window.empty(), pushed == 0, "empty after {pushed} pushes");
    assert_eq!(
        window.filled(),
        pushed >= SIZE,
        "filled after {pushed} pushes"
    );
    assert_eq!(
        window.first().ok(),
        expected.first().copied(),
        "first after {pushed} pushes"
    );

    if pushed >= SIZE {
        assert_eq!(window.last().ok(), expected.last().copied());
        assert_eq!(window.slice(), Ok(expected), "slice after {pushed} pushes");
        assert_eq!(window.arr::<SIZE>().as_ref().map(|a| &a[..]), Ok(expected));
        #[cfg(feature = "alloc")]
        assert_eq!(window.vec().as_deref(), Ok(expected));
    } else {
        assert!(window.last().is_err());
        assert!(window.slice().is_err());
        assert!(window.arr::<SIZE>().is_err());
        #[cfg(feature = "alloc")]
        assert!(window.vec().is_err());
    }
}

/// Checks a window after each push, over at least three rewinds.
fn check_window<S: WindowStorage<u32>, const SIZE: usize>(
    mut window: SlidingWindow<S, u32>,
    capacity: usize,
) {
    let mut history = Vec::new();
    assert_window::<S, SIZE>(&window, &history);
    for i in 0..4 * capacity as u32 {
        // Distinct, nonzero values: an unwritten slot reads as zero.
        let value = 1000 + i;
        window.push(value);
        history.push(value);
        assert_window::<S, SIZE>(&window, &history);
    }
}

/// Checks the storage-level view, which is also readable before the window is filled.
fn check_storage<S: WindowStorage<u32>>(mut storage: S, size: usize, capacity: usize) {
    let mut history = Vec::new();
    for i in 0..4 * capacity as u32 {
        assert_eq!(
            storage.get_slice(),
            &history[history.len().saturating_sub(size)..]
        );
        assert!(storage.tail() >= history.len().min(size) && storage.tail() <= capacity);
        assert_eq!(storage.empty(), history.is_empty());
        assert_eq!(storage.filled(), history.len() >= size);
        storage.push(1000 + i);
        history.push(1000 + i);
    }
}

fn check_array<const SIZE: usize, const CAPACITY: usize>() {
    check_window::<_, SIZE>(
        window_type::new_with_array_storage::<u32, SIZE, CAPACITY>(),
        CAPACITY,
    );
    check_window::<_, SIZE>(
        window_type::default_array_storage::<u32, SIZE, CAPACITY>(),
        CAPACITY,
    );
    check_storage(ArrayStorage::<u32, SIZE, CAPACITY>::new(), SIZE, CAPACITY);
}

#[cfg(feature = "alloc")]
fn check_vector<const SIZE: usize>(multiple: usize) {
    let capacity = SIZE * multiple;
    check_window::<_, SIZE>(
        window_type::new_with_vector_storage(SIZE, multiple),
        capacity,
    );
    check_storage(VectorStorage::new(SIZE, multiple), SIZE, capacity);
}

#[test]
fn test_array_storage_contract() {
    check_array::<1, 2>();
    check_array::<1, 5>();
    check_array::<2, 3>();
    check_array::<2, 4>();
    check_array::<3, 4>();
    // The capacity is not a multiple of the size.
    check_array::<3, 8>();
    check_array::<4, 12>();
}

#[cfg(feature = "alloc")]
#[test]
fn test_vector_storage_contract() {
    for multiple in 2..=5 {
        check_vector::<1>(multiple);
        check_vector::<2>(multiple);
        check_vector::<3>(multiple);
        check_vector::<4>(multiple);
    }
}

#[cfg(feature = "alloc")]
#[test]
fn test_vector_storage_contract_capacity_equals_size() {
    check_vector::<1>(1);
    check_vector::<2>(1);
    check_vector::<5>(1);
}

/// A storage that supplies only the required methods, so the trait defaults are in use.
struct ShiftStorage<const SIZE: usize> {
    data: [u32; SIZE],
    len: usize,
}

impl<const SIZE: usize> WindowStorage<u32> for ShiftStorage<SIZE> {
    fn push(&mut self, value: u32) {
        if self.len == SIZE {
            self.data.rotate_left(1);
            self.len -= 1;
        }
        self.data[self.len] = value;
        self.len += 1;
    }

    fn first(&self) -> Result<u32, &'static str> {
        self.get_slice().first().copied().ok_or("empty")
    }

    fn last(&self) -> Result<u32, &'static str> {
        self.get_slice().last().copied().ok_or("empty")
    }

    fn tail(&self) -> usize {
        self.len
    }

    fn size(&self) -> usize {
        SIZE
    }

    fn get_slice(&self) -> &[u32] {
        &self.data[..self.len]
    }
}

#[test]
fn test_trait_defaults_contract() {
    let storage = ShiftStorage {
        data: [0; 3],
        len: 0,
    };
    check_storage(storage, 3, 3);
}

/// Asserts that `arr` refuses every length other than the window size.
fn assert_arr_length_is_checked<S: WindowStorage<u32>>(mut window: SlidingWindow<S, u32>) {
    for value in 1..=4 {
        window.push(value);
    }
    let expected = "Array length does not equal the sliding window size";
    assert_eq!(window.arr::<0>(), Err(expected));
    assert_eq!(window.arr::<2>(), Err(expected));
    assert_eq!(window.arr::<3>(), Ok([2, 3, 4]));
    assert_eq!(window.arr::<4>(), Err(expected));
}

#[test]
fn test_array_storage_arr_refuses_other_lengths() {
    assert_arr_length_is_checked(window_type::new_with_array_storage::<u32, 3, 9>());
}

#[cfg(feature = "alloc")]
#[test]
fn test_vector_storage_arr_refuses_other_lengths() {
    assert_arr_length_is_checked(window_type::new_with_vector_storage(3, 3));
}

#[test]
#[should_panic(expected = "SIZE must be greater than zero")]
fn test_array_storage_refuses_size_zero() {
    ArrayStorage::<u32, 0, 4>::new();
}

#[test]
#[should_panic(expected = "CAPACITY must be greater than SIZE")]
fn test_array_storage_refuses_capacity_equal_to_size() {
    ArrayStorage::<u32, 4, 4>::new();
}

#[test]
#[should_panic(expected = "CAPACITY must be greater than SIZE")]
fn test_default_array_storage_refuses_capacity_equal_to_size() {
    window_type::default_array_storage::<u32, 4, 4>();
}

#[cfg(feature = "alloc")]
#[test]
#[should_panic(expected = "size must be greater than zero")]
fn test_vector_storage_refuses_size_zero() {
    VectorStorage::<u32>::new(0, 4);
}

#[cfg(feature = "alloc")]
#[test]
#[should_panic(expected = "multiple must be greater than zero")]
fn test_vector_storage_refuses_multiple_zero() {
    VectorStorage::<u32>::new(4, 0);
}

#[cfg(feature = "alloc")]
#[test]
#[should_panic(expected = "size * multiple overflows usize")]
fn test_vector_storage_refuses_capacity_overflow() {
    // The wrapped product would be 2.
    VectorStorage::<u32>::new(usize::MAX / 2 + 2, 2);
}

#[cfg(feature = "alloc")]
#[test]
#[should_panic]
fn test_vector_storage_refuses_capacity_above_the_allocation_limit() {
    // `usize::MAX / 4 * 2` elements fit in `usize`; their four bytes each do not fit in `isize`.
    VectorStorage::<u32>::new(usize::MAX / 4, 2);
}
