/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

// =============================================================================
// Weak Isospin Structure (Matter Field Helper)
// =============================================================================

use crate::kernels::finite::require_finite;
use crate::{PhysicsError, SIN2_THETA_W};

/// Weak isospin representation for a fermion doublet.
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110, 030001
///   (2024), Sec. 10, Eqs. (10.7a) and (10.7b).
#[derive(Debug, Clone, Copy)]
pub struct WeakIsospin {
    pub isospin: f64,
    pub i3: f64,
    pub hypercharge: f64,
}

impl WeakIsospin {
    /// Creates a state of weak isospin `I`, third component `I₃` and electric charge `charge` in units
    /// of e. The hypercharge follows from `Q = I₃ + Y/2`.
    ///
    /// # Errors
    /// * [`PhysicsError::NumericalInstability`] if an argument or the hypercharge is not finite.
    /// * [`PhysicsError::DimensionMismatch`] unless `I` is a non-negative multiple of 1/2 and `I₃` is
    ///   one of `-I, -I + 1, ..., I`.
    pub fn new(isospin: f64, i3: f64, charge: f64) -> Result<Self, PhysicsError> {
        require_finite(
            &[isospin, i3, charge],
            "Weak isospin quantum numbers must be finite",
        )?;
        if isospin < 0.0 {
            return Err(PhysicsError::DimensionMismatch(format!(
                "I = {isospin} must not be negative"
            )));
        }
        if i3.abs() > isospin + 1e-10 {
            return Err(PhysicsError::DimensionMismatch(format!(
                "I₃ = {} must satisfy |I₃| ≤ I = {}",
                i3, isospin
            )));
        }
        let is_integer = |x: f64| (x - x.round()).abs() <= 1e-10;
        if !is_integer(2.0 * isospin) || !is_integer(isospin - i3) {
            return Err(PhysicsError::DimensionMismatch(format!(
                "I = {isospin}, I₃ = {i3} is not a state of an SU(2) multiplet"
            )));
        }
        let hypercharge = 2.0 * (charge - i3);
        require_finite(&[hypercharge], "The weak hypercharge is not finite")?;
        Ok(Self {
            isospin,
            i3,
            hypercharge,
        })
    }

    pub fn lepton_doublet() -> Self {
        Self {
            isospin: 0.5,
            i3: -0.5,
            hypercharge: -1.0,
        }
    }

    pub fn neutrino() -> Self {
        Self {
            isospin: 0.5,
            i3: 0.5,
            hypercharge: -1.0,
        }
    }

    pub fn up_quark() -> Self {
        Self {
            isospin: 0.5,
            i3: 0.5,
            hypercharge: 1.0 / 3.0,
        }
    }

    pub fn down_quark() -> Self {
        Self {
            isospin: 0.5,
            i3: -0.5,
            hypercharge: 1.0 / 3.0,
        }
    }

    pub fn right_handed(charge: f64) -> Self {
        Self {
            isospin: 0.0,
            i3: 0.0,
            hypercharge: 2.0 * charge,
        }
    }

    pub fn electric_charge(&self) -> f64 {
        self.i3 + self.hypercharge / 2.0
    }

    /// Vector coupling to the Z boson, `g_V = I₃ - 2 Q sin²θ_W`.
    ///
    /// The angle is the MS-bar [`SIN2_THETA_W`]. Couplings at the Z pole are defined with the
    /// effective angle, which differs from it by radiative corrections.
    pub fn vector_coupling(&self) -> f64 {
        let q = self.electric_charge();
        self.i3 - 2.0 * q * SIN2_THETA_W
    }

    /// Axial coupling to the Z boson, `g_A = I₃`.
    pub fn axial_coupling(&self) -> f64 {
        self.i3
    }
    /// `g_V + g_A`, twice the chiral coupling `g_L = I₃ - Q sin²θ_W` of the PDG convention.
    pub fn left_coupling(&self) -> f64 {
        self.vector_coupling() + self.axial_coupling()
    }
    /// `g_V - g_A`, twice the chiral coupling `g_R = -Q sin²θ_W` of the PDG convention.
    pub fn right_coupling(&self) -> f64 {
        self.vector_coupling() - self.axial_coupling()
    }
}

impl Default for WeakIsospin {
    fn default() -> Self {
        Self::lepton_doublet()
    }
}
