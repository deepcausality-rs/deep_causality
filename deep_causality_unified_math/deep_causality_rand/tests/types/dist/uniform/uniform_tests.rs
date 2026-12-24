/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_rand::*;

const SEED: u64 = 0x5EED_2026;

/// Pearson's statistic against equal expected counts.
fn chi_square(counts: &[u32]) -> f64 {
    let expected = counts.iter().sum::<u32>() as f64 / counts.len() as f64;
    counts
        .iter()
        .map(|&c| (c as f64 - expected).powi(2) / expected)
        .sum()
}

// Mock Rng for integer tests
/// A generator that hands out a fixed script of words.
///
/// A constant generator cannot drive a rejection sampler: if its one value is out of band the
/// loop has nothing else to draw. That is a property of rejection sampling rather than a defect,
/// and it is why the out-of-band case below is scripted rather than constant.
struct ScriptedIntRng {
    words: Vec<u64>,
    next: usize,
}

impl RngCore for ScriptedIntRng {
    fn next_u32(&mut self) -> u32 {
        self.next_u64() as u32
    }
    fn next_u64(&mut self) -> u64 {
        let w = *self
            .words
            .get(self.next)
            .expect("the sampler drew more words than the script holds");
        self.next += 1;
        w
    }
    fn fill_bytes(&mut self, _dest: &mut [u8]) {
        unimplemented!()
    }
}

impl Rng for ScriptedIntRng {}

struct MockIntRng {
    val: u64,
}

impl RngCore for MockIntRng {
    fn next_u32(&mut self) -> u32 {
        self.val as u32
    }
    fn next_u64(&mut self) -> u64 {
        self.val
    }
    fn fill_bytes(&mut self, _dest: &mut [u8]) {
        unimplemented!()
    }
}

impl Rng for MockIntRng {}

macro_rules! uniform_int_tests {
    ($ty:ty, $mod_name:ident) => {
        mod $mod_name {
            use super::*;

            #[test]
            fn test_new() {
                let uniform = Uniform::<$ty, UnsignedKind>::new(10, 20).unwrap();
                let mut rng = MockIntRng { val: 5 };
                assert_eq!(uniform.sample(&mut rng), 15);

                let res = Uniform::<$ty, UnsignedKind>::new(20, 10);
                assert_eq!(res.unwrap_err(), UniformDistributionError::InvalidRange);
            }

            #[test]
            fn test_new_inclusive() {
                let uniform = Uniform::<$ty, UnsignedKind>::new_inclusive(10, 20).unwrap();
                let mut rng = MockIntRng { val: 10 };
                assert_eq!(
                    uniform.sample(&mut rng),
                    20,
                    "the closed bound is reachable"
                );

                let res = Uniform::<$ty, UnsignedKind>::new_inclusive(21, 20);
                assert_eq!(res.unwrap_err(), UniformDistributionError::InvalidRange);
            }

            #[test]
            fn test_sample_range() {
                let mut rng = MockIntRng { val: 0 };
                let sample = Uniform::<$ty, UnsignedKind>::new(10, 20)
                    .unwrap()
                    .sample(&mut rng);
                assert_eq!(sample, 10);

                let mut rng = MockIntRng { val: 9 };
                let sample = Uniform::<$ty, UnsignedKind>::new(10, 20)
                    .unwrap()
                    .sample(&mut rng);
                assert_eq!(sample, 19);

                // A word landing on the span itself is out of band and must be thrown away.
                // Folding it back with `% span` would bias the draw, so the generator has to
                // offer a second word.
                let mut rng = ScriptedIntRng {
                    words: vec![10, 3],
                    next: 0,
                };
                let sample = Uniform::<$ty, UnsignedKind>::new(10, 20)
                    .unwrap()
                    .sample(&mut rng);
                assert_eq!(
                    sample, 13,
                    "the rejected word was folded back instead of redrawn"
                );
            }

            #[test]
            fn test_sample_single() {
                let mut rng = MockIntRng { val: 5 };
                let sample =
                    <$ty as SampleUniform<UnsignedKind>>::Sampler::sample_single(10, 20, &mut rng)
                        .unwrap();
                assert_eq!(sample, 15);

                let res =
                    <$ty as SampleUniform<UnsignedKind>>::Sampler::sample_single(20, 10, &mut rng);
                assert_eq!(res.unwrap_err(), UniformDistributionError::InvalidRange);
            }

            #[test]
            fn test_sample_single_inclusive() {
                let mut rng = MockIntRng { val: 5 };
                let sample =
                    <$ty as SampleUniform<UnsignedKind>>::Sampler::sample_single_inclusive(
                        10, 20, &mut rng,
                    )
                    .unwrap();
                assert_eq!(sample, 15);

                let res = <$ty as SampleUniform<UnsignedKind>>::Sampler::sample_single_inclusive(
                    21, 20, &mut rng,
                );
                assert_eq!(res.unwrap_err(), UniformDistributionError::InvalidRange);
            }

            #[test]
            fn test_a_half_open_range_of_width_zero_is_refused() {
                for at in [0, 10, <$ty>::MAX] {
                    let res = Uniform::<$ty, UnsignedKind>::new(at, at);
                    assert_eq!(res.unwrap_err(), UniformDistributionError::InvalidRange);
                }
            }

            #[test]
            fn test_a_single_value_range_holds_that_value() {
                let mut rng = Xoshiro256::from_seed(SEED);
                for at in [0, 10, <$ty>::MAX] {
                    let closed = Uniform::<$ty, UnsignedKind>::new_inclusive(at, at).unwrap();
                    assert_eq!(closed.sample(&mut rng), at);
                }
                let open = Uniform::<$ty, UnsignedKind>::new(<$ty>::MAX - 1, <$ty>::MAX).unwrap();
                assert_eq!(open.sample(&mut rng), <$ty>::MAX - 1);
            }

            #[test]
            fn test_both_ends_of_the_type_are_reachable_only_when_included() {
                // All ones is the largest candidate, all zeros the smallest.
                let closed = Uniform::<$ty, UnsignedKind>::new_inclusive(0, <$ty>::MAX).unwrap();
                assert_eq!(closed.sample(&mut MockIntRng { val: u64::MAX }), <$ty>::MAX);
                assert_eq!(closed.sample(&mut MockIntRng { val: 0 }), 0);

                // Without the top value, the all-ones candidate is rejected and redrawn.
                let open = Uniform::<$ty, UnsignedKind>::new(0, <$ty>::MAX).unwrap();
                let words_per_draw = <$ty>::BITS.div_ceil(64) as usize;
                let mut rng = ScriptedIntRng {
                    words: [vec![u64::MAX; words_per_draw], vec![0; words_per_draw]].concat(),
                    next: 0,
                };
                assert_eq!(open.sample(&mut rng), 0);
                assert_eq!(rng.next, 2 * words_per_draw, "one rejection, one draw");
            }

            #[test]
            fn test_every_value_is_equally_likely() {
                // Pearson's statistic over the 200 values of `50..250`. The span does not divide a
                // power of two: masking to eight bits and folding with `%` would double the first
                // 56 values. The 0.999 quantile of chi-square at 199 degrees of freedom is 266.4.
                let uniform = Uniform::<$ty, UnsignedKind>::new(50, 250).unwrap();
                let mut rng = Xoshiro256::from_seed(SEED);
                let mut counts = [0u32; 200];
                for _ in 0..100_000 {
                    counts[(uniform.sample(&mut rng) - 50) as usize] += 1;
                }
                let statistic = chi_square(&counts);
                assert!(statistic < 266.4, "chi-square {statistic}");
            }
        }
    };
}

uniform_int_tests!(u8, u8_tests);
uniform_int_tests!(u16, u16_tests);
uniform_int_tests!(usize, usize_tests);
uniform_int_tests!(u32, u32_tests);
uniform_int_tests!(u64, u64_tests);
uniform_int_tests!(u128, u128_tests);

#[test]
fn test_a_span_near_the_word_width_is_unbiased() {
    // `3 * 2^62` values: folding a 64-bit word with `%` would give the first third of the range
    // half of all draws. The 0.999 quantile of chi-square at 2 degrees of freedom is 13.816.
    let third = 1u64 << 62;
    let uniform = Uniform::<u64, UnsignedKind>::new(0, 3 * third).unwrap();
    let mut rng = Xoshiro256::from_seed(SEED);
    let mut counts = [0u32; 3];
    for _ in 0..30_000 {
        counts[(uniform.sample(&mut rng) / third) as usize] += 1;
    }
    let statistic = chi_square(&counts);
    assert!(statistic < 13.816, "chi-square {statistic} for {counts:?}");
}

#[test]
fn test_a_u128_draw_takes_two_words_high_half_first() {
    let full = Uniform::<u128, UnsignedKind>::new_inclusive(0, u128::MAX).unwrap();
    let mut rng = ScriptedIntRng {
        words: vec![0x0123_4567_89AB_CDEF, 0xFEDC_BA98_7654_3210],
        next: 0,
    };
    assert_eq!(
        full.sample(&mut rng),
        0x0123_4567_89AB_CDEF_FEDC_BA98_7654_3210
    );
    assert_eq!(rng.next, 2);
}

#[test]
fn test_a_span_of_a_power_of_two_never_rejects() {
    // The mask is the span less one, so every word is accepted.
    let uniform = Uniform::<u64, UnsignedKind>::new(100, 116).unwrap();
    for word in 0..64u64 {
        let mut rng = ScriptedIntRng {
            words: vec![word],
            next: 0,
        };
        assert_eq!(uniform.sample(&mut rng), 100 + word % 16);
    }
}

macro_rules! uniform_float_tests {
    ($ty:ty, $mod_name:ident) => {
        mod $mod_name {
            use super::*;

            #[test]
            fn test_new() {
                let uniform = Uniform::<$ty>::new(10.0, 20.0).unwrap();
                let mut rng = Xoshiro256::from_seed(SEED);
                let sample = uniform.sample(&mut rng);
                assert!((10.0..20.0).contains(&sample));

                let res = Uniform::<$ty>::new(20.0, 10.0);
                assert_eq!(res.unwrap_err(), UniformDistributionError::EmptyRange);

                let res = Uniform::<$ty>::new(10.0, <$ty>::INFINITY);
                assert_eq!(res.unwrap_err(), UniformDistributionError::NonFinite);
            }

            #[test]
            fn test_new_inclusive() {
                let uniform = Uniform::<$ty>::new_inclusive(10.0, 20.0).unwrap();
                let mut rng = Xoshiro256::from_seed(SEED);
                let sample = uniform.sample(&mut rng);
                assert!((10.0..=20.0).contains(&sample));

                let res = Uniform::<$ty>::new_inclusive(21.0, 20.0);
                assert_eq!(res.unwrap_err(), UniformDistributionError::EmptyRange);
            }

            #[test]
            fn test_sample_distribution() {
                let low = 10.0;
                let high = 20.0;
                let uniform = Uniform::<$ty>::new(low, high).unwrap();
                let mut rng = Xoshiro256::from_seed(SEED);
                const NUM_SAMPLES: usize = 100_000;
                let mut sum = 0.0;
                for _ in 0..NUM_SAMPLES {
                    let sample = uniform.sample(&mut rng);
                    assert!((low..high).contains(&sample));
                    sum += sample as f64;
                }
                let mean = sum / NUM_SAMPLES as f64;
                let expected_mean = (low + high) as f64 / 2.0;
                // Five standard deviations of the mean of 100 000 draws: 5 * 10 / sqrt(12 n).
                assert!((mean - expected_mean).abs() < 0.0456);
            }

            #[test]
            fn test_equal_subintervals_are_equally_likely() {
                // The 0.999 quantile of chi-square at 9 degrees of freedom is 27.877. The range
                // spans zero and is not centred on it.
                let uniform = Uniform::<$ty>::new(-3.0, 7.0).unwrap();
                let mut rng = Xoshiro256::from_seed(SEED);
                let mut counts = [0u32; 10];
                for _ in 0..100_000 {
                    counts[(uniform.sample(&mut rng) + 3.0) as usize] += 1;
                }
                let statistic = chi_square(&counts);
                assert!(statistic < 27.877, "chi-square {statistic} for {counts:?}");
            }

            #[test]
            fn test_a_single_value_range() {
                let mut rng = Xoshiro256::from_seed(SEED);
                let closed = Uniform::<$ty>::new_inclusive(2.5, 2.5).unwrap();
                assert_eq!(closed.sample(&mut rng), 2.5);
                assert_eq!(
                    Uniform::<$ty>::new(2.5, 2.5).unwrap_err(),
                    UniformDistributionError::EmptyRange
                );
            }

            #[test]
            fn test_adjacent_endpoints_yield_only_the_lower_one() {
                // Half of the unit draws round onto the excluded endpoint.
                let low: $ty = 1.0;
                let uniform = Uniform::<$ty>::new(low, low.next_up()).unwrap();
                let mut rng = Xoshiro256::from_seed(SEED);
                for _ in 0..1_000 {
                    assert_eq!(uniform.sample(&mut rng), low);
                }
            }

            #[test]
            fn test_non_finite_bounds_are_refused() {
                let (nan, inf, max) = (<$ty>::NAN, <$ty>::INFINITY, <$ty>::MAX);
                // The last pair is finite and its width is not.
                for (low, high) in [
                    (nan, 1.0),
                    (0.0, nan),
                    (0.0, inf),
                    (-inf, 0.0),
                    (inf, 0.0),
                    (-max, max),
                ] {
                    assert_eq!(
                        Uniform::<$ty>::new(low, high).unwrap_err(),
                        UniformDistributionError::NonFinite
                    );
                    assert_eq!(
                        Uniform::<$ty>::new_inclusive(low, high).unwrap_err(),
                        UniformDistributionError::NonFinite
                    );
                }
            }

            #[test]
            fn test_sample_single() {
                let mut rng = Xoshiro256::from_seed(SEED);
                let low = 10.0;
                let high = 20.0;
                let sample =
                    <$ty as SampleUniform<FloatKind>>::Sampler::sample_single(low, high, &mut rng)
                        .unwrap();
                assert!((low..high).contains(&sample));

                let res =
                    <$ty as SampleUniform<FloatKind>>::Sampler::sample_single(20.0, 10.0, &mut rng);
                assert_eq!(res.unwrap_err(), UniformDistributionError::EmptyRange);

                let res = <$ty as SampleUniform<FloatKind>>::Sampler::sample_single(
                    10.0,
                    <$ty>::INFINITY,
                    &mut rng,
                );
                assert_eq!(res.unwrap_err(), UniformDistributionError::NonFinite);
            }

            #[test]
            fn test_sample_single_inclusive() {
                let mut rng = Xoshiro256::from_seed(SEED);
                let low = 10.0;
                let high = 20.0;
                let sample = <$ty as SampleUniform<FloatKind>>::Sampler::sample_single_inclusive(
                    low, high, &mut rng,
                )
                .unwrap();
                assert!((low..=high).contains(&sample));

                let res = <$ty as SampleUniform<FloatKind>>::Sampler::sample_single_inclusive(
                    21.0, 20.0, &mut rng,
                );
                assert_eq!(res.unwrap_err(), UniformDistributionError::EmptyRange);
            }
        }
    };
}

uniform_float_tests!(f32, f32_tests);
uniform_float_tests!(f64, f64_tests);

// The float macro above relies on `as f64` and f64 literals, so `Float106` has its own module.
mod f106_tests {
    use super::*;
    use deep_causality_algebra::Real;
    use deep_causality_num::Float106;

    #[test]
    fn test_new_and_range() {
        let low = Float106::from(10.0);
        let high = Float106::from(20.0);
        let uniform = Uniform::<Float106>::new(low, high).unwrap();
        let mut rng = Xoshiro256::from_seed(SEED);
        for _ in 0..1000 {
            let sample = uniform.sample(&mut rng);
            assert!(
                sample >= low && sample < high,
                "sample {sample:?} out of [10, 20)"
            );
        }

        assert_eq!(
            Uniform::<Float106>::new(high, low).unwrap_err(),
            UniformDistributionError::EmptyRange
        );
    }

    #[test]
    fn test_sample_distribution_mean() {
        let low = Float106::from(10.0);
        let high = Float106::from(20.0);
        let uniform = Uniform::<Float106>::new(low, high).unwrap();
        let mut rng = Xoshiro256::from_seed(SEED);
        const NUM_SAMPLES: usize = 100_000;
        let zero = Float106::from(0.0);
        let sum = (0..NUM_SAMPLES).fold(zero, |acc, _| acc + uniform.sample(&mut rng));
        let mean = sum / Float106::from(NUM_SAMPLES as f64);
        let expected = Float106::from(15.0);
        assert!(
            // Five standard deviations of the mean, as for the narrower scalars.
            (mean - expected).abs() < Float106::from(0.0456),
            "Float106 uniform mean {mean:?} not close to 15"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The upper bound, where rounding reaches it
// ---------------------------------------------------------------------------------------------

/// The word whose unit draw is `1 - 2^-53`, the largest at `f64`.
const TOP: u64 = u64::MAX;

fn scripted(words: &[u64]) -> ScriptedIntRng {
    ScriptedIntRng {
        words: words.to_vec(),
        next: 0,
    }
}

#[test]
fn test_a_draw_rounding_onto_the_excluded_bound_is_redrawn() {
    // `1 + (1 - 2^-53)` lies halfway between `2 - 2^-52` and 2, and ties to even, which is 2.
    let mut rng = scripted(&[TOP, 0]);
    let uniform = Uniform::<f64>::new(1.0, 2.0).unwrap();
    assert_eq!(uniform.sample(&mut rng), 1.0);
    assert_eq!(rng.next, 2, "the first draw is rejected");
}

#[test]
fn test_a_closed_range_reaches_its_upper_bound() {
    let uniform = Uniform::<f64>::new_inclusive(0.0, 1.0).unwrap();
    let mut rng = scripted(&[TOP]);
    assert_eq!(uniform.sample(&mut rng), 1.0);
}

#[test]
fn test_a_closed_range_never_exceeds_its_upper_bound() {
    // The stretched scale of `[0, 1.5]` maps the largest unit draw one step above 1.5.
    let uniform = Uniform::<f64>::new_inclusive(0.0, 1.5).unwrap();
    let mut rng = scripted(&[TOP, 0]);
    assert_eq!(uniform.sample(&mut rng), 0.0);
    assert_eq!(rng.next, 2, "the draw above the bound is rejected");
}

#[test]
fn test_a_closed_range_holds_at_a_narrow_scalar() {
    // An 8-bit significand has so few values that ordinary draws reach the top of the range.
    use deep_causality_num::{BFloat16, lift};
    for (low, high) in [(0.0, 1.0), (0.0, 1.5), (10.0, 20.0), (-3.0, 7.0)] {
        let (low, high) = (lift::<BFloat16>(low), lift::<BFloat16>(high));
        let uniform = Uniform::<BFloat16>::new_inclusive(low, high).unwrap();
        let mut rng = Xoshiro256::from_seed(SEED);
        let mut on_high = 0;
        for _ in 0..20_000 {
            let v = uniform.sample(&mut rng);
            assert!(v >= low && v <= high, "{v:?} left [{low:?}, {high:?}]");
            on_high += usize::from(v == high);
        }
        assert!(on_high > 0, "the closed bound {high:?} is never drawn");
    }
}

// ---------------------------------------------------------------------------------------------
// The unit draw
// ---------------------------------------------------------------------------------------------

mod unit_draw_tests {
    use super::*;
    use deep_causality_num::{BFloat16, Float106, lift};

    #[test]
    fn test_the_top_53_bits_of_one_word_make_an_f64() {
        for (word, expected) in [
            (0, 0.0),
            ((1 << 11) - 1, 0.0),
            (1 << 11, 2f64.powi(-53)),
            (1 << 62, 0.25),
            (3 << 62, 0.75),
            (TOP, 1.0 - 2f64.powi(-53)),
        ] {
            let mut rng = scripted(&[word]);
            assert_eq!(f64::rand_float_gen(&mut rng), expected, "word {word:#x}");
        }
    }

    #[test]
    fn test_a_float106_takes_a_second_word_below_the_first() {
        // 0.25 from the first word, 0.75 of its resolution from the second.
        let mut rng = scripted(&[1 << 62, 3 << 62]);
        let u = Float106::rand_float_gen(&mut rng);
        let expected = Float106::from(0.25) + Float106::from(0.75 * 2f64.powi(-53));
        assert_eq!(u, expected);
        assert_ne!(u, Float106::from(0.25), "the second word is visible");
        assert_eq!(rng.next, 2);
    }

    #[test]
    fn test_a_draw_rounding_onto_one_is_redrawn() {
        // `1 - 2^-53` rounds to 1 in a 24-bit and in an 8-bit significand.
        let mut rng = scripted(&[TOP, 1 << 62]);
        assert_eq!(f32::rand_float_gen(&mut rng), 0.25);
        assert_eq!(rng.next, 2);

        let mut rng = scripted(&[TOP, 1 << 62]);
        assert_eq!(BFloat16::rand_float_gen(&mut rng), lift::<BFloat16>(0.25));
        assert_eq!(rng.next, 2);
    }
}
