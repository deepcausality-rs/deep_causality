/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{BoxWitness, CoMonad, Functor, HKT};

// Mock Identity Comonad (since standard types don't implement Comonad easily in Rust)
#[derive(Debug, PartialEq, Clone)]
struct Identity<T>(T);

struct IdentityWitness;
impl HKT for IdentityWitness {
    type Type<T> = Identity<T>;
}
impl Functor<IdentityWitness> for IdentityWitness {
    fn fmap<A, B, Func>(fa: Identity<A>, mut f: Func) -> Identity<B>
    where
        Func: FnMut(A) -> B,
    {
        Identity(f(fa.0))
    }
}
impl CoMonad<IdentityWitness> for IdentityWitness {
    fn extract<A>(wa: &Identity<A>) -> A
    where
        A: Clone,
    {
        wa.0.clone()
    }
    fn extend<A, B, Func>(wa: &Identity<A>, mut f: Func) -> Identity<B>
    where
        A: Clone,
        Func: FnMut(&Identity<A>) -> B,
    {
        Identity(f(wa))
    }
}

#[test]
fn test_comonad_identity() {
    let id = Identity(10);

    // Extract
    assert_eq!(IdentityWitness::extract(&id), 10);

    // Extend
    let extended = IdentityWitness::extend(&id, |wa| IdentityWitness::extract(wa) + 1);
    assert_eq!(extended, Identity(11));
}

#[test]
fn test_comonad_box_laws() {
    let w = Box::new(5);
    let f = |b: &<BoxWitness as HKT>::Type<i32>| **b + 1;
    let g = |b: &<BoxWitness as HKT>::Type<i32>| **b * 2;

    // Left identity: extend(w, extract) == w
    assert_eq!(BoxWitness::extend(&w, BoxWitness::extract), w);
    // Right identity: extract(extend(w, f)) == f(w)
    assert_eq!(BoxWitness::extract(&BoxWitness::extend(&w, f)), 6);
    // Associativity: extend(extend(w, f), g) == extend(w, |w'| g(&extend(w', f)))
    let lhs = BoxWitness::extend(&BoxWitness::extend(&w, f), g);
    let rhs = BoxWitness::extend(&w, |b| g(&BoxWitness::extend(b, f)));
    assert_eq!(lhs, rhs);
    assert_eq!(lhs, Box::new(12));
    // duplicate is a section of extract
    assert_eq!(BoxWitness::duplicate(&w), Box::new(Box::new(5)));
}
