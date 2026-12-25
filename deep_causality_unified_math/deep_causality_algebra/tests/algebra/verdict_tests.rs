/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Law-tests for the `Verdict` bounded-lattice/complement carrier. Mirrors
//! `DeepCausalityFormal/Algebra/Verdict.lean`.

use deep_causality_algebra::{Monoid, Prob, RealField, Verdict};
use deep_causality_num::{BFloat16, Float106};

/// The bounded-lattice laws, the complement involution and both De Morgan laws at one triple.
fn assert_lattice_with_complement<V: Verdict + Copy + PartialEq + core::fmt::Debug>(
    x: V,
    y: V,
    z: V,
) {
    // identities and annihilators
    assert_eq!(x.meet(V::top()), x);
    assert_eq!(x.join(V::bottom()), x);
    assert_eq!(x.meet(V::bottom()), V::bottom());
    assert_eq!(x.join(V::top()), V::top());
    // commutativity and associativity
    assert_eq!(x.meet(y), y.meet(x));
    assert_eq!(x.join(y), y.join(x));
    assert_eq!(x.meet(y).meet(z), x.meet(y.meet(z)));
    assert_eq!(x.join(y).join(z), x.join(y.join(z)));
    // absorption
    assert_eq!(x.meet(x.join(y)), x);
    assert_eq!(x.join(x.meet(y)), x);
    // involution and De Morgan
    assert_eq!(x.complement().complement(), x);
    assert_eq!(x.meet(y).complement(), x.complement().join(y.complement()));
    assert_eq!(x.join(y).complement(), x.complement().meet(y.complement()));
}

/// Two elements, so all eight triples are checked. The excluded middle and non-contradiction are
/// what make the lattice Boolean.
#[test]
fn test_bool_boolean_algebra() {
    for x in [false, true] {
        for y in [false, true] {
            for z in [false, true] {
                assert_lattice_with_complement(x, y, z);
            }
        }
        assert_eq!(x.join(x.complement()), <bool as Verdict>::top());
        assert_eq!(x.meet(x.complement()), <bool as Verdict>::bottom());
    }
    // The laws above hold for the dual lattice too; the bounds fix which one this is.
    assert_eq!(
        (<bool as Verdict>::bottom(), <bool as Verdict>::top()),
        (false, true)
    );
}

/// `None` is the complement of `Any`, the join-fold.
#[test]
fn test_none_is_the_complement_of_any() {
    let none = |children: &[bool]| {
        children
            .iter()
            .copied()
            .fold(<bool as Verdict>::bottom(), Verdict::join)
            .complement()
    };
    assert!(none(&[false, false]));
    assert!(!none(&[false, true]));
    assert!(none(&[]));
}

/// Multiples of 1/4 in `[0, 1]`: `1 − p` is exact on them, so the laws hold with equality.
const QUARTERS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

#[test]
fn test_probability_carriers_satisfy_the_lattice_laws() {
    for x in QUARTERS {
        for y in QUARTERS {
            for z in QUARTERS {
                assert_lattice_with_complement(x, y, z);
                assert_lattice_with_complement(Prob(x), Prob(y), Prob(z));
            }
        }
    }
}

/// The carriers are MV-algebras and not Boolean: strictly between the bounds `p ∨ ¬p` is not top
/// and `p ∧ ¬p` is not bottom.
#[test]
fn test_the_excluded_middle_fails_on_probabilities() {
    assert_eq!(0.25_f64.join(0.25_f64.complement()), 0.75);
    assert_eq!(0.25_f64.meet(0.25_f64.complement()), 0.25);
    assert_eq!(Prob(0.25).join(Prob(0.25).complement()), Prob(0.75));
    assert_eq!(Prob(0.25).meet(Prob(0.25).complement()), Prob(0.25));
}

/// Involution holds up to floating-point rounding, so `Prob` values are compared with a tolerance.
#[test]
fn test_prob_mv_algebra() {
    fn approx(a: Prob, b: Prob) {
        assert!((a.0 - b.0).abs() < 1e-12, "{a:?} !~ {b:?}");
    }
    approx(Prob(0.3).complement(), Prob(0.7));
    approx(
        Verdict::complement(Verdict::complement(Prob(0.3))),
        Prob(0.3),
    ); // involution up to rounding
    assert_eq!(Prob(0.3).meet(Prob(0.8)), Prob(0.3)); // min (exact)
    assert_eq!(Prob(0.3).join(Prob(0.8)), Prob(0.8)); // max (exact)
    assert_eq!(<Prob as Verdict>::bottom(), Prob(0.0));
    assert_eq!(<Prob as Verdict>::top(), Prob(1.0));
}

/// The raw `f64` MV-algebra carrier: `bottom = 0.0`, `top = 1.0`, `meet = min`, `join = max`,
/// `complement = 1 − p`. `bottom`/`top`/`meet`/`join` are exact for these operands; complement is
/// exact for values representable without rounding (`0.3` is not, so it is compared with tolerance).
#[test]
fn test_f64_mv_algebra() {
    // lattice bounds
    assert_eq!(<f64 as Verdict>::bottom(), 0.0);
    assert_eq!(<f64 as Verdict>::top(), 1.0);
    // meet = min, join = max (exact for these operands)
    assert_eq!(0.3_f64.meet(0.8), 0.3);
    assert_eq!(0.3_f64.join(0.8), 0.8);
    // bottom is the join identity, top is the meet identity
    assert_eq!(0.4_f64.join(<f64 as Verdict>::bottom()), 0.4);
    assert_eq!(0.4_f64.meet(<f64 as Verdict>::top()), 0.4);
    // complement = 1 − p
    assert!((0.3_f64.complement() - 0.7).abs() < 1e-12);
    // complement involution up to rounding
    assert!((Verdict::complement(Verdict::complement(0.3_f64)) - 0.3).abs() < 1e-12);
}

/// The probability lattice is the same at every shipped real scalar, and a `NaN` operand yields
/// the other one.
#[test]
fn test_prob_lattice_at_every_precision() {
    fn check<R: RealField + core::fmt::Debug>() {
        let one = R::one();
        let half = Prob(one / (one + one));
        let (low, high) = (Prob(R::zero()), Prob(one));
        assert_eq!((Prob::<R>::bottom(), Prob::<R>::top()), (low, high));
        assert_eq!((half.meet(high), high.meet(half)), (half, half));
        assert_eq!((half.join(low), low.join(half)), (half, half));
        assert_eq!((half.complement(), low.complement()), (half, high));
        let nan = Prob(R::nan());
        assert_eq!((nan.meet(half), half.meet(nan)), (half, half));
        assert_eq!((nan.join(half), half.join(nan)), (half, half));
        assert_eq!(half.combine(half).combine(Prob::empty()).0, half.0 * half.0);
    }
    check::<BFloat16>();
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}
