/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use deep_causality_algebra::RealField;

/// Entropy (J/K).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Entropy<R: RealField>(R);

impl<R: RealField> Default for Entropy<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: RealField> Entropy<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Entropy must be finite".into(),
            ));
        }
        Ok(Self(val))
    }
    /// Creates a new `Entropy` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: R) -> Self {
        Self(val)
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: RealField + Into<f64>> From<Entropy<R>> for f64 {
    fn from(val: Entropy<R>) -> Self {
        val.0.into()
    }
}

/// Thermodynamic efficiency (0.0 to 1.0).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Efficiency<R: RealField>(R);

impl<R: RealField> Default for Efficiency<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: RealField> Efficiency<R> {
    /// Creates a new `Efficiency` instance.
    ///
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is NaN or not in
    /// `[0, 1]`.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        let one = R::one();
        if !val.is_finite() || val < R::zero() || val > one {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Efficiency must be between 0 and 1".into(),
            ));
        }
        Ok(Self(val))
    }
}

impl<R: RealField> Efficiency<R> {
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: RealField + Into<f64>> From<Efficiency<R>> for f64 {
    fn from(val: Efficiency<R>) -> Self {
        val.0.into()
    }
}
