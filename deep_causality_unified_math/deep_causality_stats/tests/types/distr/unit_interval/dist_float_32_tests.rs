/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_rand::Distribution;
use deep_causality_rand::types::Xoshiro256;
use deep_causality_stats::{Open01, OpenClosed01, StandardUniform};

#[test]
fn test_standard_uniform_f32_sample_range() {
    let mut rng = Xoshiro256::new();
    let dist = StandardUniform;

    for _ in 0..1000 {
        let val: f32 = dist.sample(&mut rng);
        assert!(
            (0.0..1.0).contains(&val),
            "Value {} out of range [0.0, 1.0)",
            val
        );
    }
}

#[test]
fn test_open_closed_01_f32_sample_range() {
    let mut rng = Xoshiro256::new();
    let dist = OpenClosed01;

    for _ in 0..1000 {
        let val: f32 = dist.sample(&mut rng);
        assert!(
            val > 0.0 && val <= 1.0,
            "Value {} out of range (0.0, 1.0]",
            val
        );
    }
}

#[test]
fn test_open01_f32_sample_range() {
    let mut rng = Xoshiro256::new();
    let dist = Open01;

    for _ in 0..1000 {
        let val: f32 = dist.sample(&mut rng);
        assert!(
            val > 0.0 && val < 1.0,
            "Value {} out of range (0.0, 1.0)",
            val
        );
    }
}
