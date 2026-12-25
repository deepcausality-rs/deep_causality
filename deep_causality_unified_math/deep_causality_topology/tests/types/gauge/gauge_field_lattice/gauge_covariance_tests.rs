/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Gauge covariance and invariance on random non-abelian fields.
//!
//! Under `U_μ(n) → Ω(n) U_μ(n) Ω†(n+μ̂)` a path-ordered product from `n` to `m` becomes
//! `Ω(n) · Ω†(m)`. A product with a wrong order, a missing dagger or a wrong site breaks that for
//! a non-abelian group.

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    ActionCoeffs, FlowMethod, FlowParams, GaugeGroup, LatticeCell, LatticeComplex,
    LatticeGaugeField, LinkVariable, SU2, SU3, SmearingParams, U1,
};
use std::sync::Arc;

type Link<G> = LinkVariable<G, Complex<f64>, f64>;
type Field<G, const D: usize> = LatticeGaugeField<G, D, Complex<f64>, f64>;

const TOL: f64 = 1e-11;

fn random_field<G: GaugeGroup, const D: usize>(
    lattice: LatticeComplex<D, f64>,
    seed: u64,
) -> Field<G, D> {
    Field::try_random(Arc::new(lattice), 2.3, &mut Xoshiro256::from_seed(seed))
        .expect("a random field")
}

/// A random group element per site, addressed by the site.
struct Gauge<G: GaugeGroup, const D: usize> {
    shape: [usize; D],
    omega: Vec<Link<G>>,
}

impl<G: GaugeGroup, const D: usize> Gauge<G, D> {
    fn random(shape: [usize; D], seed: u64) -> Self {
        let mut rng = Xoshiro256::from_seed(seed);
        let sites: usize = shape.iter().product();
        let omega = (0..sites)
            .map(|_| Link::try_random(&mut rng).expect("a random element"))
            .collect();
        Self { shape, omega }
    }

    fn at(&self, site: &[usize; D]) -> &Link<G> {
        let offset = (0..D).fold(0, |acc, d| acc * self.shape[d] + site[d]);
        &self.omega[offset]
    }

    /// Ω(from) · path · Ω†(to).
    fn conjugate(&self, from: &[usize; D], path: &Link<G>, to: &[usize; D]) -> Link<G> {
        self.at(from).mul(path).mul(&self.at(to).dagger())
    }

    fn next(&self, site: &[usize; D], mu: usize) -> [usize; D] {
        let mut next = *site;
        next[mu] = (next[mu] + 1) % self.shape[mu];
        next
    }
}

fn assert_links_close<G: GaugeGroup>(got: &Link<G>, want: &Link<G>, what: &str) {
    for (a, b) in got.as_slice().iter().zip(want.as_slice()) {
        assert!((*a - *b).norm() < TOL, "{what}: {a} against {b}");
    }
}

fn assert_fields_close<G: GaugeGroup, const D: usize>(got: &Field<G, D>, want: &Field<G, D>) {
    assert_eq!(got.num_links(), want.num_links());
    for (edge, link) in want.iter_links() {
        let other = got.link(&edge).expect("the same edges");
        assert_links_close(other, link, &format!("{edge:?}"));
    }
}

fn axis(edge: &LatticeCell<3>) -> usize {
    edge.orientation().trailing_zeros() as usize
}

fn assert_covariant<G: GaugeGroup>(periodic: [bool; 3]) {
    let shape = [3, 2, 4];
    let lattice = || LatticeComplex::new(shape, periodic);
    let field = random_field::<G, 3>(lattice(), 5);
    let gauge = Gauge::<G, 3>::random(shape, 6);
    let mut moved = field.clone();
    moved.gauge_transform(|site| gauge.at(site).clone());

    // Links, and the open paths that the staples are: from n+μ̂ back to n.
    for (edge, link) in field.iter_links() {
        let (site, mu) = (*edge.position(), axis(&edge));
        let end = gauge.next(&site, mu);
        assert_links_close(
            moved.link(&edge).expect("the same edges"),
            &gauge.conjugate(&site, link, &end),
            "link",
        );
        assert_links_close(
            &moved.try_staple(&edge).expect("an edge"),
            &gauge.conjugate(&end, &field.try_staple(&edge).expect("an edge"), &site),
            "staple",
        );
    }

    // Closed loops at their base site.
    let mut loops = 0;
    for site in field.link_cells().iter().map(|edge| *edge.position()) {
        for (mu, nu) in [(0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)] {
            if let Ok(plaquette) = field.try_plaquette(&site, mu, nu) {
                loops += 1;
                assert_links_close(
                    &moved.try_plaquette(&site, mu, nu).expect("the same sites"),
                    &gauge.conjugate(&site, &plaquette, &site),
                    "plaquette",
                );
                assert_links_close(
                    &moved.try_field_strength(&site, mu, nu).expect("as above"),
                    &gauge.conjugate(
                        &site,
                        &field.try_field_strength(&site, mu, nu).expect("as above"),
                        &site,
                    ),
                    "field strength",
                );
            }
            if let Ok(rectangle) = field.try_rectangle(&site, mu, nu) {
                assert_links_close(
                    &moved.try_rectangle(&site, mu, nu).expect("the same sites"),
                    &gauge.conjugate(&site, &rectangle, &site),
                    "rectangle",
                );
            }
        }
    }
    assert!(loops > 0);

    // Scalars.
    let coeffs = ActionCoeffs::try_symanzik().expect("coefficients");
    for (a, b) in [
        (field.try_wilson_action(), moved.try_wilson_action()),
        (field.try_average_plaquette(), moved.try_average_plaquette()),
        (field.try_energy_density(), moved.try_energy_density()),
        (
            field.try_improved_action(&coeffs),
            moved.try_improved_action(&coeffs),
        ),
    ] {
        let (a, b) = (a.expect("a sum"), b.expect("a sum"));
        assert!(a.abs() > 1e-3, "the fixture has a non-trivial value");
        assert!((a - b).abs() < TOL * 100.0, "{a} against {b}");
    }

    // Smearing and flow commute with the transformation.
    let smearing = SmearingParams {
        alpha: 0.3,
        n_steps: 2,
    };
    let mut smeared = field.try_smear(&smearing).expect("smearing");
    smeared.gauge_transform(|site| gauge.at(site).clone());
    assert_fields_close(&moved.try_smear(&smearing).expect("smearing"), &smeared);

    for method in [FlowMethod::Euler, FlowMethod::RungeKutta3] {
        let params = FlowParams {
            epsilon: 0.02,
            t_max: 0.05,
            method,
        };
        let mut flowed = field.try_flow(&params).expect("flow");
        flowed.gauge_transform(|site| gauge.at(site).clone());
        assert_fields_close(&moved.try_flow(&params).expect("flow"), &flowed);
    }
}

#[test]
fn test_covariance_on_a_periodic_lattice() {
    assert_covariant::<U1>([true; 3]);
    assert_covariant::<SU2>([true; 3]);
    assert_covariant::<SU3>([true; 3]);
}

#[test]
fn test_covariance_on_open_lattices() {
    assert_covariant::<SU3>([false; 3]);
    assert_covariant::<SU2>([true, false, true]);
    assert_covariant::<SU2>([false, true, false]);
}

#[test]
fn test_loop_observables_are_gauge_invariant() {
    let field = random_field::<SU3, 3>(LatticeComplex::torus([3, 2, 4]), 8);
    let mut moved = field.clone();
    moved
        .try_random_gauge_transform(&mut Xoshiro256::from_seed(9))
        .expect("a random transformation");

    // The transformation moves the links and keeps them in the group.
    let edge = LatticeCell::edge([0, 0, 0], 0);
    let (old, new) = (field.link(&edge).unwrap(), moved.link(&edge).unwrap());
    assert!((old.as_slice()[0] - new.as_slice()[0]).norm() > 1e-3);
    assert_links_close(&new.dagger().mul(new), &Link::identity(), "unitarity");

    for (r_dir, t_dir, r, t) in [(0, 1, 2, 1), (2, 0, 3, 2), (1, 2, 1, 3), (0, 2, 4, 5)] {
        let a = field.try_wilson_loop(&[1, 1, 3], r_dir, t_dir, r, t);
        let b = moved.try_wilson_loop(&[1, 1, 3], r_dir, t_dir, r, t);
        assert!((a.unwrap() - b.unwrap()).abs() < TOL, "W({r},{t})");
    }
    for dir in 0..3 {
        let a = field.try_polyakov_loop(&[2, 0, 1], dir).unwrap();
        let b = moved.try_polyakov_loop(&[2, 0, 1], dir).unwrap();
        assert!((a - b).abs() < TOL, "P along {dir}");
        let a = field.try_average_polyakov_loop(dir).unwrap();
        let b = moved.try_average_polyakov_loop(dir).unwrap();
        assert!((a - b).abs() < TOL, "<P> along {dir}");
    }
}

/// The three loop functions agree on the loops they share.
#[test]
fn test_wilson_loop_agrees_with_plaquette_and_rectangle() {
    let field = random_field::<SU3, 3>(LatticeComplex::torus([3, 2, 4]), 10);
    for site in [[0, 0, 0], [2, 1, 3], [1, 0, 2]] {
        for (mu, nu) in [(0, 1), (1, 0), (2, 0), (1, 2)] {
            let plaquette = field.try_plaquette(&site, mu, nu).unwrap().re_trace() / 3.0;
            let unit = field.try_wilson_loop(&site, mu, nu, 1, 1).unwrap();
            assert!((plaquette - unit).abs() < TOL);
            let rectangle = field.try_rectangle(&site, mu, nu).unwrap().re_trace() / 3.0;
            let long = field.try_wilson_loop(&site, mu, nu, 1, 2).unwrap();
            assert!((rectangle - long).abs() < TOL);
        }
    }
}

#[test]
fn test_topological_charge_is_gauge_invariant() {
    let field = random_field::<SU2, 4>(LatticeComplex::torus([2, 3, 2, 3]), 11);
    let mut moved = field.clone();
    moved
        .try_random_gauge_transform(&mut Xoshiro256::from_seed(12))
        .expect("a random transformation");
    let (a, b) = (
        field.try_topological_charge().unwrap(),
        moved.try_topological_charge().unwrap(),
    );
    assert!(a.abs() > 1e-3, "the fixture carries charge density");
    assert!((a - b).abs() < TOL, "{a} against {b}");
}

/// The local action change is the difference of the global action, for every link.
#[test]
fn test_local_action_change_is_the_global_difference() {
    fn check<G: GaugeGroup>(lattice: LatticeComplex<3, f64>, seed: u64) {
        let field = random_field::<G, 3>(lattice, seed);
        let before = field.try_wilson_action().unwrap();
        let mut rng = Xoshiro256::from_seed(seed + 1);
        for edge in field.link_cells() {
            let proposal = Link::<G>::try_random(&mut rng).unwrap();
            let local = field.try_local_action_change(&edge, &proposal).unwrap();
            let mut changed = field.clone();
            changed.set_link(edge.clone(), proposal);
            let global = changed.try_wilson_action().unwrap() - before;
            assert!(
                (local - global).abs() < 1e-10,
                "{} {edge:?}: {local} against {global}",
                G::name()
            );
        }
    }
    check::<U1>(LatticeComplex::torus([3, 2, 4]), 13);
    check::<SU2>(LatticeComplex::torus([3, 2, 4]), 14);
    check::<SU3>(LatticeComplex::new([3, 2, 4], [false, true, false]), 15);
    // On an axis of length one a link bounds the same plaquette twice.
    check::<U1>(LatticeComplex::torus([1, 3, 2]), 16);
    check::<SU3>(LatticeComplex::torus([3, 1, 2]), 17);
    check::<SU3>(LatticeComplex::torus([1, 1, 3]), 18);
    check::<SU2>(LatticeComplex::new([1, 3, 2], [false, true, true]), 19);
}
