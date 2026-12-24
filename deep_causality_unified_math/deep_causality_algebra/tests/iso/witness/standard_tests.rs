/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `StandardIso<S, T>` — the generic zero-sized witness that
//! blanket-implements `Iso<S, T>` and every Tier 2 marker subtrait when the
//! underlying types satisfy bidirectional `From` plus the corresponding
//! algebraic-structure trait.

use deep_causality_algebra::iso::witness::test_support::{
    assert_witness_algebra_iso_law, assert_witness_division_algebra_iso_law,
    assert_witness_field_iso_laws, assert_witness_group_iso_law, assert_witness_iso_round_trip,
    assert_witness_ring_iso_laws,
};
use deep_causality_algebra::iso::witness::{Iso, StandardIso};

use deep_causality_algebra::utils_tests::utils_iso_tests::FloatWrap;

// =============================================================================
// Constructor / trait derivations
// =============================================================================

#[test]
fn standard_iso_new_is_zero_sized() {
    let s: StandardIso<FloatWrap, f64> = StandardIso::new();
    assert_eq!(core::mem::size_of_val(&s), 0);
}

/// The witness demands nothing of its parameters: this type implements no trait at all, so derived
/// impls, which would bound `S` and `T`, do not compile here. `Rc` makes it neither `Send` nor
/// `Sync`.
struct Opaque(core::marker::PhantomData<std::rc::Rc<()>>);

/// Exercises `Clone` without going through `Copy`: `T` is not known to be `Copy` here.
fn clone_of<T: Clone>(t: &T) -> T {
    t.clone()
}

#[test]
fn standard_iso_is_default_clone_copy_and_debug_for_any_ends() {
    fn describe<W: Default + Copy + core::fmt::Debug + Send + Sync>() -> (String, String) {
        let w = W::default();
        let cloned = clone_of(&w);
        (format!("{w:?}"), format!("{cloned:?}"))
    }
    let expected = String::from("StandardIso");
    assert_eq!(
        describe::<StandardIso<Opaque, Opaque>>(),
        (expected.clone(), expected)
    );
}

#[test]
fn standard_iso_debug_format() {
    let s: StandardIso<FloatWrap, f64> = StandardIso::new();
    assert_eq!(format!("{:?}", s), "StandardIso");
}

// =============================================================================
// Blanket impl: Iso<S, T>
// =============================================================================

#[test]
fn standard_iso_blanket_iso_to_target() {
    // `StandardIso<FloatWrap, f64>` blanket-implements `Iso<FloatWrap, f64>`
    // because both directions of `From` exist on the FloatWrap type pair.
    assert_eq!(
        <StandardIso<FloatWrap, f64> as Iso<FloatWrap, f64>>::to_target(FloatWrap(2.5)),
        2.5
    );
    assert_eq!(
        <StandardIso<FloatWrap, f64> as Iso<FloatWrap, f64>>::to_target(FloatWrap(-1.0)),
        -1.0
    );
}

#[test]
fn standard_iso_blanket_iso_to_source() {
    assert_eq!(
        <StandardIso<FloatWrap, f64> as Iso<FloatWrap, f64>>::to_source(2.5),
        FloatWrap(2.5)
    );
    assert_eq!(
        <StandardIso<FloatWrap, f64> as Iso<FloatWrap, f64>>::to_source(0.0),
        FloatWrap(0.0)
    );
}

#[test]
fn standard_iso_round_trip_via_helper() {
    assert_witness_iso_round_trip::<StandardIso<FloatWrap, f64>, FloatWrap, f64>(
        FloatWrap(2.5),
        2.5,
    );
    assert_witness_iso_round_trip::<StandardIso<FloatWrap, f64>, FloatWrap, f64>(
        FloatWrap(0.0),
        0.0,
    );
    assert_witness_iso_round_trip::<StandardIso<FloatWrap, f64>, FloatWrap, f64>(
        FloatWrap(-3.7),
        -3.7,
    );
}

// =============================================================================
// Blanket impl: GroupIso<S, T>, RingIso<S, T>, FieldIso<S, T>,
//                AlgebraIso<S, T, R>, DivisionAlgebraIso<S, T, R>
// =============================================================================

#[test]
fn standard_iso_blanket_group_iso() {
    assert_witness_group_iso_law::<StandardIso<FloatWrap, f64>, FloatWrap, f64>(
        FloatWrap(2.5),
        FloatWrap(1.5),
    );
}

#[test]
fn standard_iso_blanket_ring_iso() {
    assert_witness_ring_iso_laws::<StandardIso<FloatWrap, f64>, FloatWrap, f64>(
        FloatWrap(3.0),
        FloatWrap(2.0),
    );
}

#[test]
fn standard_iso_blanket_field_iso() {
    assert_witness_field_iso_laws::<StandardIso<FloatWrap, f64>, FloatWrap, f64>(FloatWrap(2.5));
}

#[test]
fn standard_iso_blanket_algebra_iso() {
    assert_witness_algebra_iso_law::<StandardIso<FloatWrap, f64>, FloatWrap, f64, f64>(
        FloatWrap(4.0),
        2.5,
    );
}

#[test]
fn standard_iso_blanket_division_algebra_iso() {
    assert_witness_division_algebra_iso_law::<StandardIso<FloatWrap, f64>, FloatWrap, f64, f64>(
        FloatWrap(2.0),
    );
}

// =============================================================================
// Generic-bound usage demonstration
// =============================================================================

fn convert_through_witness<W>(s: FloatWrap) -> f64
where
    W: Iso<FloatWrap, f64>,
{
    W::to_target(s)
}

#[test]
fn standard_iso_satisfies_iso_bound_in_generic_context() {
    // Demonstrates that StandardIso can be used as a type-parameter implementer
    // in generic code that bounds on `W: Iso<S, T>`. The blanket fires and
    // monomorphization produces direct From::from calls.
    let result = convert_through_witness::<StandardIso<FloatWrap, f64>>(FloatWrap(7.5));
    assert_eq!(result, 7.5);
}
