/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::marker::PhantomData;
use deep_causality_rand::types::map::Map;
use deep_causality_rand::{Distribution, RngCore, StandardWord, Xoshiro256};

// Dummy types for testing
#[derive(Debug, Clone)]
struct DummyDistr;

#[derive(Debug, Clone)]
struct DummyFunc;

#[test]
fn test_map_applies_its_function_to_each_draw() {
    let map = Map {
        distr: StandardWord,
        func: |w: u64| (w >> 32) as u32,
        phantom: PhantomData,
    };
    let mut mapped = Xoshiro256::from_seed(42);
    let mut plain = Xoshiro256::from_seed(42);
    for _ in 0..5 {
        assert_eq!(
            u64::from(map.sample(&mut mapped)),
            plain.next_u64() >> 32,
            "the map changed the draw it was given"
        );
    }
}

#[test]
fn test_map_debug_trait() {
    let distr = DummyDistr;
    let func = DummyFunc;
    let map = Map {
        distr,
        func,
        phantom: PhantomData::<(u32, bool)>,
    };

    let debug_str = format!("{:?}", map);
    assert!(debug_str.contains("Map"));
    assert!(debug_str.contains("distr: DummyDistr"));
    assert!(debug_str.contains("func: DummyFunc"));
    assert!(debug_str.contains("phantom: PhantomData<(u32, bool)>"));
}

#[test]
fn test_map_clone_trait() {
    let distr = DummyDistr;
    let func = DummyFunc;
    let map = Map {
        distr,
        func,
        phantom: PhantomData::<(f32, f64)>,
    };

    let cloned_map = map.clone();
    assert_eq!(format!("{:?}", map), format!("{:?}", cloned_map));
}
