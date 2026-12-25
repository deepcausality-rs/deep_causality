/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! # References
//! * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110,
//!   030001 (2024): summary tables and review 10, "Electroweak Model".
//! * Mohr, P. J., Newell, D. B., Taylor, B. N., & Tiesinga, E., "CODATA recommended values of the
//!   fundamental physical constants: 2022," Rev. Mod. Phys. 97, 025002 (2025); α(0), from
//!   <https://physics.nist.gov/cuu/Constants/Table/allascii.txt>.

// =============================================================================
// Electroweak Constants (PDG 2024 values, α(0) from CODATA 2022)
// =============================================================================

/// Fine structure constant α = e²/(4π) ≈ 1/137 (low-energy limit)
///
/// ```text
/// α = e² / (4π ℏc) ≈ 7.297 × 10⁻³ ≈ 1/137
/// ```
pub const ALPHA_EM: f64 = 1.0 / 137.035999177;

/// Fine structure constant at the Z pole in the MS-bar scheme: α̂⁽⁵⁾(M_Z) ≈ 1/128
///
/// ```text
/// α̂⁽⁵⁾(M_Z) = 1/127.930
/// ```
/// The on-shell running coupling `α(0) / (1 - Δα(M_Z))` is another quantity with another value. A
/// `Δα` of the on-shell scheme does not convert between this constant and [`ALPHA_EM`].
pub const ALPHA_EM_MZ: f64 = 1.0 / 127.930;

/// Electromagnetic coupling constant e = √(4πα) ≈ 0.303 (low-energy)
///
/// ```text
/// e = g sin θ_W = g' cos θ_W ≈ 0.303
/// ```
pub const EM_COUPLING: f64 = 0.3028221;

/// EM coupling at the Z pole in the MS-bar scheme: ê(M_Z) = √(4π α̂⁽⁵⁾(M_Z)) ≈ 0.313
///
/// This coupling should be used for precision electroweak calculations
/// to obtain correct W and Z boson masses from M_W = g v / 2.
pub const EM_COUPLING_MZ: f64 = 0.313414;

/// Higgs boson mass M_H in GeV
///
/// ```text
/// M_H = √(2λ) v ≈ 125 GeV
/// ```
pub const HIGGS_MASS: f64 = 125.20;

/// Top quark mass m_t in GeV (heaviest Standard Model fermion)
///
/// ```text
/// m_t = y_t v / √2 ≈ 173 GeV
/// ```
pub const TOP_MASS: f64 = 172.57;

// =============================================================================
// Z Resonance & Conversion Factors
// =============================================================================

/// Z boson total width Γ_Z in GeV (PDG 2024)
pub const Z_WIDTH: f64 = 2.4955;

/// Z boson partial width to electrons Γ_ee in GeV (PDG 2024)
pub const Z_PARTIAL_WIDTH_EE: f64 = 0.08391;

/// Z boson hadronic partial width Γ_had in GeV (PDG 2024)
pub const Z_PARTIAL_WIDTH_HAD: f64 = 1.7444;

/// Unit conversion factor (ℏc)² to convert GeV⁻² to nanobarns (nb)
///
/// ```text
/// 1 GeV⁻² ≈ 0.389379 mb = 389379 nb
/// ```
pub const GEV2_TO_NB: f64 = 389379.3721;

/// Unit conversion factor (ℏc)² to convert GeV⁻² to picobarns (pb)
///
/// ```text
/// 1 GeV⁻² ≈ 389,379,372 pb
/// ```
pub const GEV2_TO_PB: f64 = 389379372.1;
