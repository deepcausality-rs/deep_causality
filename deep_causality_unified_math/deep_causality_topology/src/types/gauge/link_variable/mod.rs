/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Link variable type for lattice gauge theory.
//!
//! A link variable U_μ(x) ∈ G is an element of the gauge group assigned
//! to the edge connecting lattice site x to x + μ̂.
//!

use crate::types::gauge::link_variable::random::RandomField;
use crate::{GaugeGroup, LinkVariableError};
use deep_causality_algebra::{ComplexField, DivisionAlgebra, Field, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive};
use std::marker::PhantomData;

mod display;
mod getters;
pub(crate) mod ops;
mod part_eq;
pub(crate) mod random;

/// A link variable U_μ(n) ∈ G on a lattice edge.
///
/// For SU(N), this is an N×N unitary matrix with det = 1.
/// The matrix is stored row-major in a flat `Vec` of `N * N` elements.
///
/// # Type Parameters
///
/// * `G` - The gauge group (U1, SU2, SU3, etc.)
/// * `M` - Matrix element type (Field + `DivisionAlgebra<R>`)
/// * `R` - Scalar type (RealField)
///
/// # Mathematical Properties
///
/// - **Unitarity:** U U† = 1
/// - **Orientation:** U_{-μ}(n + μ̂) = U_μ(n)†
/// - **Continuum limit:** U_μ(x) ≈ exp(ia A_μ(x))
#[derive(Debug, Clone)]
pub struct LinkVariable<G: GaugeGroup, M, R> {
    /// Matrix elements of the group element:
    /// row-major `N x N` matrix elements, `N = G::matrix_dim()`.
    ///
    /// The gauge group fixes the extent, so the shape is not carried alongside the elements.
    data: Vec<M>,
    _gauge: PhantomData<G>,
    _scalar: PhantomData<R>,
}

impl<G: GaugeGroup, M: Field + Copy + Default + PartialOrd, R: RealField> LinkVariable<G, M, R> {
    /// Create the identity link (unit element of G).
    ///
    /// Returns the N×N identity matrix for SU(N).
    ///
    /// # Returns
    ///
    /// Identity link variable.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::InvalidDimension` if `G::matrix_dim()` is zero.
    pub fn try_identity() -> Result<Self, LinkVariableError>
    where
        M: Field,
    {
        let n = G::matrix_dim();
        if n == 0 {
            return Err(LinkVariableError::InvalidDimension(n));
        }

        let mut data = vec![M::zero(); n * n];
        // Set diagonal to 1
        for i in 0..n {
            data[i * n + i] = M::one();
        }

        Ok(Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        })
    }

    /// Create the identity link (unit element of G).
    ///
    /// Convenience method that panics on failure. Use `try_identity()` for
    /// fallible construction.
    ///
    /// # Panics
    ///
    /// Panics if `G::matrix_dim()` is zero.
    pub fn identity() -> Self
    where
        M: Field,
    {
        Self::try_identity()
            .unwrap_or_else(|e| panic!("Identity matrix creation failed for {}: {}", G::name(), e))
    }

    /// Create from raw matrix data with validation.
    ///
    /// # Arguments
    ///
    /// * `data` - Row-major `N x N` elements, `N = G::matrix_dim()`
    ///
    /// # Returns
    ///
    /// The wrapped link variable.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::ShapeMismatch` if `data.len() != N * N`; `got` carries the
    /// length.
    pub fn try_from_matrix(data: Vec<M>) -> Result<Self, LinkVariableError> {
        let n = G::matrix_dim();
        let expected = vec![n, n];

        if data.len() != n * n {
            return Err(LinkVariableError::ShapeMismatch {
                expected,
                got: vec![data.len()],
            });
        }

        Ok(Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        })
    }

    /// Create from raw matrix data without validation.
    ///
    /// `data` must hold the `N * N` row-major elements, `N = G::matrix_dim()`. Debug builds
    /// assert the length; release builds do not check it, and a link of the wrong length panics
    /// on out-of-bounds indexing in the matrix operations.
    pub fn from_matrix_unchecked(data: Vec<M>) -> Self {
        debug_assert_eq!(
            data.len(),
            G::matrix_dim() * G::matrix_dim(),
            "LinkVariable data length must be N * N"
        );
        Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        }
    }

    /// Create a zero matrix.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::InvalidDimension` if `G::matrix_dim()` is zero.
    pub fn try_zero() -> Result<Self, LinkVariableError>
    where
        M: Field,
    {
        let n = G::matrix_dim();
        if n == 0 {
            return Err(LinkVariableError::InvalidDimension(n));
        }

        let data = vec![M::zero(); n * n];
        Ok(Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        })
    }

    /// Create a random link variable for Monte Carlo initialization.
    ///
    /// Generates a random element of a unitary gauge group suitable for "hot start" Monte Carlo
    /// simulations, where configurations begin far from equilibrium.
    ///
    /// # Mathematics
    ///
    /// Generates a random group element by:
    /// 1. Creating a random N×N matrix M whose entries have real and imaginary parts
    ///    uniform in [-0.5, 0.5)
    /// 2. Projecting to the gauge group via `project_sun()` (polar decomposition)
    ///
    /// The resulting matrix satisfies:
    /// - **Unitarity:** U U† = 𝟙
    /// - **Special:** det = 1 in every SU(n) block
    /// - **Block structure:** zero outside the blocks of [`GaugeGroup::block_dims`]
    ///
    /// # Physics
    ///
    /// Random link variables represent a "hot start" configuration for
    /// lattice gauge theory simulations. The configuration is far from
    /// the classical vacuum and requires thermalization before measurements.
    ///
    /// # Arguments
    ///
    /// * `rng` - Random number generator implementing `deep_causality_stats::Rng`
    ///
    /// # Returns
    ///
    /// A random element of the gauge group.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::InvalidDimension` if `G::matrix_dim()` is zero, and otherwise
    /// any error of [`project_sun`](Self::project_sun).
    ///
    /// # Example
    ///
    /// ```ignore
    /// use deep_causality_topology::{LinkVariable, SU2};
    /// use deep_causality_stats::rng;
    ///
    /// let mut rng = rng();
    /// let link: LinkVariable<SU2, f64> = LinkVariable::try_random(&mut rng)?;
    /// ```
    pub fn try_random<RngType>(rng: &mut RngType) -> Result<Self, LinkVariableError>
    where
        RngType: deep_causality_stats::Rng,
        M: RandomField + DivisionAlgebra<R> + Field + ComplexField<R> + std::fmt::Debug,
        R: RealField + FromPrimitive + ToPrimitive,
    {
        let n = G::matrix_dim();
        if n == 0 {
            return Err(LinkVariableError::InvalidDimension(n));
        }

        // Generate random matrix with entries in [-0.5, 0.5] via RandomField
        let mut data = Vec::with_capacity(n * n);
        for _ in 0..(n * n) {
            let val = M::generate_uniform(rng);
            data.push(val);
        }

        let tensor = data;

        let random_matrix = Self {
            data: tensor,
            _gauge: PhantomData,
            _scalar: PhantomData,
        };

        // Project to the gauge group: unitary blocks, det = 1 in the SU(n) ones
        random_matrix.project_sun()
    }

    /// Create a link variable from a U(1) phase angle.
    ///
    /// The phase goes into the first U(1) factor of the group, a block of size one in
    /// [`GaugeGroup::block_dims`], and every other factor stays the identity. A group without a
    /// U(1) factor carries it in a one-parameter subgroup of its first SU(n) factor.
    ///
    /// # Mathematics
    ///
    /// For a phase φ:
    /// - **U(1)**: exp(iφ)
    /// - **SU(2)×U(1)**: diag(1, 1, exp(iφ))
    /// - **SU(3)×SU(2)×U(1)**: diag(1, 1, 1, 1, 1, exp(iφ))
    /// - **SU(2)**: exp(iφσ₃/2) = diag(exp(iφ/2), exp(-iφ/2)), with det = 1
    /// - **SU(n), n >= 3**: diag(exp(iφ), exp(-iφ/(n-1)), ...), with det = 1
    ///
    /// # Physics Application
    ///
    /// In chrono-gauge theory, the phase encodes gravitational time dilation:
    /// - φ ∝ (1 - dτ/dt) where dτ/dt is the clock drift rate
    /// - The Polyakov loop then measures ∏_t exp(iφ_t) ≈ exp(-GM/rc²)
    ///
    /// # Arguments
    ///
    /// * `phase` - The phase angle in radians
    ///
    /// # Returns
    ///
    /// A link variable encoding the phase rotation.
    ///
    /// # Errors
    ///
    /// Returns `LinkVariableError::InvalidDimension` if `G::matrix_dim()` is zero, or
    /// `LinkVariableError::NumericalError` if [`GaugeGroup::IS_UNITARY`] is false or if `N - 1`
    /// does not convert to `R` for an SU(N) factor with `N >= 3`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use deep_causality_topology::{LinkVariable, SU2_U1};
    /// use deep_causality_num_complex::Complex;
    ///
    /// let phase = 0.001;  // Small phase for weak gravitational field
    /// let link: LinkVariable<SU2_U1, Complex<f64>, f64> =
    ///     LinkVariable::try_from_phase(phase)?;
    /// ```
    pub fn try_from_phase(phase: R) -> Result<Self, LinkVariableError>
    where
        M: ComplexField<R> + Field,
        R: RealField + FromPrimitive,
    {
        let n = G::matrix_dim();
        if n == 0 {
            return Err(LinkVariableError::InvalidDimension(n));
        }
        ops::require_unitary::<G>()?;

        let (start, size) = ops::blocks::<G>()
            .find(|&(_, size)| size == 1)
            .or_else(|| ops::blocks::<G>().next())
            .ok_or(LinkVariableError::InvalidDimension(n))?;

        let mut data = vec![M::zero(); n * n];
        for i in 0..n {
            data[i * n + i] = M::one();
        }

        let mut set_phase = |i: usize, angle: R| {
            data[(start + i) * n + start + i] = M::from_polar(R::one(), angle);
        };
        match size {
            1 => set_phase(0, phase),
            2 => {
                let half_phase = phase / (R::one() + R::one());
                set_phase(0, half_phase);
                set_phase(1, -half_phase);
            }
            _ => {
                let others = R::from_usize(size - 1).ok_or_else(|| {
                    LinkVariableError::NumericalError(format!(
                        "Cannot represent dimension {} as underlying real type",
                        size - 1
                    ))
                })?;
                set_phase(0, phase);
                for i in 1..size {
                    set_phase(i, -phase / others);
                }
            }
        }

        Ok(Self {
            data,
            _gauge: PhantomData,
            _scalar: PhantomData,
        })
    }

    /// Create a link variable from a U(1) phase angle (convenience method).
    ///
    /// See [`try_from_phase`](Self::try_from_phase) for details.
    ///
    /// # Panics
    ///
    /// Panics where [`try_from_phase`](Self::try_from_phase) returns an error.
    pub fn from_phase(phase: R) -> Self
    where
        M: ComplexField<R> + Field,
        R: RealField + FromPrimitive,
    {
        Self::try_from_phase(phase)
            .unwrap_or_else(|e| panic!("Phase link creation failed for {}: {}", G::name(), e))
    }
}
