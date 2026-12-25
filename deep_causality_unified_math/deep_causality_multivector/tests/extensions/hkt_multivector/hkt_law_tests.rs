/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Categorical laws for `CausalMultiVectorWitness`, and the reason it has no `Monad`.
//!
//! A `CausalMultiVector` holds exactly `2^dim` coefficients, with `dim` coming from its `Metric`,
//! so the metric fixes the length. A `bind(m, pure)` would carry the metric of `pure`, `Euclidean(0)`,
//! next to the 16 coefficients of a `Minkowski(4)` input, a value `CausalMultiVector::new` rejects.
//! These tests pin what the implemented instances guarantee.

use deep_causality_haft::{Applicative, CoMonad, Foldable, Functor, Pure};
use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiVector, CausalMultiVectorWitness as W};

/// A deterministic generator, so a counterexample is reproducible from its seed.
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 11
    }
    fn scalar(&mut self, mag: f64) -> f64 {
        (self.next() % 1_000_001) as f64 / 1_000_000.0 * 2.0 * mag - mag
    }
}

/// The metrics under test, each paired with the coefficient count its algebra admits.
fn metrics() -> Vec<(Metric, usize)> {
    vec![
        (Metric::Euclidean(0), 1),
        (Metric::Euclidean(1), 2),
        (Metric::Euclidean(2), 4),
        (Metric::Euclidean(3), 8),
        (Metric::Minkowski(4), 16),
    ]
}

fn sample(metric: Metric, len: usize, rng: &mut Rng) -> CausalMultiVector<f64> {
    let data: Vec<f64> = (0..len).map(|_| rng.scalar(5.0)).collect();
    CausalMultiVector::new(data, metric).expect("generator must build a well-formed multivector")
}

fn close(a: &CausalMultiVector<f64>, b: &CausalMultiVector<f64>) -> bool {
    a.metric() == b.metric()
        && a.data().len() == b.data().len()
        && a.data()
            .iter()
            .zip(b.data())
            .all(|(x, y)| (x - y).abs() < 1e-9)
}

/// Slope and offset of one affine map per blade.
fn affine_maps(metric: Metric, len: usize, rng: &mut Rng) -> CausalMultiVector<(f64, f64)> {
    let data = (0..len)
        .map(|_| (rng.scalar(3.0), rng.scalar(3.0)))
        .collect();
    CausalMultiVector::new(data, metric).expect("one map per blade")
}

fn affine((slope, offset): (f64, f64)) -> impl Fn(f64) -> f64 {
    move |x| slope * x + offset
}

#[test]
fn functor_identity_preserves_the_metric() {
    let mut rng = Rng::new(0x11);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let mapped = <W as Functor<W>>::fmap(v.clone(), |x| x);
        assert!(
            close(&mapped, &v),
            "fmap(id, v) != v for {metric:?}: metric {:?} -> {:?}",
            v.metric(),
            mapped.metric()
        );
    }
}

#[test]
fn functor_composition() {
    let mut rng = Rng::new(0x22);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let (p, q) = (rng.scalar(3.0), rng.scalar(3.0));
        let f = move |x: f64| x * p;
        let g = move |x: f64| x + q;

        let lhs = <W as Functor<W>>::fmap(<W as Functor<W>>::fmap(v.clone(), f), g);
        let rhs = <W as Functor<W>>::fmap(v, move |x| g(f(x)));
        assert!(
            close(&lhs, &rhs),
            "fmap(g) . fmap(f) != fmap(g . f) for {metric:?}"
        );
    }
}

#[test]
fn fmap_result_is_a_well_formed_multivector() {
    // The invariant `CausalMultiVector::new` enforces: 2^dim coefficients.
    let mut rng = Rng::new(0x33);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let mapped = <W as Functor<W>>::fmap(v, |x| x * 2.0);
        // The metric must come from the INPUT. Re-validating the output against its own metric
        // asks whether the value is consistent with itself, which it is by construction: an
        // `fmap` that halved the coefficient count *and* rewrote the metric to match would pass.
        assert_eq!(
            mapped.metric(),
            metric,
            "fmap changed the algebra for {metric:?}"
        );
        assert_eq!(
            mapped.data().len(),
            len,
            "fmap changed the coefficient count for {metric:?}"
        );
        assert!(
            CausalMultiVector::new(mapped.data().clone(), metric).is_ok(),
            "fmap produced a multivector the constructor rejects for {metric:?}"
        );
    }
}

#[test]
fn pure_builds_the_scalar_algebra_and_is_well_formed() {
    // `pure` names the one metric it can without inventing geometry: Cl(0), whose algebra has a
    // single coefficient. That value is well formed, which is why `Pure` survives while `Monad`
    // does not.
    let p = <W as Pure<W>>::pure(7.0f64);
    assert_eq!(p.metric().dimension(), 0);
    assert_eq!(p.data().len(), 1);
    assert!(CausalMultiVector::new(p.data().clone(), p.metric()).is_ok());
}

#[test]
fn applicative_identity() {
    // apply(pure(id), v) == v. `apply` broadcasts a single function and takes the metric from the
    // argument, so the law holds even though `pure` carries Cl(0).
    let mut rng = Rng::new(0x44);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let idf: fn(f64) -> f64 = |x| x;
        let out = <W as Applicative<W>>::apply(<W as Pure<W>>::pure(idf), v.clone());
        assert!(close(&out, &v), "apply(pure(id), v) != v for {metric:?}");
    }
}

#[test]
fn applicative_homomorphism() {
    // apply(pure(f), pure(x)) == pure(f(x))
    let mut rng = Rng::new(0x55);
    for _ in 0..32 {
        let x = rng.scalar(9.0);
        let f: fn(f64) -> f64 = |v| v * 3.0 - 1.0;
        let lhs = <W as Applicative<W>>::apply(<W as Pure<W>>::pure(f), <W as Pure<W>>::pure(x));
        let rhs = <W as Pure<W>>::pure(f(x));
        assert!(
            close(&lhs, &rhs),
            "apply(pure(f), pure(x)) != pure(f(x)) for x={x}"
        );
    }
}

#[test]
fn applicative_interchange() {
    // apply(u, pure(y)) == apply(pure(|f| f(y)), u)
    let mut rng = Rng::new(0x88);
    for (metric, len) in metrics() {
        let u = affine_maps(metric, len, &mut rng);
        let y = rng.scalar(9.0);
        let lhs =
            <W as Applicative<W>>::apply(<W as Functor<W>>::fmap(u.clone(), affine), W::pure(y));
        let rhs = <W as Applicative<W>>::apply(W::pure(move |c| affine(c)(y)), u);
        assert_eq!(lhs, rhs, "interchange fails for {metric:?}");
        assert_eq!(lhs.metric(), metric);
        assert_eq!(lhs.data().len(), len);
    }
}

#[test]
fn applicative_composition() {
    // apply(apply(apply(pure(compose), u), v), w) == apply(u, apply(v, w)), with each operand
    // either a full multivector or a broadcast single coefficient.
    let mut rng = Rng::new(0x99);
    let scalar = (Metric::Euclidean(0), 1);
    for full in metrics() {
        for mask in 0..8 {
            let [u_size, v_size, w_size] =
                [1, 2, 4].map(|bit| if mask & bit == 0 { full } else { scalar });
            let u = affine_maps(u_size.0, u_size.1, &mut rng);
            let v = affine_maps(v_size.0, v_size.1, &mut rng);
            let w = sample(w_size.0, w_size.1, &mut rng);

            let compose =
                |f: (f64, f64)| move |g: (f64, f64)| move |x: f64| affine(f)(affine(g)(x));
            let composed = <W as Applicative<W>>::apply(W::pure(compose), u.clone());
            let composed = <W as Applicative<W>>::apply(composed, v.clone());
            let lhs = <W as Applicative<W>>::apply(composed, w.clone());

            let inner = <W as Applicative<W>>::apply(<W as Functor<W>>::fmap(v, affine), w);
            let rhs = <W as Applicative<W>>::apply(<W as Functor<W>>::fmap(u, affine), inner);
            assert_eq!(lhs, rhs, "composition fails for {full:?}, mask {mask}");
        }
    }
}

#[test]
fn comonad_left_identity() {
    // extend(w, extract) == w
    let mut rng = Rng::new(0x66);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let out = <W as CoMonad<W>>::extend(&v, |w: &CausalMultiVector<f64>| {
            <W as CoMonad<W>>::extract(w)
        });
        assert!(close(&out, &v), "extend(w, extract) != w for {metric:?}");
    }
}

/// A function of a whole focus that depends on the position of its coefficients.
fn observe(w: &CausalMultiVector<f64>) -> f64 {
    let c = w.data();
    2.0 * c[0] - c[1 % c.len()] + 3.0 * c[c.len() - 1]
}

#[test]
fn comonad_extract_after_extend_is_the_function() {
    // extract(extend(w, f)) == f(w)
    let mut rng = Rng::new(0xAA);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let extended = <W as CoMonad<W>>::extend(&v, observe);
        assert_eq!(<W as CoMonad<W>>::extract(&extended), observe(&v));
    }
}

#[test]
fn comonad_extend_is_associative() {
    // extend(extend(w, f), g) == extend(w, |x| g(extend(x, f)))
    let mut rng = Rng::new(0xBB);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        let g = |w: &CausalMultiVector<f64>| w.data()[0] + 5.0 * w.data()[len / 2];
        let lhs = <W as CoMonad<W>>::extend(&<W as CoMonad<W>>::extend(&v, observe), g);
        let rhs = <W as CoMonad<W>>::extend(&v, |x: &CausalMultiVector<f64>| {
            g(&<W as CoMonad<W>>::extend(x, observe))
        });
        assert_eq!(lhs, rhs, "extend is not associative for {metric:?}");
    }
}

#[test]
fn foldable_visits_every_coefficient() {
    let mut rng = Rng::new(0x77);
    for (metric, len) in metrics() {
        let v = sample(metric, len, &mut rng);
        // A sum is invariant under reordering and under visiting a coefficient twice while
        // skipping another of equal value. Record the traversal instead.
        let expected: Vec<f64> = v.data().clone();
        let visited = <W as Foldable<W>>::fold(v, Vec::new(), |mut acc, x| {
            acc.push(x);
            acc
        });
        assert_eq!(
            visited, expected,
            "fold visited the coefficients out of order for {metric:?}"
        );
    }
}
