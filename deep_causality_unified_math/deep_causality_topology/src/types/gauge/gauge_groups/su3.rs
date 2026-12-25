/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! SU(3) gauge group - Quantum Chromodynamics (strong force).
//!
//! The SU(3) group has eight generators (eight gluons).
//! It is non-abelian, so gluons interact with each other.

use crate::traits::gauge_group::GaugeGroup;

/// SU(3) gauge group marker.
///
/// Represents the gauge symmetry of Quantum Chromodynamics (QCD).
///
/// # Properties
///
/// - **Lie algebra dimension**: 8 (eight gluons)
/// - **Abelian**: No (non-commutative, gluon self-interaction)
/// - **Convention**: West Coast (+---) by default
///
/// # Physics
///
/// The SU(3) gauge symmetry corresponds to color charge rotations.
/// Quarks carry one of three colors (red, green, blue).
/// The eight gluons mediate the strong force and carry color charge themselves.
///
/// # Gell-Mann Matrices
///
/// The eight generators are represented by the Gell-Mann matrices λ₁...λ₈.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SU3;

impl GaugeGroup for SU3 {
    const LIE_ALGEBRA_DIM: usize = 8;
    const IS_ABELIAN: bool = false;

    fn name() -> &'static str {
        "SU(3)"
    }

    /// Returns the SU(3) structure constant f^{abc} in the Gell-Mann basis T^a = λ_{a+1}/2.
    ///
    /// Totally antisymmetric. With the generators numbered 1 to 8, the independent non-zero
    /// values are f^{123} = 1, f^{147} = f^{246} = f^{257} = f^{345} = 1/2,
    /// f^{156} = f^{367} = -1/2 and f^{458} = f^{678} = √3/2. The arguments are zero-based.
    fn structure_constant(a: usize, b: usize, c: usize) -> f64 {
        let mut sorted = [a, b, c];
        sorted.sort_unstable();
        let value = match sorted {
            [0, 1, 2] => 1.0,
            [0, 3, 6] | [1, 3, 5] | [1, 4, 6] | [2, 3, 4] => 0.5,
            [0, 4, 5] | [2, 5, 6] => -0.5,
            [3, 4, 7] | [5, 6, 7] => 3.0_f64.sqrt() / 2.0,
            _ => return 0.0,
        };

        // The parity of the permutation that sorts (a, b, c): one factor per inversion.
        let inversions = usize::from(a > b) + usize::from(b > c) + usize::from(a > c);
        if inversions.is_multiple_of(2) {
            value
        } else {
            -value
        }
    }
}
