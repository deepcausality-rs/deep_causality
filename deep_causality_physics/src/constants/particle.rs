/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! # References
//! * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110,
//!   030001 (2024): summary tables and review 1, "Physical Constants".

// =============================================================================
// Weak Force / Particle Physics Constants (PDG 2024 values)
// =============================================================================

/// Fermi coupling constant G_F in GeV⁻²
///
/// ```text
/// G_F / √2 = g² / (8 M_W²) ≈ 1.166 × 10⁻⁵ GeV⁻²
/// ```
pub const FERMI_CONSTANT: f64 = 1.1663788e-5;

/// W boson mass in GeV
///
/// ```text
/// M_W = g v / 2 ≈ 80.4 GeV
/// ```
pub const W_MASS: f64 = 80.3692;

/// Z boson mass in GeV
///
/// ```text
/// M_Z = M_W / cos θ_W ≈ 91.2 GeV
/// ```
pub const Z_MASS: f64 = 91.1880;

/// Weak mixing angle (sin²θ_W) at the Z pole in the MS-bar scheme
///
/// ```text
/// sin² θ_W(M_Z) ≈ 0.231
/// ```
///
/// The on-shell definition `1 - (M_W / M_Z)²` gives ≈ 0.223 with [`W_MASS`] and [`Z_MASS`].
pub const SIN2_THETA_W: f64 = 0.23129;

/// Higgs vacuum expectation value v = (√2 G_F)^(-1/2) ≈ 246 GeV
///
/// ```text
/// v = (√2 G_F)^{-1/2} = 2 M_W / g ≈ 246 GeV
/// ```
pub const HIGGS_VEV: f64 = 246.22;
