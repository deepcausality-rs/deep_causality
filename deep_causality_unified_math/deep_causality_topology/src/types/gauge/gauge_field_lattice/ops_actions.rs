/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Improved lattice gauge actions.
//!
//! Implements Symanzik-improved actions including Lüscher-Weisz, Iwasaki, and DBW2.
//! These actions reduce discretization errors from $O(a^2)$ to $O(a^4)$ or better.

use super::utils::rectangle_fits;
use crate::traits::cellular_complex::CellularComplex;
use crate::{GaugeGroup, LatticeGaugeField, TopologyError};
use deep_causality_algebra::Field;
use deep_causality_algebra::{ComplexField, DivisionAlgebra, RealField};
use deep_causality_num::{FromPrimitive, ToPrimitive};
use std::fmt::Debug;

/// Coefficients for improved gauge actions.
#[derive(Debug, Clone, Copy)]
pub struct ActionCoeffs<R> {
    /// Plaquette (1×1) coefficient c_0.
    pub c0: R,
    /// Rectangle (1×2) coefficient c_1.
    pub c1: R,
}

impl<R> ActionCoeffs<R>
where
    R: RealField + FromPrimitive,
{
    /// Tree-level Symanzik: c_1 = -1/12.
    ///
    /// # Errors
    ///
    /// Returns error if numerical type conversion fails.
    pub fn try_symanzik() -> Result<Self, TopologyError> {
        Self::try_normalized(-R::one() / Self::try_coefficient(12.0)?)
    }

    /// Iwasaki: c_1 = -0.331.
    ///
    /// # Errors
    ///
    /// Returns error if numerical type conversion fails.
    pub fn try_iwasaki() -> Result<Self, TopologyError> {
        Self::try_normalized(Self::try_coefficient(-0.331)?)
    }

    /// DBW2: c_1 = -1.4088.
    ///
    /// # Errors
    ///
    /// Returns error if numerical type conversion fails.
    pub fn try_dbw2() -> Result<Self, TopologyError> {
        Self::try_normalized(Self::try_coefficient(-1.4088)?)
    }

    /// The coefficients with the given `c1` and `c0 = 1 - 8 c1`, evaluated in `R`.
    fn try_normalized(c1: R) -> Result<Self, TopologyError> {
        let c0 = R::one() - Self::try_coefficient(8.0)? * c1;
        Ok(Self { c0, c1 })
    }

    fn try_coefficient(value: f64) -> Result<R, TopologyError> {
        R::from_f64(value).ok_or_else(|| {
            TopologyError::LatticeGaugeError(format!(
                "Failed to convert the action coefficient {value} to T"
            ))
        })
    }

    /// Custom coefficients.
    pub fn custom(c0: R, c1: R) -> Self {
        Self { c0, c1 }
    }
}

impl<
    G: GaugeGroup,
    const D: usize,
    M: Field + Copy + Default + PartialOrd + Debug + ComplexField<R> + DivisionAlgebra<R>,
    R: RealField + FromPrimitive + ToPrimitive,
    S,
> LatticeGaugeField<G, D, M, R, S>
{
    /// Compute the Symanzik-improved gauge action.
    ///
    /// # Mathematics
    ///
    /// The improved action includes both 1×1 plaquettes and 1×2 rectangles:
    ///
    /// $$S = \beta \left[ c_0 \sum_{plaq} \left(1 - \frac{1}{N}\text{ReTr}U_{plaq}\right)
    ///                  + c_1 \sum_{rect} \left(1 - \frac{1}{N}\text{ReTr}U_{rect}\right) \right]$$
    ///
    /// Normalization: $c_0 + 8c_1 = 1$ ensures correct continuum limit.
    ///
    /// # Physics
    ///
    /// Improved actions suppress lattice artifacts (scaling violations).
    /// - **Symanzik:** Tree-level improvement ($O(a^2)$ removed)
    /// - **Iwasaki:** Renormalization group improved
    /// - **DBW2:** doubly blocked Wilson 2 (better for thermodynamics)
    ///
    /// # Arguments
    ///
    /// * `coeffs` - Action coefficients ($c_0, c_1$)
    ///
    /// # Returns
    ///
    /// The total action value S.
    ///
    /// # Errors
    ///
    /// Returns error if plaquette/rectangle computation fails.
    pub fn try_improved_action(&self, coeffs: &ActionCoeffs<R>) -> Result<R, TopologyError>
    where
        M: deep_causality_algebra::ComplexField<R>,
        R: RealField,
    {
        let n = G::matrix_dim();
        let n_t = R::from_f64(n as f64).ok_or_else(|| {
            TopologyError::LatticeGaugeError("Failed to convert matrix dimension to T".to_string())
        })?;
        let one = R::one();

        let mut plaq_sum = R::zero();
        let mut rect_sum = R::zero();

        // Plaquettes (1×1)
        for (site, mu, nu) in self.plaquettes() {
            plaq_sum += one - self.try_plaquette(&site, mu, nu)?.re_trace() / n_t;
        }

        // Rectangles (1×2), in both orientations of every plane
        for site_cell in self.lattice.cells(0) {
            let site = *site_cell.position();
            for mu in 0..D {
                for nu in (0..D).filter(|nu| *nu != mu) {
                    if rectangle_fits(&self.lattice, &site, (mu, 1), (nu, 2)) {
                        rect_sum += one - self.try_rectangle(&site, mu, nu)?.re_trace() / n_t;
                    }
                }
            }
        }

        // S = β * (c_0 * plaq_sum + c_1 * rect_sum)
        Ok(self.beta * (coeffs.c0 * plaq_sum + coeffs.c1 * rect_sum))
    }
}
