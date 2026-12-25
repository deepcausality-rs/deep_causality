/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use deep_causality_algebra::RealField;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::CausalTensor;

/// Focal Length ($f$).
/// Unit: Meters. Constraint: finite (can be negative for diverging lens).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct FocalLength<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for FocalLength<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> FocalLength<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "FocalLength must be finite".into(),
            ));
        }
        Ok(Self(val))
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<FocalLength<R>> for f64 {
    fn from(val: FocalLength<R>) -> Self {
        val.0.into()
    }
}

/// Optical Power ($D = 1/f$).
/// Unit: Diopters ($m^{-1}$). Constraint: finite.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct OpticalPower<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for OpticalPower<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> OpticalPower<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "OpticalPower must be finite".into(),
            ));
        }
        Ok(Self(val))
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<OpticalPower<R>> for f64 {
    fn from(val: OpticalPower<R>) -> Self {
        val.0.into()
    }
}

/// Wavelength ($\lambda$).
/// Unit: Meters. Constraint: > 0.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Wavelength<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for Wavelength<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> Wavelength<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN, infinite, zero or negative.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Wavelength must be finite".into(),
            ));
        }
        if val <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Wavelength must be positive".into(),
            ));
        }
        Ok(Self(val))
    }
    /// Creates a new `Wavelength` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: R) -> Self {
        Self(val)
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<Wavelength<R>> for f64 {
    fn from(val: Wavelength<R>) -> Self {
        val.0.into()
    }
}

/// Numerical Aperture ($NA = n \sin \theta$).
/// Unit: Dimensionless. Constraint: > 0.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct NumericalAperture<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for NumericalAperture<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> NumericalAperture<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN, infinite, zero or negative.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Numerical Aperture must be finite".into(),
            ));
        }
        if val <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Numerical Aperture must be positive".into(),
            ));
        }
        Ok(Self(val))
    }
    /// Creates a new `NumericalAperture` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: R) -> Self {
        Self(val)
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<NumericalAperture<R>> for f64 {
    fn from(val: NumericalAperture<R>) -> Self {
        val.0.into()
    }
}

/// Beam Waist ($w_0$). Minimum radius of Gaussian beam.
/// Unit: Meters. Constraint: > 0.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct BeamWaist<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for BeamWaist<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> BeamWaist<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN, infinite, zero or negative.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Beam Waist must be finite".into(),
            ));
        }
        if val <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Beam Waist must be positive".into(),
            ));
        }
        Ok(Self(val))
    }
    /// Creates a new `BeamWaist` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: R) -> Self {
        Self(val)
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<BeamWaist<R>> for f64 {
    fn from(val: BeamWaist<R>) -> Self {
        val.0.into()
    }
}

/// Ray Height ($y$). Distance from optical axis.
/// Unit: Meters.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct RayHeight<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for RayHeight<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> RayHeight<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "RayHeight must be finite".into(),
            ));
        }
        Ok(Self(val))
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<RayHeight<R>> for f64 {
    fn from(val: RayHeight<R>) -> Self {
        val.0.into()
    }
}

/// Ray Angle ($\theta$). Angle relative to optical axis.
/// Unit: Radians.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct RayAngle<R: deep_causality_algebra::RealField>(R);

impl<R: deep_causality_algebra::RealField> Default for RayAngle<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: deep_causality_algebra::RealField> RayAngle<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN or infinite.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "RayAngle must be finite".into(),
            ));
        }
        Ok(Self(val))
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: deep_causality_algebra::RealField + Into<f64>> From<RayAngle<R>> for f64 {
    fn from(val: RayAngle<R>) -> Self {
        val.0.into()
    }
}

/// ABCD Matrix. $2 \times 2$ Ray Transfer Matrix.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AbcdMatrix<R: deep_causality_algebra::RealField>(CausalTensor<R>);

impl<R: deep_causality_algebra::RealField> AbcdMatrix<R> {
    pub fn new(tensor: CausalTensor<R>) -> Self {
        Self(tensor)
    }
    pub fn inner(&self) -> &CausalTensor<R> {
        &self.0
    }
}

/// Jones Vector. Polarized Electric Field. Rank 1, Dim 2 Complex Tensor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JonesVector<R: deep_causality_algebra::RealField>(CausalTensor<Complex<R>>);

impl<R: deep_causality_algebra::RealField> JonesVector<R> {
    pub fn new(tensor: CausalTensor<Complex<R>>) -> Self {
        Self(tensor)
    }
    pub fn inner(&self) -> &CausalTensor<Complex<R>> {
        &self.0
    }
}

/// Stokes Vector. Intensity vector $(S_0, S_1, S_2, S_3)$. Rank 1, Dim 4 Tensor.
/// Constraint: finite and $S_0^2 \ge S_1^2 + S_2^2 + S_3^2$.
///
/// # References
/// * van de Hulst, H. C., "Light Scattering by Small Particles," Dover (1981), p. 42.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StokesVector<R: deep_causality_algebra::RealField>(CausalTensor<R>);

impl<R: deep_causality_algebra::RealField> StokesVector<R> {
    /// Creates a new `StokesVector`.
    ///
    /// A fully polarized state sits on the boundary of the constraint, where rounding of the
    /// components can put $S_1^2 + S_2^2 + S_3^2$ just above $S_0^2$. The check therefore accepts
    /// $(S_1^2 + S_2^2 + S_3^2) / S_0^2 \le 1 + 16 \epsilon$, with $\epsilon$ the machine
    /// epsilon of `R`. Components computed in a lower precision and lifted to `R` can miss it.
    ///
    /// # Errors
    /// * `PhysicsError::DimensionMismatch` if the shape is not `[4]`.
    /// * `PhysicsError::PhysicalInvariantBroken` if a component is NaN or infinite, or if the
    ///   polarized part exceeds `|S0|`. A negative `S0` is accepted here;
    ///   [`degree_of_polarization_kernel`](crate::degree_of_polarization_kernel) refuses it.
    pub fn new(tensor: CausalTensor<R>) -> Result<Self, PhysicsError> {
        if tensor.shape() != [4] {
            return Err(PhysicsError::DimensionMismatch(
                "StokesVector must be a 4-element tensor".into(),
            ));
        }
        let s = tensor.data();
        if s.iter().any(|v| !v.is_finite()) {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "StokesVector components must be finite".into(),
            ));
        }
        let zero = R::zero();
        let s0 = s[0];
        let exceeds_intensity = if s0 == zero {
            s[1..].iter().any(|v| *v != zero)
        } else {
            let one = R::one();
            let two = one + one;
            let sixteen = two * two * two * two;
            let polarized = s[1..].iter().fold(zero, |sum, v| {
                let fraction = *v / s0;
                sum + fraction * fraction
            });
            polarized > one + sixteen * R::epsilon()
        };
        if exceeds_intensity {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "StokesVector invariant violated: S0^2 < S1^2 + S2^2 + S3^2".into(),
            ));
        }

        Ok(Self(tensor))
    }

    pub fn inner(&self) -> &CausalTensor<R> {
        &self.0
    }
}

/// Complex Beam Parameter ($q(z) = z + i z_R$).
/// Constraint: finite, $\text{Im}(q) > 0$.
///
/// # References
/// * Yariv, A., "Quantum Electronics," 3rd ed., Wiley (1989).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ComplexBeamParameter<R: deep_causality_algebra::RealField>(Complex<R>);

impl<R: deep_causality_algebra::RealField> ComplexBeamParameter<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if a part of `val` is NaN or infinite, or
    /// if the imaginary part is zero or negative.
    pub fn new(val: Complex<R>) -> Result<Self, PhysicsError> {
        if !val.re.is_finite() || !val.im.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "ComplexBeamParameter must be finite".into(),
            ));
        }
        if val.im <= R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Imaginary part of q (Rayleigh range) must be positive".into(),
            ));
        }
        Ok(Self(val))
    }
    /// Creates a new `ComplexBeamParameter` without validation.
    /// Use only if the value meets the conditions that `new` checks.
    pub fn new_unchecked(val: Complex<R>) -> Self {
        Self(val)
    }
    pub fn value(&self) -> Complex<R> {
        self.0
    }
}

/// Index of refraction for a medium (ratio of c to phase velocity in the medium).
/// Typically > 1; negative values are physically possible in metamaterials but
/// zero is rejected to prevent division errors in downstream calculations.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct IndexOfRefraction<R: RealField>(R);

impl<R: RealField> Default for IndexOfRefraction<R> {
    fn default() -> Self {
        Self(R::zero())
    }
}

impl<R: RealField> IndexOfRefraction<R> {
    /// # Errors
    /// Returns `PhysicsError::PhysicalInvariantBroken` if `val` is
    /// NaN, infinite or zero.
    pub fn new(val: R) -> Result<Self, PhysicsError> {
        if !val.is_finite() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Index of Refraction must be finite".into(),
            ));
        }
        if val == R::zero() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "Index of Refraction cannot be zero".into(),
            ));
        }
        Ok(Self(val))
    }
    pub fn value(&self) -> R {
        self.0
    }
}

impl<R: RealField + Into<f64>> From<IndexOfRefraction<R>> for f64 {
    fn from(val: IndexOfRefraction<R>) -> Self {
        val.0.into()
    }
}
