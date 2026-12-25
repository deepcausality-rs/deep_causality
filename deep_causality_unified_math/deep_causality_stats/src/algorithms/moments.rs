/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Mean, variance and standard deviation over a sample.
//!
//! The dispersions come in two forms: corrected, dividing by `n − 1`, and population, dividing by
//! `n`.
//!
//! # An intermediate that fails the working scalar is a defect, not a limitation
//!
//! Every reduction below is written so that an answer the working scalar can hold is returned as a
//! number rather than as an artefact of how it was formed. An intermediate fails in two ways, and
//! each has its own answer here.
//!
//! It can leave the type. A rescaled second pass runs where the sum saturated: it costs nothing on
//! the ordinary path, and on the extreme one it is the difference between `mean([3e38, 3e38])`
//! returning `3e38` at `BFloat16` and returning `+∞`.
//!
//! It can also stall inside the type, which is quieter and bites far sooner. A running total grows
//! while its addends do not, and once the total passes the point where an addend falls below its
//! last place, every further addend rounds away — no infinity, no error, just a total that stops
//! moving. Every sum here is therefore formed as a balanced tree by `pairwise_sum`, including the
//! rescaled passes, which are just as exposed: a left-to-right `mean([3e38; 1000])` at `BFloat16`
//! returns 7.68e37 not because the sum overflows but because the *rescaled* sum of a thousand ones
//! stalls at 256.

use crate::errors::stats_error::StatsError;
use crate::types::pairwise_sum::{PairwiseSum, pairwise_sum};
use alloc::vec::Vec;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

/// The arithmetic mean.
///
/// Refuses the empty sample: the mean of no observations is not zero, it is undefined, and
/// returning zero would put a plausible number where there is no answer.
///
/// # The sum's reach is not the mean's
///
/// The mean of a finite sample is a convex combination of it, so it is bounded in magnitude by the
/// largest observation and is always representable. The sum is not: two observations at `3e38`
/// overflow `BFloat16` while their mean does not. Where the sum saturates, the mean is
/// re-formed through the largest magnitude in the sample — every scaled observation then lies in
/// `[−1, 1]`, the scaled sum is bounded by `n`, and multiplying the scaled mean back by the scale
/// last cannot leave the type because the result is bounded by the scale itself.
///
/// A sample that carries a non-finite observation is a different case, and it keeps the saturated
/// sum: `±∞` and `NaN` are the answer there rather than an artefact of the intermediate, and the
/// rescaling would turn an honest infinity into a `NaN`.
pub fn mean<T>(xs: &[T]) -> Result<T, StatsError>
where
    T: RealField + FromPrimitive,
{
    if xs.is_empty() {
        return Err(StatsError::EmptyInput(
            "the mean of no observations is undefined",
        ));
    }
    let n = count::<T>(xs.len())?;
    let sum = pairwise_sum(xs, |x| x);
    if sum.is_finite() || xs.iter().any(|x| !x.is_finite()) {
        return Ok(sum / n);
    }

    // The sum left the type although every observation is inside it. Re-form through the largest
    // magnitude. It is strictly positive here: an all-zero sample sums to zero, which is finite.
    let scale = largest_magnitude(xs);
    let scaled = pairwise_sum(xs, |x| x / scale);
    Ok(scaled / n * scale)
}

/// A count on the real axis, or a typed error when the working scalar cannot hold it.
fn count<T: FromPrimitive>(n: usize) -> Result<T, StatsError> {
    T::from_usize(n).ok_or_else(|| {
        StatsError::ConversionFailed(
            "an observation count is not representable in the working scalar",
        )
    })
}

/// The largest `|xᵢ|` in the sample, or zero for an empty one.
fn largest_magnitude<T>(xs: &[T]) -> T
where
    T: RealField,
{
    xs.iter().fold(T::zero(), |m, &x| {
        let a = x.abs();
        if a > m { a } else { m }
    })
}

/// Whether `v` is finite and far enough above the type's floor to carry its full precision.
///
/// A result that lands among the subnormals keeps only a few of its bits. `v · ε` is zero there and
/// positive above it.
pub(crate) fn is_resolved<T>(v: T) -> bool
where
    T: RealField,
{
    v.is_finite() && v * T::epsilon() > T::zero()
}

/// The point deviations are taken from, as the rounded mean and the remainder its rounding left.
///
/// A mean is correct to its last place, and at a large offset that place is as coarse as the
/// spacing of the data. The mean of `[1e16, 1e16 + 2]` rounds to `1e16`, and the squares about it
/// sum to 4 where the answer is 2. The mean of the deviations is that remainder, and it is small
/// enough to be represented. This is the corrected two-pass algorithm of T. F. Chan, G. H. Golub and
/// R. J. LeVeque, *Algorithms for Computing the Sample Variance*, The American Statistician 37(3),
/// 1983.
///
/// The remainder is zero where the deviations leave the type, because it is negligible there.
pub(crate) fn centre<T>(xs: &[T]) -> Result<(T, T), StatsError>
where
    T: RealField + FromPrimitive,
{
    let m = mean(xs)?;
    let remainder = pairwise_sum(xs, |x| x - m) / count::<T>(xs.len())?;
    Ok((m, finite_or_zero(remainder)))
}

/// `v`, or zero where it is not finite.
pub(crate) fn finite_or_zero<T>(v: T) -> T
where
    T: RealField,
{
    if v.is_finite() { v } else { T::zero() }
}

/// The deviations from `centre` divided by the largest of them, with what they were divided by.
///
/// Returns `(u, factor, scale)` with `xᵢ − centre = uᵢ · factor · scale` and every `uᵢ` in
/// `[−1, 1]`. `factor` is one unless a deviation itself leaves the type, which needs observations
/// at both ends of it; it is then two, and the deviations are formed from halves. The remainder is
/// zero in that case, so it needs no halving.
///
/// The sample must be finite. A sample with no deviation at all comes back as zeros.
pub(crate) fn scaled_deviations<T>(xs: &[T], (mean, remainder): (T, T)) -> (Vec<T>, T, T)
where
    T: RealField,
{
    let one = T::one();
    let form = |factor: T| -> Vec<T> {
        xs.iter()
            .map(|&x| x / factor - mean / factor - remainder)
            .collect()
    };
    let direct = form(one);
    let (deviations, factor) = if direct.iter().all(|d| d.is_finite()) {
        (direct, one)
    } else {
        (form(one + one), one + one)
    };
    let scale = largest_magnitude(&deviations);
    if scale <= T::zero() {
        return (deviations, factor, scale);
    }
    let scaled = deviations.into_iter().map(|d| d / scale).collect();
    (scaled, factor, scale)
}

/// `Σ uᵢ·vᵢ` over two samples of the same length.
pub(crate) fn sum_of_products<T>(u: &[T], v: &[T]) -> T
where
    T: RealField,
{
    let mut sum = PairwiseSum::new();
    for (&a, &b) in u.iter().zip(v.iter()) {
        sum.push(a * b);
    }
    sum.total()
}

/// `Σ(xᵢ − centre)² / denominator`, formed so that a representable answer comes back as one.
///
/// The unscaled deviations first, because dividing before squaring costs precision where it is not
/// needed. A single `d²` can leave the type while the quotient stays well inside it — one deviation
/// of `1e20` among a hundred observations overflows `BFloat16`'s `3.4e38` when squared, and
/// `Σd²/(n − 1)` is then about `1e38`, which the type holds — so where the sum saturates the
/// deviations are divided by the largest of them before squaring. The scaled sum lies in `[1, n]`,
/// and the multiplications back are ordered so the quotient is applied first:
/// `(r/denominator · s) · s` stays inside the type whenever the answer does.
fn dispersion<T>(xs: &[T], centre: (T, T), denominator: T) -> T
where
    T: RealField,
{
    let (mean, remainder) = centre;
    let ss = pairwise_sum(xs, |x| {
        let d = x - mean - remainder;
        d * d
    });
    if ss.is_finite() || xs.iter().any(|x| !x.is_finite()) {
        return ss / denominator;
    }

    // The factor is left out: where it is two, a deviation exceeds the maximum and the product
    // below is infinite without it.
    let (u, _, scale) = scaled_deviations(xs, centre);
    let q = sum_of_products(&u, &u) / denominator;
    q * scale * scale
}

/// The square root of `v`, the dispersion of `xs` about its centre, including where `v` itself has
/// left the type and its root has not.
fn root<T>(v: T, xs: &[T], denominator: T) -> Result<T, StatsError>
where
    T: RealField + FromPrimitive,
{
    if is_resolved(v) {
        return Ok(v.sqrt());
    }
    let (u, factor, scale) = scaled_deviations(xs, centre(xs)?);
    let q = sum_of_products(&u, &u) / denominator;
    Ok(q.sqrt() * factor * scale)
}

/// The sample variance, with Bessel's correction: `Σ(xᵢ − x̄)² / (n − 1)`.
///
/// Refuses a sample of fewer than two observations. With one, the divisor is zero and there is no
/// dispersion to estimate.
pub fn variance<T>(xs: &[T]) -> Result<T, StatsError>
where
    T: RealField + FromPrimitive,
{
    if xs.is_empty() {
        return Err(StatsError::EmptyInput(
            "the variance of no observations is undefined",
        ));
    }
    if xs.len() < 2 {
        return Err(StatsError::InsufficientSamples(
            "the corrected variance needs two observations: with one the divisor n − 1 is zero",
        ));
    }

    // Two passes, deliberately. Forming the mean first and then the deviations keeps `Σxᵢ²` out of
    // the computation, so a sample whose squares overflow the type still has a variance, and a
    // small dispersion around a large mean survives the cancellation that a one-pass
    // `Σxᵢ² − nx̄²` would lose it to.
    let c = centre(xs)?;
    Ok(dispersion(xs, c, count::<T>(xs.len() - 1)?))
}

/// The sample standard deviation: the square root of [`variance`].
///
/// The variance is the square of this quantity, so it leaves the type at magnitudes the standard
/// deviation itself survives. There the root is taken before the scale is multiplied back.
pub fn std_dev<T>(xs: &[T]) -> Result<T, StatsError>
where
    T: RealField + FromPrimitive,
{
    let v = variance(xs)?;
    root(v, xs, count::<T>(xs.len() - 1)?)
}

/// The population variance: `Σ(xᵢ − x̄)² / n`.
///
/// The uncorrected form, dividing by `n` rather than `n − 1`. It is the variance *of the sample
/// itself*, treated as the whole population, rather than an estimate of the variance of a
/// population the sample was drawn from.
///
/// # When this is the one you want
///
/// Standardising features to zero mean and unit scale: the divisor cancels out of the
/// standardisation, and the population form is the convention every library uses there. Also any
/// case where the data *is* the population — every measurement in a run, rather than a draw from
/// something larger.
///
/// Unlike [`variance`], a single observation is not refused: a population of one has zero spread,
/// which is a fact about it rather than a missing estimate. Only the empty sample is refused,
/// because there is nothing to take the variance of.
pub fn population_variance<T>(xs: &[T]) -> Result<T, StatsError>
where
    T: RealField + FromPrimitive,
{
    if xs.is_empty() {
        return Err(StatsError::EmptyInput(
            "the variance of no observations is undefined",
        ));
    }
    // Two passes, for the reason `variance` takes two: forming the mean first keeps `Σxᵢ²` out of
    // the computation, so a small spread around a large mean survives.
    let c = centre(xs)?;
    Ok(dispersion(xs, c, count::<T>(xs.len())?))
}

/// The population standard deviation: the square root of [`population_variance`], with the same
/// reach as [`std_dev`].
pub fn population_std_dev<T>(xs: &[T]) -> Result<T, StatsError>
where
    T: RealField + FromPrimitive,
{
    let v = population_variance(xs)?;
    root(v, xs, count::<T>(xs.len())?)
}
