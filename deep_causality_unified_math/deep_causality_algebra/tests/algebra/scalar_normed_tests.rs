/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{Normed, NormedScalar};
use deep_causality_num::Float106;

fn assert_normed_scalar<T: NormedScalar>() {}

#[test]
fn test_real_fields_are_normed_scalars() {
    // The clean composition `Field + Normed` covers the real fields. `Complex` is covered by the
    // normed-scalar test in `deep_causality_num_complex`.
    assert_normed_scalar::<f32>();
    assert_normed_scalar::<f64>();
    assert_normed_scalar::<Float106>();
    // `Dual` is intentionally NOT a `NormedScalar` (not a field, not `Normed`); see the trait docs.
    // Its omission cannot be asserted at compile time without negative bounds.
}

#[test]
fn test_modulus_through_the_bound() {
    // The real modulus is reachable generically through the composed `Normed` supertrait.
    fn modulus_sq<T: NormedScalar>(x: T) -> T::Real {
        x.modulus_squared()
    }
    assert_eq!(modulus_sq(-3.0f64), 9.0);
}

// ---------------------------------------------------------------------------
// The `Normed` blanket over `RealField` itself — a real is its own real type,
// its squared modulus is `x²`, and scaling is plain multiplication.
// ---------------------------------------------------------------------------

#[test]
fn test_normed_real_modulus_squared() {
    assert_eq!(Normed::modulus_squared(&3.0_f64), 9.0);
    assert_eq!(Normed::modulus_squared(&-4.0_f64), 16.0);
    assert_eq!(Normed::modulus_squared(&0.0_f64), 0.0);
    // f32 goes through the same blanket.
    assert_eq!(Normed::modulus_squared(&2.5_f32), 6.25);
}

#[test]
fn test_normed_real_scale_by_real() {
    assert_eq!(Normed::scale_by_real(&3.0_f64, 2.0), 6.0);
    assert_eq!(Normed::scale_by_real(&-1.5_f64, 4.0), -6.0);
    assert_eq!(Normed::scale_by_real(&7.0_f64, 0.0), 0.0);
    assert_eq!(Normed::scale_by_real(&1.5_f32, 2.0), 3.0);
}

#[test]
fn test_normed_real_associated_type_is_self() {
    // The associated `Real` of a real field element is the element's own type, which is what lets
    // one bound serve both the real and the complex cases.
    fn modulus<T: Normed>(x: &T) -> T::Real {
        x.modulus_squared()
    }
    let m: f64 = modulus(&5.0_f64);
    assert_eq!(m, 25.0);
}

#[test]
fn test_normed_real_scaling_is_homogeneous() {
    // |s·x|² == s²·|x|² for a real scalar.
    let (x, s) = (3.0_f64, 2.0_f64);
    let scaled = Normed::scale_by_real(&x, s);
    assert_eq!(
        Normed::modulus_squared(&scaled),
        s * s * Normed::modulus_squared(&x)
    );
}

// ---- modulus: the magnitude without the square ---------------------------------------------

/// `modulus_squared().sqrt()` overflows where the modulus itself is representable. `1e308` fits in
/// `f64`; its square does not, so the square reaches infinity and the root stays there.
#[test]
fn test_modulus_of_a_real_near_the_top_of_the_range_is_finite() {
    assert_eq!(1e308_f64.modulus(), 1e308);
    assert_eq!((-1e308_f64).modulus(), 1e308);
    assert!((1e308_f64 * 1e308).sqrt().is_infinite());
}

/// The same at the bottom: `1e-200` squares to zero, so the squared route loses the value.
#[test]
fn test_modulus_of_a_real_near_the_bottom_of_the_range_is_not_flushed_to_zero() {
    assert_eq!(1e-200_f64.modulus(), 1e-200);
    assert_eq!(1e-320_f64.modulus(), 1e-320);
    assert_eq!((1e-200_f64 * 1e-200).sqrt(), 0.0);
}

/// Where both routes are in range they agree, so `modulus` is the same number computed safely.
#[test]
fn test_modulus_agrees_with_the_squared_route_in_the_representable_range() {
    for x in [0.0_f64, 1.0, -1.0, 3.0, -7.5, 1e100, 1e-100] {
        assert_eq!(
            x.modulus(),
            x.modulus_squared().sqrt(),
            "disagreement at {x}"
        );
    }
}

/// A real pair with the Euclidean norm and no `modulus` override, so the default body is what runs.
struct Pair(f64, f64);

impl Normed for Pair {
    type Real = f64;
    fn modulus_squared(&self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
    fn scale_by_real(&self, s: f64) -> Self {
        Pair(self.0 * s, self.1 * s)
    }
}

#[test]
fn test_default_modulus_is_the_root_of_the_squared_modulus() {
    // Pythagorean triples: the root is exact.
    assert_eq!(Pair(3.0, -4.0).modulus(), 5.0);
    // Homogeneity: |s·x| = |s|·|x|.
    assert_eq!(Pair(3.0, -4.0).scale_by_real(-2.0).modulus(), 10.0);
}

/// 2^-60 is below the last bit of `1.0_f64`, so any detour through `f64` loses it.
#[test]
fn test_normed_float106_keeps_its_low_half() {
    let tiny = f64::powi(2.0, -60);
    let x = Float106::from_raw(-1.0, -tiny);
    assert_eq!(Normed::modulus(&x), Float106::from_raw(1.0, tiny));
    // (1 + t)² = 1 + 2t + t², where t² = 2^-120 lies below the 106-bit significand.
    assert_eq!(
        Normed::modulus_squared(&x),
        Float106::from_raw(1.0, 2.0 * tiny)
    );
    assert_eq!(
        Normed::scale_by_real(&x, Float106::from(3.0)),
        Float106::from_raw(-3.0, -3.0 * tiny)
    );
}
