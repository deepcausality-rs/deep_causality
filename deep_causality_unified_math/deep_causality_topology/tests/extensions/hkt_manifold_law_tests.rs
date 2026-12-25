/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Categorical laws for `ManifoldWitness`, the crate's only `Monad` and `Applicative`.
//!
//! Every case is generated. `Manifold` derives `PartialEq`, so the laws are asserted against the
//! whole structure rather than against the data tensor alone: a law that holds for the payload and
//! drops the complex, the metric or the focus is not a law that holds. Every case with one value
//! per cell is a function on the cells; `pure` builds the function that is constant on every
//! complex, and the laws mix both.

use deep_causality_haft::{Applicative, CoMonad, Functor, Monad, Pure};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::utils_tests::{LawRng, approx_eq_slice, manifold_cases};
use deep_causality_topology::{Manifold, ManifoldWitness, SimplicialComplex};

type M = Manifold<SimplicialComplex<f64>, f64>;
type W = ManifoldWitness<f64>;

const TOL: f64 = 1e-9;
const SEED: u64 = 0x5EED_1A77;

#[test]
fn functor_identity() {
    for case in manifold_cases(SEED) {
        let mapped = <W as Functor<W>>::fmap(case.value.clone(), |x| x);
        assert_eq!(
            mapped, case.value,
            "fmap(id, m) != m for {}: the functor identity law",
            case.label
        );
    }
}

#[test]
fn functor_composition() {
    // `well_scaled`, not `scalar`: the comparison below is numeric, and `scalar` injects `1e12`
    // and subnormals that would make it measure float conditioning instead of the composition.
    let mut rng = LawRng::new(SEED ^ 1);
    for case in manifold_cases(SEED ^ 1) {
        let (p, q) = (rng.well_scaled(4.0), rng.well_scaled(4.0));
        let f = move |x: f64| x * p;
        let g = move |x: f64| x + q;

        let lhs = <W as Functor<W>>::fmap(<W as Functor<W>>::fmap(case.value.clone(), f), g);
        let rhs = <W as Functor<W>>::fmap(case.value.clone(), move |x| g(f(x)));

        assert!(
            approx_eq_slice(lhs.data().as_slice(), rhs.data().as_slice(), TOL),
            "fmap(g) . fmap(f) != fmap(g . f) for {} with p={p} q={q}",
            case.label
        );
        assert_eq!(
            lhs.cursor(),
            rhs.cursor(),
            "composition changed the focus for {}",
            case.label
        );
    }
}

#[test]
fn monad_left_identity() {
    let mut rng = LawRng::new(SEED ^ 2);
    for _ in 0..64 {
        let a = rng.scalar(9.0);
        let k = rng.scalar(3.0);
        let f = move |x: f64| <W as Pure<W>>::pure(x * k);

        let lhs = <W as Monad<W>>::bind(<W as Pure<W>>::pure(a), f);
        let rhs = f(a);

        assert!(
            approx_eq_slice(lhs.data().as_slice(), rhs.data().as_slice(), TOL),
            "bind(pure(a), f) != f(a) for a={a} k={k}"
        );
    }
}

#[test]
fn monad_right_identity() {
    // bind(m, pure) == m. Swept over every legal focus, because the focus is part of `m`.
    for case in manifold_cases(SEED ^ 3) {
        let rt = <W as Monad<W>>::bind(case.value.clone(), <W as Pure<W>>::pure);
        assert_eq!(
            rt, case.value,
            "bind(m, pure) != m for {}: the monad right identity law",
            case.label
        );
    }
}

#[test]
fn monad_associativity() {
    // Numeric law, so the coefficients come from `well_scaled` for the reason given above.
    let mut rng = LawRng::new(SEED ^ 4);
    for case in manifold_cases(SEED ^ 4) {
        let (p, q) = (rng.well_scaled(3.0), rng.well_scaled(3.0));
        let f = move |x: f64| <W as Pure<W>>::pure(x * p);
        let g = move |x: f64| <W as Pure<W>>::pure(x + q);

        let lhs = <W as Monad<W>>::bind(<W as Monad<W>>::bind(case.value.clone(), f), g);
        let rhs =
            <W as Monad<W>>::bind(case.value.clone(), move |x| <W as Monad<W>>::bind(f(x), g));

        assert!(
            approx_eq_slice(lhs.data().as_slice(), rhs.data().as_slice(), TOL),
            "bind(bind(m,f),g) != bind(m, |x| bind(f(x),g)) for {}",
            case.label
        );
    }
}

/// `apply(pure(id), v) == v` on the whole manifold: complex, metric, data and focus.
#[test]
fn applicative_identity() {
    for case in manifold_cases(SEED ^ 5) {
        let idf: fn(f64) -> f64 = |x| x;
        let out = <W as Applicative<W>>::apply(<W as Pure<W>>::pure(idf), case.value.clone());
        assert_eq!(
            out, case.value,
            "apply(pure(id), v) != v for {}",
            case.label
        );
    }
}

type Function = fn(f64) -> f64;
type Functions = Manifold<SimplicialComplex<f64>, Function>;

/// Another manifold on the cells and with the metric of `m`, with values of its own and its focus elsewhere.
fn on_the_same_cells<T>(
    m: &M,
    value_at: impl Fn(usize) -> T,
) -> Manifold<SimplicialComplex<f64>, T> {
    let len = m.data().len();
    let data = CausalTensor::from_vec((0..len).map(value_at).collect(), &[len]);
    Manifold::with_metric(
        m.complex().clone(),
        data,
        m.metric().cloned(),
        (m.cursor() + 1) % len,
    )
    .expect("one value per cell")
}

/// Functions that do not commute, so an exchanged order of composition shows.
const FUNCTIONS: [Function; 4] = [|x| x + 3.0, |x| x * 2.0, |x| 1.0 - x, |x| x * x];

/// The functions of a case: one per cell, and one constant everywhere.
fn functions(m: &M, first: usize) -> [Functions; 2] {
    [
        on_the_same_cells(m, |i| FUNCTIONS[(first + i) % 4]),
        <W as Pure<W>>::pure(FUNCTIONS[first % 4]),
    ]
}

/// `apply(pure(∘) <*> u <*> v, w) == apply(u, apply(v, w))`, and `apply(u, pure(y))` equals
/// `apply(pure(|f| f(y)), u)`, for functions and arguments that vary and that are constant.
#[test]
fn applicative_composition_and_interchange() {
    for case in manifold_cases(SEED ^ 10) {
        let m = on_the_same_cells(&case.value, |i| i as f64 - 1.5);
        for u in functions(&m, 0) {
            for v in functions(&m, 1) {
                for w in [m.clone(), <W as Pure<W>>::pure(0.75)] {
                    let after = <W as Functor<W>>::fmap(u.clone(), |f| {
                        move |g: Function| move |x: f64| f(g(x))
                    });
                    let composed = <W as Applicative<W>>::apply(after, v.clone());
                    assert_eq!(
                        <W as Applicative<W>>::apply(composed, w.clone()),
                        <W as Applicative<W>>::apply(
                            u.clone(),
                            <W as Applicative<W>>::apply(v.clone(), w)
                        ),
                        "composition for {}",
                        case.label
                    );
                }
            }
            assert_eq!(
                <W as Applicative<W>>::apply(u.clone(), <W as Pure<W>>::pure(0.75)),
                <W as Applicative<W>>::apply(<W as Pure<W>>::pure(|f: Function| f(0.75)), u),
                "interchange for {}",
                case.label
            );
        }
    }
}

/// `apply(u, v) == bind(u, |f| fmap(v, f))`: the applicative is the one of the monad.
#[test]
fn applicative_agrees_with_the_monad() {
    for case in manifold_cases(SEED ^ 11) {
        let m = on_the_same_cells(&case.value, |i| i as f64 - 1.5);
        for u in functions(&m, 2) {
            for v in [case.value.clone(), <W as Pure<W>>::pure(0.75)] {
                assert_eq!(
                    <W as Applicative<W>>::apply(u.clone(), v.clone()),
                    <W as Monad<W>>::bind(u.clone(), |f| <W as Functor<W>>::fmap(v.clone(), f)),
                    "{}",
                    case.label
                );
            }
        }
    }
}

/// The monad laws for continuations that return a value per cell, on the whole manifold.
#[test]
fn monad_laws_hold_for_continuations_that_vary_over_the_cells() {
    for case in manifold_cases(SEED ^ 12) {
        let m = on_the_same_cells(&case.value, |i| i as f64 - 1.5);
        let f = |x: f64| on_the_same_cells(&m, |i| x * (i + 2) as f64 + 1.0);
        let g = |x: f64| on_the_same_cells(&m, |i| x * x - i as f64);
        let constant = |x: f64| <W as Pure<W>>::pure(x - 4.0);

        assert_eq!(
            <W as Monad<W>>::bind(<W as Pure<W>>::pure(2.5), f),
            f(2.5),
            "left identity for {}",
            case.label
        );
        assert_associative(&m, f, g, &case.label);
        assert_associative(&m, f, constant, &case.label);
        assert_associative(&m, constant, g, &case.label);
    }
}

/// `bind(bind(m, f), g) == bind(m, |x| bind(f(x), g))` from `m` and from a constant manifold.
fn assert_associative(m: &M, f: impl Fn(f64) -> M, g: impl Fn(f64) -> M, label: &str) {
    for start in [m.clone(), <W as Pure<W>>::pure(2.5)] {
        assert_eq!(
            <W as Monad<W>>::bind(<W as Monad<W>>::bind(start.clone(), &f), &g),
            <W as Monad<W>>::bind(start, |x| <W as Monad<W>>::bind(f(x), &g)),
            "associativity for {label}"
        );
    }
}

#[test]
fn applicative_homomorphism() {
    // apply(pure(f), pure(x)) == pure(f(x))
    let mut rng = LawRng::new(SEED ^ 6);
    for _ in 0..64 {
        let x = rng.scalar(9.0);
        let f: fn(f64) -> f64 = |v| v * 2.0 + 1.0;

        let lhs = <W as Applicative<W>>::apply(<W as Pure<W>>::pure(f), <W as Pure<W>>::pure(x));
        let rhs = <W as Pure<W>>::pure(f(x));

        assert!(
            approx_eq_slice(lhs.data().as_slice(), rhs.data().as_slice(), TOL),
            "apply(pure(f), pure(x)) != pure(f(x)) for x={x}"
        );
    }
}

#[test]
fn comonad_left_identity() {
    // extend(w, extract) == w
    for case in manifold_cases(SEED ^ 7) {
        let out = <W as CoMonad<W>>::extend(&case.value, |v: &M| <W as CoMonad<W>>::extract(v));
        assert_eq!(
            out, case.value,
            "extend(w, extract) != w for {}: the comonad left identity law",
            case.label
        );
    }
}

#[test]
fn comonad_right_identity() {
    // extract(extend(w, f)) == f(w), which only has content when the focus is preserved.
    for case in manifold_cases(SEED ^ 8) {
        let f = |v: &M| v.data().as_slice()[v.cursor()] * 3.0 + 1.0;
        let extended = <W as CoMonad<W>>::extend(&case.value, f);
        let lhs = <W as CoMonad<W>>::extract(&extended);
        let rhs = f(&case.value);
        assert!(
            approx_eq_slice(&[lhs], &[rhs], TOL),
            "extract(extend(w, f)) != f(w) for {}: got {lhs}, want {rhs}",
            case.label
        );
    }
}

#[test]
fn comonad_associativity() {
    for case in manifold_cases(SEED ^ 9) {
        let g = |v: &M| v.data().as_slice()[v.cursor()] + 1.0;
        let f = |v: &M| v.data().as_slice()[v.cursor()] * 10.0;

        let lhs = <W as CoMonad<W>>::extend(&<W as CoMonad<W>>::extend(&case.value, g), f);
        let rhs =
            <W as CoMonad<W>>::extend(&case.value, |vp: &M| f(&<W as CoMonad<W>>::extend(vp, g)));

        assert!(
            approx_eq_slice(lhs.data().as_slice(), rhs.data().as_slice(), TOL),
            "extend(extend(w,g),f) != extend(w, |w'| f(extend(w',g))) for {}",
            case.label
        );
    }
}

/// `bind` and `apply` read values from the second manifold and nothing else: the metric of the
/// result is that of the first one.
#[test]
fn the_metric_of_the_first_manifold_wins() {
    for case in manifold_cases(SEED ^ 13) {
        let m = case.value;
        let bare = Manifold::new(m.complex().clone(), m.data().clone(), 0).unwrap();
        let bound = <W as Monad<W>>::bind(m.clone(), |_| bare.clone());
        assert_eq!(bound, m, "bind for {}", case.label);

        let first = |x: f64| move |_: f64| x;
        let applied = <W as Applicative<W>>::apply(<W as Functor<W>>::fmap(m.clone(), first), bare);
        assert_eq!(applied, m, "apply for {}", case.label);
    }
}
