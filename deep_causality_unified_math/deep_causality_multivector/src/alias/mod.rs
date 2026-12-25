/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
mod alias_complex;
mod alias_hilbert_state;
mod alias_hopf_state;
mod alias_pga3d;
mod alias_real;

use crate::CausalMultiVector;
use deep_causality_num_complex::Complex;

/// A multivector with complex coefficients over the real scalar `R`.
pub type ComplexMultiVector<R = f64> = CausalMultiVector<Complex<R>>;

/// The complex Clifford algebras of the Dixon algebra over the real scalar `R`.
pub type DixonAlgebra<R = f64> = CausalMultiVector<Complex<R>>;

/// A multivector of 3D projective geometric algebra over the real scalar `R`.
pub type PGA3DMultiVector<R = f64> = CausalMultiVector<R>;

pub type RealMultiVector = CausalMultiVector<f64>;

pub use alias_hilbert_state::{HilbertState, KET_COLUMN};
pub use alias_hopf_state::HopfState;
