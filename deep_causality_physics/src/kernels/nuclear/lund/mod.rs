/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Lund String Fragmentation Model
//!
//! This module implements the Lund string fragmentation model for QCD hadronization.
//! The model treats the color flux tube between a quark-antiquark pair as a
//! relativistic string with tension κ ≈ 1 GeV/fm.
//!
//! # Physical Model
//!
//! When a q-q̄ pair separates, the potential energy stored in the string
//! increases linearly with distance. When sufficient energy is available,
//! new q-q̄ pairs are created from the vacuum, breaking the string into
//! shorter segments that eventually form hadrons.
//!
//! # References
//!
//! - B. Andersson et al., "Parton Fragmentation and String Dynamics",
//!   Physics Reports 97 (1983) 31-145
//! - T. Sjöstrand, S. Mrenna and P. Skands, "PYTHIA 6.4 Physics and Manual",
//!   JHEP 05 (2006) 026, arXiv:hep-ph/0603175, Sec. 12.1 and 12.2
//! - C. Bierlich et al., "A comprehensive guide to the physics and usage of PYTHIA 8.3",
//!   SciPost Phys. Codebases 8 (2022), arXiv:2203.11601

#[cfg(feature = "os-random")]
mod flavor;
#[cfg(feature = "os-random")]
mod fragmentation;
#[cfg(feature = "os-random")]
mod kinematics;
#[cfg(feature = "os-random")]
mod string;

#[cfg(feature = "os-random")]
pub use fragmentation::lund_string_fragmentation_kernel;
