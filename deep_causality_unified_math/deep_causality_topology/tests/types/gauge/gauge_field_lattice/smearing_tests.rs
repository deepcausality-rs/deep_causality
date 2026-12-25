/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! APE smearing of a field with one non-trivial link, and of a constant-flux field.
//!
//! With every link 1 except `U_0(n) = e^{iθ}`, each staple sum is a sum of phases that can be read
//! off the lattice, and smearing returns the phase of the weighted average.

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    LatticeCell, LatticeComplex, LatticeGaugeField, LinkVariable, SU3, SmearingParams, U1,
};
use std::sync::Arc;

type Field<const D: usize> = LatticeGaugeField<U1, D, Complex<f64>, f64>;

const THETA: f64 = 0.8;
const ALPHA: f64 = 0.35;

fn smear_once<const D: usize>(field: &Field<D>) -> Field<D> {
    field
        .try_smear(&SmearingParams {
            alpha: ALPHA,
            n_steps: 1,
        })
        .expect("smearing")
}

fn angle<const D: usize>(field: &Field<D>, site: [usize; D], mu: usize) -> f64 {
    let z = field
        .link(&LatticeCell::edge(site, mu))
        .expect("a link")
        .as_slice()[0];
    z.im.atan2(z.re)
}

/// The angle of `(1 - w) + w e^{iθ}`.
fn mixed_angle(w: f64) -> f64 {
    (w * THETA.sin()).atan2(1.0 - w + w * THETA.cos())
}

fn assert_single_link_smearing<const D: usize>() {
    let mut field = Field::<D>::identity(Arc::new(LatticeComplex::torus([4; D])), 1.0);
    let site = [1; D];
    field.set_link(LatticeCell::edge(site, 0), LinkVariable::from_phase(THETA));
    let smeared = smear_once(&field);
    // Each of the 2(D-1) staples carries this weight.
    let per_staple = ALPHA / (2 * (D - 1)) as f64;

    let check = |site: [usize; D], mu: usize, want: f64| {
        let got = angle(&smeared, site, mu);
        assert!(
            (got - want).abs() < 1e-14,
            "D={D} {site:?} {mu}: {got}, {want}"
        );
    };

    // Every staple of the link itself is 1.
    check(site, 0, mixed_angle(1.0 - ALPHA));
    for nu in 1..D {
        for step in [1, 3] {
            // A parallel link one site away along ν has the link in one staple.
            let mut beside = site;
            beside[nu] = (beside[nu] + step) % 4;
            check(beside, 0, mixed_angle(per_staple));
        }
        // The links along ν at the two ends have it in one staple, from either side.
        check(site, nu, mixed_angle(per_staple));
        let mut end = site;
        end[0] += 1;
        check(end, nu, -mixed_angle(per_staple));
    }
    // Two sites away nothing changes.
    let mut far = site;
    far[1] = 3;
    check(far, 0, 0.0);
}

#[test]
fn test_smearing_weights_each_staple() {
    assert_single_link_smearing::<2>();
    assert_single_link_smearing::<3>();
    assert_single_link_smearing::<4>();
}

/// The two staples of a constant field `F` average to `U cos F`, so the field is a fixed point.
#[test]
fn test_constant_flux_is_a_fixed_point_of_smearing() {
    let (l0, l1) = (4, 5);
    let f = 2.0 * std::f64::consts::PI / (l0 * l1) as f64;
    let mut field = Field::<2>::identity(Arc::new(LatticeComplex::torus([l0, l1])), 1.0);
    for x in 0..l0 {
        for y in 0..l1 {
            field.set_link(
                LatticeCell::edge([x, y], 1),
                LinkVariable::from_phase(f * x as f64),
            );
        }
    }
    for y in 0..l1 {
        field.set_link(
            LatticeCell::edge([l0 - 1, y], 0),
            LinkVariable::from_phase(-f * (l0 * y) as f64),
        );
    }
    let smeared = smear_once(&field);
    for (edge, link) in field.iter_links() {
        let got = smeared.link(&edge).expect("the same edges").as_slice()[0];
        assert!((got - link.as_slice()[0]).norm() < 1e-14, "{edge:?}");
    }
}

#[test]
fn test_smearing_steps_compose() {
    let field = LatticeGaugeField::<SU3, 3, Complex<f64>, f64>::try_random(
        Arc::new(LatticeComplex::torus([2, 3, 2])),
        1.0,
        &mut Xoshiro256::from_seed(41),
    )
    .expect("a random field");
    let smear = |f: &LatticeGaugeField<SU3, 3, Complex<f64>, f64>, n_steps: usize| {
        f.try_smear(&SmearingParams {
            alpha: ALPHA,
            n_steps,
        })
        .expect("smearing")
    };
    let mut stepwise = field.clone();
    for n_steps in 0..4 {
        let at_once = smear(&field, n_steps);
        for (edge, link) in stepwise.iter_links() {
            assert_eq!(at_once.link(&edge), Some(link), "{n_steps} steps, {edge:?}");
        }
        stepwise = smear(&stepwise, 1);
    }
    assert!(stepwise.try_average_plaquette().unwrap() > field.try_average_plaquette().unwrap());
}
