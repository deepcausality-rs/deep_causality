/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::marker::PhantomData;
use deep_causality_rand::types::iter::Iter;
use deep_causality_rand::{RngCore, StandardWord, Xoshiro256};

// Dummy types for testing
#[derive(Debug, Clone)]
struct DummyDistr;

#[derive(Debug, Clone)]
struct DummyRng;

#[test]
fn test_iter_yields_the_successive_draws_of_its_generator() {
    let mut rng = Xoshiro256::from_seed(42);
    let expected: Vec<u64> = (0..5).map(|_| rng.next_u64()).collect();
    let iter = Iter {
        distr: StandardWord,
        rng: Xoshiro256::from_seed(42),
        phantom: PhantomData::<u64>,
    };
    assert_eq!(iter.take(5).collect::<Vec<_>>(), expected);
}

#[test]
fn test_iter_debug_trait() {
    let distr = DummyDistr;
    let rng = DummyRng;
    let iter = Iter {
        distr,
        rng,
        phantom: PhantomData::<u32>,
    };

    let debug_str = format!("{:?}", iter);
    assert!(debug_str.contains("Iter"));
    assert!(debug_str.contains("distr: DummyDistr"));
    assert!(debug_str.contains("rng: DummyRng"));
    assert!(debug_str.contains("phantom: PhantomData<u32>"));
}

#[test]
fn test_iter_clone_trait() {
    let distr = DummyDistr;
    let rng = DummyRng;
    let iter = Iter {
        distr,
        rng,
        phantom: PhantomData::<bool>,
    };

    let cloned_iter = iter.clone();
    assert_eq!(format!("{:?}", iter), format!("{:?}", cloned_iter));
}
