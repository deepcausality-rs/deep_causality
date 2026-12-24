/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Reach into the seed of the standard-normal quantile, for the suite that tests it.
//!
//! The refinement converges from any seed of a few correct digits, so an error in a coefficient of
//! the rational approximation does not show in the refined quantile. The seed's own documented
//! accuracy is observed here instead.

/// The rational approximation to `Φ⁻¹(u)` for `0 < u ≤ ½`, before refinement.
pub fn standard_normal_seed(u: f64) -> f64 {
    crate::utils::inverse_cdf::acklam(u)
}
