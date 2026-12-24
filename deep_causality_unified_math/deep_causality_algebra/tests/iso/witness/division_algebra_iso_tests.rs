/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `DivisionAlgebraIso<S, T, R>` (witness-typed).
//!
//! For real-valued source/target types (`FloatWrap`, `f64`) the conjugation
//! law is trivially satisfied by any iso because both sides' `conjugate` is
//! the identity function. The success-path test verifies the helper agrees on
//! the real-valued case. The panic branch uses `BadFieldWrap`, whose conjugation is
//! negation, through the `StandardIso` witness. Non-trivial conjugations that are
//! preserved (`Complex`) are exercised in `deep_causality_num_complex`.

use deep_causality_algebra::iso::witness::StandardIso;
use deep_causality_algebra::iso::witness::test_support::assert_witness_division_algebra_iso_law;
use deep_causality_algebra::utils_tests::utils_iso_tests::{BadFieldWrap, FloatWrap};
use deep_causality_algebra::utils_tests::utils_iso_witness_tests::IdWitness;

#[test]
fn witness_division_algebra_iso_law_holds_for_id_witness_real() {
    assert_witness_division_algebra_iso_law::<IdWitness, FloatWrap, f64, f64>(FloatWrap(2.5));
    assert_witness_division_algebra_iso_law::<IdWitness, FloatWrap, f64, f64>(FloatWrap(0.0));
    assert_witness_division_algebra_iso_law::<IdWitness, FloatWrap, f64, f64>(FloatWrap(-3.7));
    assert_witness_division_algebra_iso_law::<IdWitness, FloatWrap, f64, f64>(FloatWrap(1.0));
}

#[test]
#[should_panic(expected = "Witness DivisionAlgebraIso conjugation homomorphism failed")]
fn witness_division_algebra_iso_law_panics_on_broken_conjugation() {
    // conjugate(BadFieldWrap(a)) = BadFieldWrap(-a), and the conversion adds 1.0:
    //   to_target(a.conjugate()) = -2 + 1 = -1
    //   to_target(a).conjugate() =  2 + 1 =  3
    assert_witness_division_algebra_iso_law::<StandardIso<BadFieldWrap, f64>, BadFieldWrap, f64, f64>(
        BadFieldWrap(2.0),
    );
}
