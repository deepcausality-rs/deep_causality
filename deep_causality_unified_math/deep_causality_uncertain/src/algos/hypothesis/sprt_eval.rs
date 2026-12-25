/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::utils::ratio::lift_count;
use crate::{LeafOrdinals, SampleSession, UncertainBool, UncertainError};
use alloc::string::ToString;
use deep_causality_rand::RandScalar;

/// Implements the Sequential Probability Ratio Test (SPRT) to evaluate a hypothesis
/// about an uncertain boolean value.
///
/// H0: P(true) <= threshold - epsilon
/// H1: P(true) > threshold + epsilon
///
/// Returns `true` if H1 is accepted, `false` if H0 is accepted.
///
/// # The scalar
///
/// Every quantity below is `R`: the threshold, the confidence, the indifference region, the two
/// hypothesis probabilities, the log-likelihood ratio and the boundaries it is compared against.
/// A probability is dimensionless and the caller states it in their own scalar, so evaluating the
/// test anywhere else would mean narrowing the caller's input and widening the answer back — a
/// round trip that changes the decision at the margins and buys nothing.
///
/// A narrow scalar makes the test coarser rather than wrong: the boundaries are further apart in
/// units of the scalar's resolution, so the decision is reached on the same evidence and reported
/// to the precision the caller asked for.
///
/// # Parameters
/// - `uncertain_bool`: The `UncertainBool<R>` value to test.
/// - `threshold`: The probability threshold to test against (e.g. `0.5` for "more likely than not").
/// - `confidence`: The desired confidence level, above `0.5` and at most `1` (e.g. `0.95`).
/// - `epsilon`: The indifference region, not negative. Samples within `threshold ± epsilon` are inconclusive.
/// - `max_samples`: The maximum number of samples to draw before making a fallback decision.
/// - `initial_sample_index`: The session index the first draw is taken at.
///
/// # Errors
/// [`UncertainError::ConfidenceError`] for a confidence outside `(0.5, 1]` or NaN. At `0.5` the two
/// boundaries meet and below it they swap, so the test would accept the hypothesis the evidence
/// speaks against. The same error for a threshold that is NaN, and for an epsilon that is NaN or
/// negative: a negative one swaps the two hypotheses.
pub fn evaluate_hypothesis<R: RandScalar>(
    uncertain_bool: &UncertainBool<R>,
    session: &SampleSession,
    threshold: R,
    confidence: R,
    epsilon: R,
    max_samples: usize,
    initial_sample_index: u64,
) -> Result<bool, UncertainError> {
    let one = R::one();
    let zero = R::zero();

    if !(confidence > crate::ratio::<R>(1, 2)? && confidence <= one) {
        return Err(UncertainError::ConfidenceError(
            "the confidence level must be above 0.5 and at most 1".to_string(),
        ));
    }

    if threshold.is_nan() || epsilon.is_nan() || epsilon < zero {
        return Err(UncertainError::ConfidenceError(
            "the threshold must be a number and epsilon a non-negative number".to_string(),
        ));
    }

    // Set alpha and beta for the test
    let alpha_error = one - confidence; // Type I error (false positive rate)
    let beta_error = alpha_error; // Type II error (false negative rate), often set equal to alpha

    // Calculate SPRT boundaries. Avoid log(0) by clamping probabilities.
    let a_boundary = (beta_error / (one - alpha_error)).ln();
    let b_boundary = ((one - beta_error) / alpha_error).ln();

    // Set indifference region (p0 and p1)
    let p0 = clamp(threshold - epsilon, zero, one); // Null hypothesis probability
    let p1 = clamp(threshold + epsilon, zero, one); // Alternative hypothesis probability

    // Assigned once: the graph does not change while the test runs, and the loop draws up to
    // `max_samples` times.
    let ordinals = LeafOrdinals::for_bool(uncertain_bool);

    let mut successes = 0usize;
    let mut samples_drawn = 0usize;

    // Batch sampling (as per paper, but simplified for now)
    let batch_size = 10;

    while samples_drawn < max_samples {
        let current_batch_size = (batch_size).min(max_samples - samples_drawn);
        for _ in 0..current_batch_size {
            let sample_result = uncertain_bool.sample_at_with(
                session,
                initial_sample_index.wrapping_add(samples_drawn as u64),
                &ordinals,
            )?;
            if sample_result {
                successes += 1;
            }
            samples_drawn += 1;
        }

        // A band reaching 1 makes H1 "always true", which one `false` refutes; a band reaching 0
        // makes H0 "never true", which one `true` refutes. The log-likelihood terms of those
        // outcomes are infinite, so they decide the test outright.
        if p1 >= one && successes < samples_drawn {
            return Ok(false);
        }
        if p0 <= zero && successes > 0 {
            return Ok(true);
        }

        // Log-likelihood ratio (LLR). An outcome that did not occur contributes nothing, and one
        // that did has a non-zero probability under both hypotheses here, because the two checks
        // above have decided every other case. Each logarithm taken is therefore finite.
        let mut llr = zero;
        if successes > 0 {
            llr += lift_count::<R>(successes)? * (p1 / p0).ln();
        }
        if successes < samples_drawn {
            llr += lift_count::<R>(samples_drawn - successes)? * ((one - p1) / (one - p0)).ln();
        }

        if llr <= a_boundary {
            // Accept H0: P(true) <= threshold
            return Ok(false);
        } else if llr >= b_boundary {
            // Accept H1: P(true) > threshold
            return Ok(true);
        }
    }

    // Fallback decision if max_samples reached without clear conclusion
    let final_p = crate::ratio::<R>(successes, samples_drawn)?;
    Ok(final_p > threshold)
}

/// `value` held within `[low, high]`.
///
/// Written out rather than taken from the scalar, because `RandScalar` exposes the order but no
/// `clamp`, and a scalar added tomorrow would have to supply one. Comparison is all this needs.
fn clamp<R: RandScalar>(value: R, low: R, high: R) -> R {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}
