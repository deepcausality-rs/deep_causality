/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_rand::{Distribution, SampleRange, Uniform};
use deep_causality_rand::{Rng, RngCore, RngError, UniformDistributionError};

// Mock Rng for deterministic testing
struct MockFloatRng {
    val: f64,
}

impl RngCore for MockFloatRng {
    fn next_u32(&mut self) -> u32 {
        (self.val * u32::MAX as f64) as u32
    }
    fn next_u64(&mut self) -> u64 {
        (self.val * u64::MAX as f64) as u64
    }
    fn fill_bytes(&mut self, _dest: &mut [u8]) {
        unimplemented!()
    }
}

impl Rng for MockFloatRng {}

#[test]
fn test_f32_sample_single_in_range() {
    let mut rng = MockFloatRng { val: 0.5 };
    let range = 10.0f32..20.0f32;
    let sample = range.sample_single(&mut rng).unwrap();
    assert_eq!(sample, 15.0, "the middle word is the middle of the range");

    // `random_range(a..b)` and `Uniform::new(a, b).sample()` are the same mathematical draw, so
    // they must return the same value.
    let mut rng2 = MockFloatRng { val: 0.5 };
    let via_uniform: f32 = Uniform::new(10.0f32, 20.0f32).unwrap().sample(&mut rng2);
    assert_eq!(sample, via_uniform, "the two range APIs must agree");
}

#[test]
fn test_f32_sample_single_empty_range_error() {
    let mut rng = MockFloatRng { val: 0.5 };
    let range = 20.0f32..10.0f32;
    let res = range.sample_single(&mut rng);
    assert_eq!(
        res.unwrap_err(),
        RngError::InvalidRange(UniformDistributionError::InvalidRange)
    );
}

// `Range` has an inherent `is_empty`, so the trait method is called by its full name.
#[test]
fn test_f32_is_empty() {
    let range_empty = 10.0f32..10.0f32;
    assert!(SampleRange::is_empty(&range_empty));

    let range_valid = 10.0f32..20.0f32;
    assert!(!SampleRange::is_empty(&range_valid));

    let range_inverted = 20.0f32..10.0f32;
    assert!(SampleRange::is_empty(&range_inverted));
}

#[test]
fn test_f64_sample_single_in_range() {
    let mut rng = MockFloatRng { val: 0.5 };
    let range = 10.0f64..20.0f64;
    let sample = range.sample_single(&mut rng).unwrap();
    assert_eq!(sample, 15.0, "the middle word is the middle of the range");

    // The same agreement as the `f32` case above.
    let mut rng2 = MockFloatRng { val: 0.5 };
    let via_uniform: f64 = Uniform::new(10.0f64, 20.0f64).unwrap().sample(&mut rng2);
    assert_eq!(sample, via_uniform, "the two range APIs must agree");
}

#[test]
fn test_f64_sample_single_empty_range_error() {
    let mut rng = MockFloatRng { val: 0.5 };
    let range = 20.0f64..10.0f64;
    let res = range.sample_single(&mut rng);
    assert_eq!(
        res.unwrap_err(),
        RngError::InvalidRange(UniformDistributionError::InvalidRange)
    );
}

#[test]
fn test_f64_is_empty() {
    let range_empty = 10.0f64..10.0f64;
    assert!(SampleRange::is_empty(&range_empty));

    let range_valid = 10.0f64..20.0f64;
    assert!(!SampleRange::is_empty(&range_valid));

    let range_inverted = 20.0f64..10.0f64;
    assert!(SampleRange::is_empty(&range_inverted));
}

#[test]
fn test_f64_sample_single_starts_at_the_included_bound() {
    let mut rng = MockFloatRng { val: 0.0 };
    assert_eq!((-3.5f64..7.0).sample_single(&mut rng), Ok(-3.5));
}

#[test]
fn test_f64_non_finite_bounds_are_refused() {
    // A NaN bound compares false both ways, so the range is not `is_empty`, and the sampler's own
    // check has to refuse it.
    for range in [
        f64::NAN..1.0,
        0.0..f64::NAN,
        0.0..f64::INFINITY,
        f64::NEG_INFINITY..0.0,
    ] {
        let mut rng = MockFloatRng { val: 0.5 };
        assert_eq!(
            range.sample_single(&mut rng),
            Err(RngError::InvalidRange(UniformDistributionError::NonFinite))
        );
    }
}

#[test]
fn test_f64_a_width_that_overflows_is_refused() {
    let mut rng = MockFloatRng { val: 0.5 };
    assert_eq!(
        (-f64::MAX..f64::MAX).sample_single(&mut rng),
        Err(RngError::InvalidRange(UniformDistributionError::NonFinite))
    );
}

#[test]
fn test_unsigned_ranges() {
    let mut rng = MockFloatRng { val: 0.0 };
    assert_eq!((250u8..255).sample_single(&mut rng), Ok(250));
    assert_eq!(
        (u64::MAX - 1..u64::MAX).sample_single(&mut rng),
        Ok(u64::MAX - 1),
        "a one-value range holds its start"
    );
    let empty = 7u64..7;
    assert!(SampleRange::is_empty(&empty));
    assert_eq!(
        empty.sample_single(&mut rng),
        Err(RngError::InvalidRange(
            UniformDistributionError::InvalidRange
        ))
    );
}
