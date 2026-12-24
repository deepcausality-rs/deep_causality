/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! What each witness fixture maps, in both directions.

use deep_causality_algebra::iso::witness::Iso;
use deep_causality_algebra::utils_tests::utils_iso_tests::FloatWrap;
use deep_causality_algebra::utils_tests::utils_iso_witness_tests::{
    AbsReverseWitness, BadReverseWitness, BadWitness, DoubleWitness, IdWitness,
};

/// `(to_target(-3), to_source(-3))`.
fn directions<W: Iso<FloatWrap, f64>>() -> (f64, f64) {
    (W::to_target(FloatWrap(-3.0)), W::to_source(-3.0).0)
}

#[test]
fn each_witness_maps_as_documented() {
    assert_eq!(directions::<IdWitness>(), (-3.0, -3.0));
    assert_eq!(directions::<BadWitness>(), (-2.0, -4.0));
    assert_eq!(directions::<BadReverseWitness>(), (-3.0, 0.0));
    assert_eq!(directions::<AbsReverseWitness>(), (-3.0, 3.0));
    assert_eq!(directions::<DoubleWitness>(), (-6.0, -1.5));
}
