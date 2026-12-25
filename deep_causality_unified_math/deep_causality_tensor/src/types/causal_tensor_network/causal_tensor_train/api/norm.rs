/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The two contractions behind the Frobenius norm of a tensor train.
//!
//! Both carry the Gram matrix of the bond vectors from site to site. The entries of a Gram matrix
//! are squares, so they leave the exponent range at half the exponent of the entries of the train.
//! [`plain_square`] detects that; [`scaled_norm`] avoids it with one exponent per bond vector.

use super::{Re, contract_site, dims};
use crate::traits::tensor_train::TensorTrain;
use crate::types::causal_tensor_network::causal_tensor_train::CausalTensorTrain;
use crate::{CausalTensor, CausalTensorError};
use alloc::vec;
use alloc::vec::Vec;
use deep_causality_algebra::{ConjugateScalar, Real, Scalar};
use deep_causality_num::Zero;

/// `⟨x|x⟩` contracted as it stands, or `None` where that square is not accurate.
///
/// The diagonal of the carry holds the squared norms of the bond vectors. The square is accurate if
/// each of them is far enough above the smallest positive value for the terms that underflow to be
/// below its rounding. A square of `ε²` or less is also refused: it is zero, or it can be the
/// residue of a cancellation.
pub(super) fn plain_square<T: ConjugateScalar>(train: &CausalTensorTrain<T>) -> Option<Re<T>> {
    let zero = Re::<T>::zero();
    let eps = Re::<T>::epsilon();
    let mut l = vec![T::one()];
    let (mut m, mut nl) = (Vec::new(), Vec::new());
    for core in train.cores() {
        contract_site(&mut l, core, core, &mut m, &mut nl);
        let bond = dims(core).2;
        let accurate = |square: &T| square.real_part() * eps > zero;
        if !l.iter().step_by(bond + 1).all(accurate) {
            return None;
        }
    }
    let square = l[0].real_part();
    (square.is_finite() && square > eps * eps).then_some(square)
}

/// The norm by a contraction in which every bond vector has its own power-of-two scale.
///
/// The scales are kept as integer exponents, so neither the magnitude of a bond vector nor the ratio
/// of two of them is bounded by the exponent range of the scalar. A scale is a power of two, so the
/// contraction has the same bits as the plain one where that one stays in range.
///
/// A train with an infinite or `NaN` entry has no such scales; see [`non_finite_norm`].
pub(super) fn scaled_norm<T: ConjugateScalar>(
    train: &CausalTensorTrain<T>,
) -> Result<Re<T>, CausalTensorError> {
    let zero = Re::<T>::zero();
    let mut l = vec![T::one()];
    let (mut m, mut nl) = (Vec::new(), Vec::new());
    // Bond vector `b` is `2^e` times the vector whose Gram matrix `l` is. `None` is a zero vector.
    let mut exponents = vec![Some(0i64)];

    // A zero core makes the train zero, whatever the other cores hold.
    if train
        .cores()
        .iter()
        .any(|core| core.as_slice().iter().all(|x| *x == T::zero()))
    {
        return Ok(zero);
    }
    for core in train.cores() {
        let (rl, n, rr) = dims(core);
        let data = core.as_slice();

        // The exponent of the largest entry over the physical index, per pair of bond indices.
        let mut largest = vec![zero; rl * rr];
        for (row, entries) in data.chunks_exact(rr).enumerate() {
            let slots = &mut largest[row / n * rr..][..rr];
            for (slot, x) in slots.iter_mut().zip(entries) {
                let modulus = x.modulus();
                if !modulus.is_finite() {
                    return non_finite_norm(train);
                }
                if modulus > *slot {
                    *slot = modulus;
                }
            }
        }
        let magnitudes: Vec<Option<i64>> = largest.iter().map(|&x| binary_exponent(x)).collect();

        // The scale of a new bond vector is that of its largest term.
        let mut next: Vec<Option<i64>> = vec![None; rr];
        for (row, left) in magnitudes.chunks_exact(rr).zip(&exponents) {
            for (slot, magnitude) in next.iter_mut().zip(row) {
                *slot = (*slot).max(left.zip(*magnitude).map(|(l, m)| l + m));
            }
        }
        let factors: Vec<(T, T)> = (0..rl * rr)
            .map(|k| match (exponents[k / rr], magnitudes[k], next[k % rr]) {
                (Some(left), Some(_), Some(right)) => {
                    let (first, second) = halves(left - right);
                    (T::from_real(first), T::from_real(second))
                }
                _ => (T::zero(), T::zero()),
            })
            .collect();
        let scaled = data
            .chunks_exact(rr)
            .enumerate()
            .flat_map(|(row, entries)| entries.iter().zip(&factors[row / n * rr..]))
            .map(|(&x, &(first, second))| x * first * second)
            .collect();
        let scaled = CausalTensor::new(scaled, vec![rl, n, rr])?;
        contract_site(&mut l, &scaled, &scaled, &mut m, &mut nl);

        // Brings the squared norm of every new bond vector into `[1, 4)`. A vector whose terms
        // cancel, or cancel to a negative rounding residue, is a zero vector.
        for g in 0..rr {
            let Some(square) = binary_exponent(l[g * rr + g].real_part()) else {
                next[g] = None;
                continue;
            };
            let shift = square.div_euclid(2);
            let factor = T::from_real(power_of_two(-shift));
            for h in 0..rr {
                l[g * rr + h] *= factor;
                l[h * rr + g] *= factor;
            }
            next[g] = next[g].map(|e| e + shift);
        }
        exponents = next;
    }
    Ok(exponents[0].map_or(zero, |e| {
        let (first, second) = halves::<Re<T>>(e);
        l[0].real_part().sqrt() * first * second
    }))
}

/// The norm of a train with an infinite or `NaN` entry: the root of the plain square, or the sum of
/// the moduli where underflow removes that entry from the square.
fn non_finite_norm<T: ConjugateScalar>(
    train: &CausalTensorTrain<T>,
) -> Result<Re<T>, CausalTensorError> {
    let zero = Re::<T>::zero();
    let square = train.inner(train)?.real_part();
    if square <= zero {
        let entries = train.cores().iter().flat_map(|core| core.as_slice());
        return Ok(entries.fold(zero, |sum, x| sum + x.modulus()));
    }
    Ok(square.sqrt())
}

/// The `e` with `2^e ≤ x < 2^(e+1)` for a finite positive `x`, and `None` for any other value.
fn binary_exponent<R: Scalar>(x: R) -> Option<i64> {
    if !(x > R::zero() && x.is_finite()) {
        return None;
    }
    let two = R::one() + R::one();
    let half = power_of_two::<R>(-1);
    let (mut x, mut exponent) = (x, 0);
    while x < R::one() {
        x *= two;
        exponent += 1;
    }
    while x >= two {
        x *= half;
        exponent -= 1;
    }
    Some(-exponent)
}

/// Two powers of two whose product is `2^e`, for a product `x · 2^e` that can be in range where
/// `2^e` is not.
fn halves<R: Scalar>(e: i64) -> (R, R) {
    let first = e / 2;
    (power_of_two(first), power_of_two(e - first))
}

/// `2^e` by repeated squaring; zero or infinity outside the exponent range.
fn power_of_two<R: Scalar>(e: i64) -> R {
    let two = R::one() + R::one();
    let mut base = if e < 0 { R::one() / two } else { two };
    let mut rest = e.unsigned_abs();
    let mut power = R::one();
    while rest > 0 {
        if rest % 2 == 1 {
            power *= base;
        }
        rest /= 2;
        if rest > 0 {
            base *= base;
        }
    }
    power
}
