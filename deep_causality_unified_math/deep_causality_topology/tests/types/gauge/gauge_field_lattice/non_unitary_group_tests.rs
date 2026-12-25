/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! SO(3,1) and SE(3) are not unitary: no operation returns an SU(4) element in their place or
//! takes `U†` for the inverse of their links.

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    ActionCoeffs, FlowMethod, FlowParams, GaugeGroup, LatticeCell, LatticeComplex,
    LatticeGaugeField, LinkVariable, SE3, SO3_1, SmearingParams,
};
use std::fmt::{Debug, Display};
use std::sync::Arc;

type Link<G> = LinkVariable<G, Complex<f64>, f64>;
type Field<G> = LatticeGaugeField<G, 2, Complex<f64>, f64>;

fn link<G: GaugeGroup>(rows: [f64; 16]) -> Link<G> {
    LinkVariable::try_from_matrix(rows.map(|x| Complex::new(x, 0.0)).to_vec()).expect("4x4")
}

/// The boost along the first spatial axis with `cosh = 5/4`, `sinh = 3/4`.
#[rustfmt::skip]
fn boost() -> Link<SO3_1> {
    link([
        1.25, 0.75, 0.0, 0.0,
        0.75, 1.25, 0.0, 0.0,
        0.0,  0.0,  1.0, 0.0,
        0.0,  0.0,  0.0, 1.0,
    ])
}

/// The translation by `(2, 0, 0)`.
#[rustfmt::skip]
fn translation() -> Link<SE3> {
    link([
        1.0, 0.0, 0.0, 2.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ])
}

fn assert_refused<G: GaugeGroup, T: Debug, E: Display>(result: Result<T, E>, what: &str) {
    match result {
        Err(e) => {
            let want = format!("{} is not a unitary group", G::name());
            assert!(e.to_string().contains(&want), "{what}: {e}");
        }
        Ok(value) => panic!("{what} accepted {}: {value:?}", G::name()),
    }
}

fn assert_link_operations_refuse<G: GaugeGroup>(element: &Link<G>) {
    let mut rng = Xoshiro256::from_seed(1);
    assert_refused::<G, _, _>(element.project_sun(), "projection");
    assert_refused::<G, _, _>(Link::<G>::try_random(&mut rng), "random link");
    assert_refused::<G, _, _>(Link::<G>::try_from_phase(0.5), "phase link");
}

fn assert_lattice_operations_refuse<G: GaugeGroup>(element: &Link<G>) {
    let lattice = Arc::new(LatticeComplex::torus([3, 3]));
    let mut rng = Xoshiro256::from_seed(2);
    let edge = LatticeCell::edge([1, 1], 0);
    let mut field = Field::<G>::identity(lattice.clone(), 2.0);
    field.set_link(edge.clone(), element.clone());

    let hot = Field::<G>::try_random(lattice, 2.0, &mut rng);
    assert_refused::<G, _, _>(hot, "random field");
    let update = field.try_metropolis_update(&edge, 0.1, &mut rng);
    assert_refused::<G, _, _>(update, "Metropolis update");
    let sweep = field.try_metropolis_sweep(0.1, &mut rng);
    assert_refused::<G, _, _>(sweep, "Metropolis sweep");
    let transform = field.try_random_gauge_transform(&mut rng);
    assert_refused::<G, _, _>(transform, "random gauge transformation");
    assert_eq!(field.link(&edge), Some(element), "the field is unchanged");

    for method in [FlowMethod::Euler, FlowMethod::RungeKutta3] {
        let params = FlowParams {
            epsilon: 0.01,
            t_max: 0.02,
            method,
        };
        assert_refused::<G, _, _>(field.try_flow(&params), "flow");
        assert_refused::<G, _, _>(field.try_find_t0(&params), "t0");
    }
    let smeared = field.try_smear(&SmearingParams::ape_default());
    assert_refused::<G, _, _>(smeared, "smearing");

    let site = [1, 1];
    assert_refused::<G, _, _>(field.try_field_strength(&site, 0, 1), "field strength");
    assert_refused::<G, _, _>(field.try_plaquette(&site, 0, 1), "plaquette");
    assert_refused::<G, _, _>(field.try_rectangle(&site, 0, 1), "rectangle");
    assert_refused::<G, _, _>(field.try_wilson_loop(&site, 0, 1, 2, 2), "Wilson loop");
    assert_refused::<G, _, _>(field.try_staple(&edge), "staple");
    assert_refused::<G, _, _>(
        field.try_local_action_change(&edge, element),
        "action change",
    );
    assert_refused::<G, _, _>(field.try_wilson_action(), "Wilson action");
    let coeffs = ActionCoeffs::try_symanzik().expect("coefficients");
    assert_refused::<G, _, _>(field.try_improved_action(&coeffs), "improved action");
}

#[test]
fn test_link_operations_refuse_the_lorentz_and_euclidean_groups() {
    assert_link_operations_refuse(&boost());
    assert_link_operations_refuse(&translation());
}

#[test]
fn test_lattice_operations_refuse_the_lorentz_and_euclidean_groups() {
    assert_lattice_operations_refuse(&boost());
    assert_lattice_operations_refuse(&translation());
}

/// The Polyakov loop multiplies links along one direction and takes no inverse, so it is defined
/// for every group: three boosts of rapidity `ln 2` have the trace `2 cosh(3 ln 2) + 2`.
#[test]
fn test_polyakov_loop_of_boosts() {
    let mut field = Field::<SO3_1>::identity(Arc::new(LatticeComplex::torus([3, 3])), 2.0);
    for x in 0..3 {
        field.set_link(LatticeCell::edge([x, 0], 0), boost());
    }
    let got = field
        .try_polyakov_loop(&[0, 0], 0)
        .expect("a periodic axis");
    let want = (8.0 + 1.0 / 8.0 + 2.0) / 4.0;
    assert!((got - want).abs() < 1e-14, "{got} against {want}");
}
