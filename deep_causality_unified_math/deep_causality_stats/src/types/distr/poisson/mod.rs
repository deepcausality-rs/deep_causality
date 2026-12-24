/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The Poisson distribution.

use crate::{RandScalar, StandardUniform, StatsError};
use deep_causality_algebra::{Real, RealField};
use deep_causality_num::ToPrimitive;
use deep_causality_rand::{Distribution, Rng};

/// The largest rate this sampler accepts.
///
/// Knuth's algorithm multiplies uniform draws until the product falls below `e^{-λ}`. Two things
/// bound it from above:
///
/// - **Underflow.** `e^{-λ}` underflows to zero somewhere near `λ = 745` at `f64`. Against a
///   threshold of zero the loop ends where the product itself underflows, which depends on the
///   scalar and not on the rate.
/// - **Cost.** The expected iteration count is `λ + 1`, so the algorithm is linear in the rate. It
///   is right for the small rates a simulation asks for and wrong for large ones.
///
/// The cap is the same at every scalar. `e^{-500}` is representable in `f64` and in `Float106`. At
/// `f32` and `BFloat16`, `e^{-λ}` leaves the normal range near `λ = 87`, and the sampler splits a
/// larger rate into equal parts whose thresholds are representable.
///
/// A rate above this is refused rather than approximated. Switching to a different algorithm above
/// the cap would be a reasonable alternative; refusing is chosen here because a silent change of
/// method is harder to reason about than an error, and no caller in this workspace needs it.
pub const MAX_RATE: f64 = 500.0;

/// The most iterations one draw will take before returning the count it has reached.
///
/// The loop is bounded in *expectation* — `λ + 1` iterations — but not in the worst case, and the
/// worst case is not merely slow. A generator returning a uniform draw of `1 - 2^-53` every time
/// decays the product by that factor per step, so falling below `e^{-4}` would take about
/// `4 · 2^53 ≈ 3.6e16` iterations. That is a hang, not a delay.
///
/// This was found by the test in this crate that samples from an all-ones generator: it did not
/// fail, it never returned.
///
/// A sound generator reaches this cap with probability far below any scale worth naming — at the
/// largest admissible rate the expected count is 501, and the tail of the iteration count decays
/// geometrically. So the cap costs nothing in practice and converts a hang into a value.
pub const MAX_ITERATIONS: u64 = 1_000_000;

/// The Poisson distribution with rate `λ`, supported on the non-negative integers.
///
/// `mean = variance = λ`. A sampler that gets the mean right and the spread wrong is a common
/// failure, so both are worth asserting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poisson<T> {
    rate: T,
}

impl<T> Poisson<T>
where
    T: RealField + ToPrimitive,
{
    /// Construct from a rate.
    ///
    /// Refuses a negative, non-finite, or out-of-range rate. See [`MAX_RATE`] for why the range is
    /// bounded above. A rate of exactly zero is accepted and gives a constant zero, which is the
    /// distribution's correct degenerate case.
    pub fn new(rate: T) -> Result<Self, StatsError> {
        if !rate.is_finite() {
            return Err(StatsError::NonFiniteInput(
                "the Poisson distribution is not defined at a non-finite rate",
            ));
        }
        if rate < T::zero() {
            return Err(StatsError::NegativeProbability(
                "the Poisson distribution needs a non-negative rate",
            ));
        }
        let as_f64 = rate
            .to_f64()
            .ok_or(StatsError::NonFiniteInput("the rate does not lower to f64"))?;
        if as_f64 > MAX_RATE {
            return Err(StatsError::NonPositiveScale(
                "the Poisson rate exceeds the range this sampler's algorithm serves; see MAX_RATE",
            ));
        }
        Ok(Self { rate })
    }

    /// The rate `λ`.
    pub fn rate(&self) -> T {
        self.rate
    }
}

/// Knuth's algorithm: multiply uniform draws until the product falls below `e^{-λ}`.
///
/// Where `e^{-λ}` is too small for the scalar to hold at full precision, the rate is halved until
/// it is not, and the counts of the equal parts are added: a sum of independent Poisson counts is
/// Poisson with the summed rate.
impl<T> Distribution<u64> for Poisson<T>
where
    T: RandScalar + ToPrimitive,
    StandardUniform: Distribution<T>,
{
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> u64 {
        let two = T::one() + T::one();
        let mut part_rate = self.rate;
        let mut parts = 1_u32;
        let mut threshold = Real::exp(-part_rate);
        // A threshold whose last place underflows has lost significant bits, or is zero.
        while threshold * T::epsilon() <= T::zero() {
            part_rate /= two;
            parts *= 2;
            threshold = Real::exp(-part_rate);
        }

        let mut k = 0_u64;
        for _ in 0..parts {
            let mut product = T::one();
            // Only a degenerate generator reaches the cap. See `MAX_ITERATIONS`.
            while k < MAX_ITERATIONS {
                product *= StandardUniform.sample(rng);
                if product <= threshold {
                    break;
                }
                k += 1;
            }
        }
        k
    }
}
