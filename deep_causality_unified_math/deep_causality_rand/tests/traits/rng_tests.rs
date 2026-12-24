/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The provided methods on [`Rng`], at their boundaries.

use deep_causality_num::{BFloat16, Float106, lift};
use deep_causality_rand::{
    Distribution, Fill, Rng, RngCore, StandardWord, Uniform, UniformDistributionError, Xoshiro256,
};

/// A generator whose every word is zero — the lower boundary of the word range.
///
/// A real generator reaches it with probability `2^-64`, so no sampling test finds what it finds.
struct ZeroRng;

impl RngCore for ZeroRng {
    fn next_u32(&mut self) -> u32 {
        0
    }
    fn next_u64(&mut self) -> u64 {
        0
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        dest.fill(0);
    }
}

impl Rng for ZeroRng {}

/// A generator whose every word is the largest — the upper boundary.
struct MaxRng;

impl RngCore for MaxRng {
    fn next_u32(&mut self) -> u32 {
        u32::MAX
    }
    fn next_u64(&mut self) -> u64 {
        u64::MAX
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        dest.fill(0xFF);
    }
}

impl Rng for MaxRng {}

// ---------------------------------------------------------------------------------------------
// random_bool at its two endpoints
// ---------------------------------------------------------------------------------------------

#[test]
fn an_impossible_event_never_happens() {
    // `p = 0.0` means the event does not occur, and no word may make it occur. A rule that
    // compared with `<=` would fire on the zero word, which a real generator produces once in
    // `2^64` draws and a zero generator produces at once.
    assert!(
        !ZeroRng.random_bool(0.0),
        "an event of probability zero occurred"
    );

    let mut g = Xoshiro256::from_seed(0x5EED_2026);
    for _ in 0..10_000 {
        assert!(!g.random_bool(0.0), "an event of probability zero occurred");
    }
}

#[test]
fn a_certain_event_always_happens() {
    // The other endpoint, which the largest word must not spoil.
    assert!(
        MaxRng.random_bool(1.0),
        "an event of probability one did not occur"
    );

    let mut g = Xoshiro256::from_seed(0x5EED_2026);
    for _ in 0..10_000 {
        assert!(
            g.random_bool(1.0),
            "an event of probability one did not occur"
        );
    }
}

#[test]
fn the_probability_is_honoured_in_between() {
    let mut g = Xoshiro256::from_seed(0x5EED_2026);
    let n = 200_000;
    for p in [0.01, 0.25, 0.5, 0.9] {
        let hits = (0..n).filter(|_| g.random_bool(p)).count() as f64 / n as f64;
        // Five standard deviations of a binomial frequency over `n` trials.
        let tolerance = 5.0 * (p * (1.0 - p) / n as f64).sqrt();
        assert!(
            (hits - p).abs() < tolerance,
            "p = {p} fired {hits} of the time"
        );
    }
}

#[test]
fn the_probability_is_taken_at_the_callers_scalar() {
    // The parameter is a probability, not an `f64`. A caller working at `f32` or `Float106`
    // states it in their own scalar and gets the same behaviour at the endpoints.
    assert!(!ZeroRng.random_bool(0.0f32));
    assert!(MaxRng.random_bool(1.0f32));
    assert!(!ZeroRng.random_bool(Float106::from(0.0)));
    assert!(MaxRng.random_bool(Float106::from(1.0)));

    let mut g = Xoshiro256::from_seed(0x5EED_2026);
    let n = 100_000;
    let hits = (0..n).filter(|_| g.random_bool(0.25f32)).count() as f64 / n as f64;
    assert!(
        (hits - 0.25).abs() < 0.01,
        "p = 0.25 at f32 fired {hits} of the time"
    );
}

#[test]
#[should_panic(expected = "outside range")]
fn a_probability_above_one_is_refused() {
    Xoshiro256::from_seed(1).random_bool(1.5);
}

#[test]
#[should_panic(expected = "outside range")]
fn a_negative_probability_is_refused() {
    Xoshiro256::from_seed(1).random_bool(-0.1);
}

/// A range with distinct endpoints can be empty at a narrow scalar, and `random_range` panics on
/// it while `Uniform::new` returns an error.
///
/// `BFloat16`'s spacing at a thousand is 8, so `1000.0` and `1001.0` are the same number there and
/// the range between them holds nothing. This is a fact about the scalar rather than about either
/// function, and the two answer it differently on purpose: the infallible convenience refuses by
/// panicking, and the fallible constructor refuses by returning.
///
/// Pinned because a caller whose bounds are close together only meets this at a width where the
/// endpoints collapse, which is exactly where it is least expected.
#[test]
fn test_a_range_the_scalar_collapses_is_empty() {
    let low = lift::<BFloat16>(1000.0);
    let high = lift::<BFloat16>(1001.0);
    assert_eq!(
        low, high,
        "the fixture is wrong: these endpoints must collapse at BFloat16"
    );

    assert!(
        matches!(
            Uniform::new(low, high),
            Err(UniformDistributionError::EmptyRange)
        ),
        "Uniform::new must refuse a collapsed range by returning"
    );

    let panicked = std::panic::catch_unwind(|| {
        let mut rng = Xoshiro256::from_seed(1);
        rng.random_range(low..high)
    });
    assert!(
        panicked.is_err(),
        "random_range must refuse a collapsed range by panicking"
    );

    // Two spacings apart the range holds values, so the refusal above is about these endpoints
    // and not about the type.
    let low = lift::<BFloat16>(1000.0);
    let wide = lift::<BFloat16>(1016.0);
    assert!(low < wide, "1000 and 1016 are distinct at BFloat16");
    let mut rng = Xoshiro256::from_seed(1);
    let drawn: BFloat16 = rng.random_range(low..wide);
    assert!(drawn >= low && drawn < wide, "the draw lies in the range");
}

/// A generator that counts upwards from a starting word.
struct CountingRng {
    word: u64,
}

impl RngCore for CountingRng {
    fn next_u64(&mut self) -> u64 {
        let word = self.word;
        self.word = word.wrapping_add(1);
        word
    }
}

impl Rng for CountingRng {}

// ---------------------------------------------------------------------------------------------
// The exact threshold of random_bool
// ---------------------------------------------------------------------------------------------

#[test]
fn the_event_fires_strictly_below_its_probability() {
    // The word `2^62` is the unit draw 0.25 exactly.
    let quarter = || CountingRng { word: 1 << 62 };
    assert!(!quarter().random_bool(0.25), "0.25 < 0.25 is false");
    assert!(quarter().random_bool(0.25f64.next_up()));
    assert!(!quarter().random_bool(0.25f64.next_down()));
}

#[test]
#[should_panic(expected = "outside range")]
fn a_nan_probability_is_refused() {
    Xoshiro256::from_seed(1).random_bool(f64::NAN);
}

// ---------------------------------------------------------------------------------------------
// random_ratio
// ---------------------------------------------------------------------------------------------

#[test]
fn a_ratio_fires_for_its_exact_share_of_the_residues() {
    // Over three full cycles of residues the event fires exactly `3 * numerator` times. A cycle
    // starting at zero and one starting inside the word range must agree.
    for (numerator, denominator) in [(0u32, 7u32), (1, 7), (3, 7), (6, 7), (7, 7), (1, 1)] {
        for start in [0, 7 * (1 << 40)] {
            let mut g = CountingRng { word: start };
            let hits = (0..3 * denominator)
                .filter(|_| g.random_ratio(numerator, denominator))
                .count();
            assert_eq!(
                hits,
                3 * numerator as usize,
                "{numerator}/{denominator} from word {start}"
            );
        }
    }
}

#[test]
fn a_ratio_is_honoured_by_a_real_generator() {
    let mut g = Xoshiro256::from_seed(0x5EED_2026);
    let n = 200_000;
    let hits = (0..n).filter(|_| g.random_ratio(2, 7)).count() as f64 / n as f64;
    let p = 2.0 / 7.0;
    // Five standard deviations of a binomial frequency over `n` trials.
    let tolerance = 5.0 * (p * (1.0 - p) / n as f64).sqrt();
    assert!((hits - p).abs() < tolerance, "2/7 fired {hits} of the time");
}

#[test]
#[should_panic(expected = "p=8/7 is outside range")]
fn a_ratio_above_one_is_refused() {
    Xoshiro256::from_seed(1).random_ratio(8, 7);
}

#[test]
#[should_panic(expected = "p=0/0 is outside range")]
fn a_ratio_with_a_zero_denominator_is_refused() {
    Xoshiro256::from_seed(1).random_ratio(0, 0);
}

// ---------------------------------------------------------------------------------------------
// The word-sided and generic conveniences
// ---------------------------------------------------------------------------------------------

#[test]
fn sample_and_sample_iter_draw_from_the_given_distribution() {
    let mut g = CountingRng { word: 5 };
    let one: u64 = g.sample(StandardWord);
    assert_eq!(one, 5);
    let rest: Vec<u64> = g.sample_iter(StandardWord).take(3).collect();
    assert_eq!(rest, [6, 7, 8]);
    assert_eq!(g.next_u64(), 9, "the iterator borrows the generator");
}

#[test]
fn random_word_iter_yields_successive_words() {
    let mut g = CountingRng { word: 5 };
    let words: Vec<u64> = g.random_word_iter().take(3).collect();
    assert_eq!(words, [5, 6, 7]);
}

#[test]
fn map_word_applies_the_function_and_draws_nothing_itself() {
    let mut g = CountingRng { word: 5 };
    let tripled = g.map_word(|w: u64| w * 3);
    assert_eq!(tripled.sample(&mut g), 15);
    assert_eq!(tripled.sample(&mut g), 18);
}

#[test]
fn fill_hands_the_generator_to_the_destination() {
    struct Pair(u64, u64);
    impl Fill for Pair {
        fn fill<R: Rng + ?Sized>(&mut self, rng: &mut R) {
            self.0 = rng.next_u64();
            self.1 = rng.next_u64();
        }
    }
    let mut pair = Pair(0, 0);
    CountingRng { word: 5 }.fill(&mut pair);
    assert_eq!((pair.0, pair.1), (5, 6));
}

#[test]
#[should_panic(expected = "NonFinite")]
fn a_range_with_an_infinite_end_is_refused() {
    let _ = Xoshiro256::from_seed(1).random_range(0.0f64..f64::INFINITY);
}
