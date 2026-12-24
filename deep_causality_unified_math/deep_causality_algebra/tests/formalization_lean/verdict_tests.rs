/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Witness for `lean/DeepCausalityFormal/Algebra/Verdict.lean` (bounded lattice + complement).

use deep_causality_algebra::{Prob, Verdict};

/// THEOREM_MAP: algebra.verdict.lattice_laws
#[test]
fn test_verdict_lattice_laws() {
    // Bounded-lattice laws on the boolean verdict carrier, over all four pairs.
    for x in [false, true] {
        // meet with top and join with bottom act as identities.
        assert_eq!(x.meet(<bool as Verdict>::top()), x);
        assert_eq!(x.join(<bool as Verdict>::bottom()), x);
        for y in [false, true] {
            // meet / join commutativity
            assert_eq!(x.meet(y), y.meet(x));
            assert_eq!(x.join(y), y.join(x));
            // absorption: x ⊓ (x ⊔ y) = x and x ⊔ (x ⊓ y) = x
            assert_eq!(x.meet(x.join(y)), x);
            assert_eq!(x.join(x.meet(y)), x);
        }
    }
}

/// THEOREM_MAP: algebra.verdict.complement
#[test]
fn test_verdict_complement() {
    for x in [false, true] {
        // Involution: complement (complement x) = x
        assert_eq!(x.complement().complement(), x);
        assert_ne!(x.complement(), x);
        for y in [false, true] {
            // De Morgan: complement (x ⊓ y) = complement x ⊔ complement y
            assert_eq!(x.meet(y).complement(), x.complement().join(y.complement()));
        }
    }
    // The probability carrier: complement p = 1 − p.
    assert_eq!(Prob(0.25).complement(), Prob(0.75));
}
