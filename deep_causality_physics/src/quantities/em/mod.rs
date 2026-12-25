/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use alloc::vec;
use deep_causality_algebra::RealField;
use deep_causality_core::CausalityError;
use deep_causality_multivector::{CausalMultiVector, Metric};

/// Electric Potential (Volts or J/C).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct ElectricPotential<R: RealField>(R);

impl<R: RealField> Default for ElectricPotential<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: RealField> ElectricPotential<R> {
    /// # Errors
    /// Returns a `CausalityError` with the text of `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, CausalityError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "ElectricPotential must be finite".into(),
            )
            .into());
        }
        Ok(Self(val))
    }
    /// Creates a new `ElectricPotential` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: R) -> Self {
        Self(val)
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: RealField + Into<f64>> From<ElectricPotential<R>> for f64 {
    fn from(val: ElectricPotential<R>) -> Self {
        val.0.into()
    }
}

/// Magnetic Flux (Webers).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct MagneticFlux<R: RealField>(R);

impl<R: RealField> Default for MagneticFlux<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: RealField> MagneticFlux<R> {
    /// # Errors
    /// Returns a `CausalityError` with the text of `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, CausalityError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "MagneticFlux must be finite".into(),
            )
            .into());
        }
        Ok(Self(val))
    }
    /// Creates a new `MagneticFlux` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: R) -> Self {
        Self(val)
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: RealField + Into<f64>> From<MagneticFlux<R>> for f64 {
    fn from(val: MagneticFlux<R>) -> Self {
        val.0.into()
    }
}

/// Wrapper for CausalMultiVector representing a physical field (E, B, etc.).
/// Implements Default to return a zero vector.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalField<R: RealField>(pub CausalMultiVector<R>);

impl<R: RealField> Default for PhysicalField<R> {
    fn default() -> Self {
        // Default to a zero vector in 3D Euclidean space.
        // Size of 3D Euclidean multivector is 2^3 = 8.
        Self(CausalMultiVector::new(vec![R::zero(); 8], Metric::Euclidean(3)).unwrap())
    }
}

impl<R: RealField> PhysicalField<R> {
    pub fn new(val: CausalMultiVector<R>) -> Self {
        Self(val)
    }
    pub fn inner(&self) -> &CausalMultiVector<R> {
        &self.0
    }
    pub fn into_inner(self) -> CausalMultiVector<R> {
        self.0
    }
}
