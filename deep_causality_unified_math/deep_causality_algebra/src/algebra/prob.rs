/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
//! `Prob<R>` — a probability in `[0, 1]` over a real scalar `R`: a product `CommutativeMonoid` (the `All` reducer) and
//! an MV-algebra [`Verdict`](crate::Verdict) (`meet = min`, `join = max`, `complement = 1 − p`).

use crate::algebra::operator::Combining;
use crate::{Associative, Commutative, CommutativeMonoid, Monoid, Real, Verdict};

/// A probability in `[0, 1]`. The `Monoid` is the product t-norm (identity `1`), giving the
/// `AggregateLogic::All` reducer `∏ pᵢ`; commutative, not idempotent.
///
/// The scalar `R` defaults to `f64`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prob<R = f64>(pub R);

impl<R: Real> Monoid for Prob<R> {
    #[inline]
    fn empty() -> Self {
        Prob(R::one())
    }
    #[inline]
    fn combine(self, other: Self) -> Self {
        Prob(self.0 * other.0)
    }
}
// `p · q = q · p` — the marker `CommutativeMonoid` requires.
// The bare `Commutative` here promised `a * b == b * a` while meaning
// `x.combine(y) == y.combine(x)`. The claim is now stated on the operation it is
// actually about, above.
// `combine` is associative and commutative; the operator names which operation the
// laws are about, since `combine` is neither `Add` nor `Mul`.
impl<R: Real> Associative<Combining> for Prob<R> {}
impl<R: Real> Commutative<Combining> for Prob<R> {}
impl<R: Real> CommutativeMonoid for Prob<R> {}

// MV-algebra (not Boolean): complement is `1 − p`, meet/join are the [0,1] bounded lattice.
impl<R: Real> Verdict for Prob<R> {
    #[inline]
    fn bottom() -> Self {
        Prob(R::zero())
    }
    #[inline]
    fn top() -> Self {
        Prob(R::one())
    }
    #[inline]
    fn meet(self, other: Self) -> Self {
        if self.0 <= other.0 || other.0.is_nan() {
            self
        } else {
            other
        }
    }
    #[inline]
    fn join(self, other: Self) -> Self {
        if self.0 >= other.0 || other.0.is_nan() {
            self
        } else {
            other
        }
    }
    #[inline]
    fn complement(self) -> Self {
        Prob(R::one() - self.0)
    }
}
