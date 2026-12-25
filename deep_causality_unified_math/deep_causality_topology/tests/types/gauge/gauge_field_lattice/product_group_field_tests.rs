/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Lattice fields of SU(2)×U(1) and of the Standard Model group stay in the group, and every factor
//! evolves on its own.

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    FlowMethod, FlowParams, GaugeGroup, LatticeCell, LatticeComplex, LatticeGaugeField,
    LinkVariable, SU2_U1, SU3_SU2_U1, SmearingParams,
};
use std::sync::Arc;

type Field<G, const D: usize> = LatticeGaugeField<G, D, Complex<f64>, f64>;

fn phase(theta: f64) -> Complex<f64> {
    Complex::new(theta.cos(), theta.sin())
}

fn diagonal<G: GaugeGroup>(angles: &[f64]) -> LinkVariable<G, Complex<f64>, f64> {
    let n = G::matrix_dim();
    let mut link = LinkVariable::identity();
    for (i, angle) in angles.iter().enumerate() {
        link.matrix_mut()[i * n + i] = phase(*angle);
    }
    link
}

/// The determinant of the diagonal block of `link` at `start`: the block in an identity matrix has the
/// same determinant.
fn block_determinant<G: GaugeGroup>(
    link: &LinkVariable<G, Complex<f64>, f64>,
    start: usize,
    size: usize,
) -> Complex<f64> {
    let n = G::matrix_dim();
    let mut alone: LinkVariable<G, Complex<f64>, f64> = LinkVariable::identity();
    for i in start..start + size {
        for j in start..start + size {
            alone.matrix_mut()[i * n + j] = link.as_slice()[i * n + j];
        }
    }
    alone.determinant()
}

/// Every link is unitary and zero outside the diagonal blocks, and every SU(n) block has
/// determinant one.
fn assert_in_the_group<G: GaugeGroup, const D: usize>(field: &Field<G, D>, what: &str) {
    let n = G::matrix_dim();
    let owner: Vec<usize> = G::block_dims()
        .enumerate()
        .flat_map(|(block, size)| vec![block; size])
        .collect();
    for (edge, u) in field.iter_links() {
        let udu = u.dagger().mul(u);
        for at in 0..n * n {
            let (i, j) = (at / n, at % n);
            if owner[i] != owner[j] {
                assert_eq!(u.as_slice()[at].norm(), 0.0, "{what}: {edge:?} [{i},{j}]");
            }
            let want = if i == j { 1.0 } else { 0.0 };
            let error = (udu.as_slice()[at] - Complex::new(want, 0.0)).norm();
            assert!(error < 1e-13, "{what}: U†U[{i},{j}] is off by {error}");
        }
        // Every SU(n) block has determinant one on its own. A U(1) block is a free phase.
        let mut start = 0;
        for size in G::block_dims() {
            if size >= 2 {
                let error = (block_determinant(u, start, size) - Complex::new(1.0, 0.0)).norm();
                assert!(
                    error < 1e-13,
                    "{what}: det of the block at {start} is off by {error}"
                );
            }
            start += size;
        }
    }
}

fn assert_evolution_stays_in_the_group<G: GaugeGroup>(seed: u64) {
    let lattice = Arc::new(LatticeComplex::torus([2, 3, 2]));
    let mut rng = Xoshiro256::from_seed(seed);
    let hot = Field::<G, 3>::try_random(lattice.clone(), 4.0, &mut rng).expect("a random field");
    assert_in_the_group(&hot, "random");

    let smeared = hot
        .try_smear(&SmearingParams {
            alpha: 0.3,
            n_steps: 2,
        })
        .expect("smearing");
    assert_in_the_group(&smeared, "smeared");

    let flowed = hot
        .try_flow(&FlowParams {
            epsilon: 0.02,
            t_max: 0.1,
            method: FlowMethod::RungeKutta3,
        })
        .expect("flow");
    assert_in_the_group(&flowed, "flowed");
    assert!(flowed.try_energy_density().unwrap() < hot.try_energy_density().unwrap());

    // A cold start: every factor moves, the U(1) phase and the SU(n) blocks.
    let mut cold = Field::<G, 3>::identity(lattice, 4.0);
    cold.try_metropolis_sweep(0.3, &mut rng).expect("a sweep");
    assert_in_the_group(&cold, "updated");
    let n = G::matrix_dim();
    let mut start = 0;
    for size in G::block_dims() {
        let moved = cold
            .iter_links()
            .map(|(_, u)| (u.as_slice()[start * n + start] - Complex::new(1.0, 0.0)).norm())
            .fold(0.0, f64::max);
        assert!(moved > 1e-2, "the block at {start} moved by {moved}");
        start += size;
    }

    // Tr F is that of the U(1) block alone.
    let f = hot.try_field_strength(&[0, 0, 0], 0, 1).unwrap();
    let hypercharge = f.as_slice()[n * n - 1];
    assert!(hypercharge.norm() > 1e-3, "the U(1) factor keeps its field");
    assert!((f.trace() - hypercharge).norm() < 1e-14);
}

#[test]
fn test_electroweak_evolution_stays_in_the_group() {
    assert_evolution_stays_in_the_group::<SU2_U1>(51);
}

#[test]
fn test_standard_model_evolution_stays_in_the_group() {
    assert_evolution_stays_in_the_group::<SU3_SU2_U1>(52);
}

/// On a 2D torus of shape `[2, L]` with `θ_1(x) = (-1)^{x_0} φ/2` the flow is `φ̇ = -4 sin φ`, with
/// the solution `tan(φ(t)/2) = tan(φ(0)/2) e^{-4t}`. It holds for the U(1) phase and for
/// `diag(φ, -φ)` in an SU(n) block, each with its own angle.
#[test]
fn test_flow_of_a_product_group_solves_every_factor() {
    // SU(3): (0.9, -0.9, 0), SU(2): (2.0, -2.0), U(1): 1.3.
    let start = [0.9_f64, -0.9, 0.0, 2.0, -2.0, 1.3];
    let field_of = |angles: [f64; 6]| {
        let mut field =
            Field::<SU3_SU2_U1, 2>::identity(Arc::new(LatticeComplex::torus([2, 3])), 1.0);
        for x in 0..2 {
            for y in 0..3 {
                let half = if x == 0 { 0.5 } else { -0.5 };
                let link = diagonal(&angles.map(|angle| half * angle));
                field.set_link(LatticeCell::edge([x, y], 1), link);
            }
        }
        field
    };
    let t = 0.2_f64;
    let want = field_of(start.map(|phi| 2.0 * ((phi / 2.0).tan() * (-4.0 * t).exp()).atan()));

    let flowed = field_of(start)
        .try_flow(&FlowParams {
            epsilon: 0.002,
            t_max: t,
            method: FlowMethod::RungeKutta3,
        })
        .expect("flow");
    for (edge, link) in flowed.iter_links() {
        let want = want.link(&edge).expect("the same edges");
        for (at, (got, want)) in link.as_slice().iter().zip(want.as_slice()).enumerate() {
            assert!((*got - *want).norm() < 1e-6, "{edge:?} entry {at}: {got}");
        }
    }
}
