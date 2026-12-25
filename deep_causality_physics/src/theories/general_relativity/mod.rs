/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! General Relativity — SO(3,1) Lorentz Gauge Theory Module
//!
//! # Mathematical Foundation
//!
//! General Relativity is formulated as a gauge theory of the Lorentz group SO(3,1).
//! The gauge field structure maps directly to GR concepts:
//!
//! ## Gauge Field Correspondence
//! ```text
//! GaugeField<Lorentz, f64, f64>
//!   ├── Connection = spin connection ω_μ^a (orthonormal frame)
//!   └── Field Strength = Riemann curvature R_μν^a
//! ```
//!
//! ## Christoffel Symbols (Connection in a Coordinate Basis)
//! ```text
//! Γ^ρ_μν = ½ g^ρσ (∂_μ g_νσ + ∂_ν g_μσ - ∂_σ g_μν)
//! ```
//! These describe parallel transport and geodesic motion.
//!
//! ## Riemann Curvature Tensor (Coordinate Basis)
//! ```text
//! R^ρ_σμν = ∂_μ Γ^ρ_νσ - ∂_ν Γ^ρ_μσ + Γ^ρ_μλ Γ^λ_νσ - Γ^ρ_νλ Γ^λ_μσ
//! ```
//! In an orthonormal frame the term Γ·Γ is ω·ω, with the Lorentz structure constants.
//!
//! ## Derived Tensors
//! ```text
//! Ricci Tensor:    R_μν = R^ρ_μρν    (contraction)
//! Ricci Scalar:    R = g^μν R_μν     (trace)
//! Einstein Tensor: G_μν = R_μν - ½ R g_μν
//! ```
//!
//! ## Einstein Field Equations
//! ```text
//! G_μν + Λ g_μν = (8πG/c⁴) T_μν
//! ```
//!
//! # Metric Convention
//!
//! GR uses East Coast convention: η_μν = diag(-1, +1, +1, +1)
mod adm_ops;
mod adm_state;
mod gr_lie_mapping;
mod gr_ops;
mod gr_ops_impl;
mod gr_utils;
mod metrics;

pub use adm_ops::*;
pub use adm_state::*;
pub use gr_lie_mapping::*;
pub use gr_ops::*;
pub use metrics::*;
