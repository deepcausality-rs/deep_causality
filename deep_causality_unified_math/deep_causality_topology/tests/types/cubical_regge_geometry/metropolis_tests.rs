/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `CubicalReggeGeometry::metropolis_update` — Phase R6.4 + R6.5.
//!
//! Covers:
//! - Single steps: the reported action change, the length buffer after an accepted
//!   and after a rejected step, and the reason of a rejection.
//! - The chain: its stationary distribution is `exp(−β·S)`.
//! - The Hodge ⋆ memo is dropped when a step changes a length.

use deep_causality_stats::Xoshiro256;
use deep_causality_topology::utils_tests::open_cube_3;
use deep_causality_topology::{
    AcceptReject, ChainComplex, CubicalReggeGeometry, HasHodgeStar, LatticeComplex, RejectReason,
};

/// Build a 3D PerEdge geometry with all edges initialised to `length`.
fn build_per_edge_3d(num_edges: usize, length: f64) -> CubicalReggeGeometry<3, f64> {
    CubicalReggeGeometry::<3, f64>::from_edge_lengths(vec![length; num_edges])
}

fn lengths_of<const D: usize>(geom: &CubicalReggeGeometry<D, f64>) -> Vec<f64> {
    geom.edge_lengths().expect("PerEdge geometry").to_vec()
}

/// Every outcome is checked against the action itself: the reported change is the change of the
/// action, an accepted step writes exactly the proposed length, a rejected one writes nothing, and
/// a step downhill is never rejected.
fn assert_steps_follow_the_action<const D: usize>(lattice: LatticeComplex<D, f64>, steps: usize) {
    let num_edges = lattice.num_cells(1);
    let lengths = (0..num_edges).map(|i| 1.0 + 0.1 * (i % 7) as f64).collect();
    let mut geom = CubicalReggeGeometry::<D, f64>::from_edge_lengths(lengths);
    let mut rng = Xoshiro256::from_seed(17);
    let beta = 0.3;
    let (mut accepted, mut uphill, mut refused, mut non_positive) = (0, 0, 0, 0);

    for _ in 0..steps {
        let before = lengths_of(&geom);
        let action = geom.regge_action(&lattice);
        let moved = |edge: usize, length: f64| {
            let mut after = before.clone();
            after[edge] = length;
            after
        };
        let change = |edge: usize, length: f64| {
            CubicalReggeGeometry::<D, f64>::from_edge_lengths(moved(edge, length))
                .regge_action(&lattice)
                - action
        };
        match geom.metropolis_update(&lattice, &mut rng, 0.8, beta) {
            AcceptReject::Accepted {
                edge,
                proposed_length,
                delta_action,
            } => {
                accepted += 1;
                uphill += usize::from(delta_action > 0.0);
                assert!((delta_action - change(edge, proposed_length)).abs() < 1e-9);
                assert_eq!(lengths_of(&geom), moved(edge, proposed_length));
            }
            AcceptReject::Rejected {
                edge,
                proposed_length,
                reason,
            } => {
                assert_eq!(lengths_of(&geom), before);
                match reason {
                    RejectReason::NonPositiveLength => {
                        non_positive += 1;
                        assert!(proposed_length <= 0.0);
                    }
                    RejectReason::Probabilistic {
                        delta_action,
                        threshold,
                    } => {
                        refused += 1;
                        assert!(delta_action > 0.0, "a downhill step was rejected");
                        assert!((delta_action - change(edge, proposed_length)).abs() < 1e-9);
                        assert!((threshold - (-beta * delta_action).exp()).abs() < 1e-12);
                    }
                }
            }
        }
    }
    assert!(
        accepted > 10 && uphill > 5 && refused > 5 && non_positive > 0,
        "{accepted} accepted, {uphill} uphill, {refused} refused, {non_positive} non-positive"
    );
}

#[test]
fn steps_follow_the_action_3d() {
    assert_steps_follow_the_action(LatticeComplex::<3, f64>::open([2, 3, 2]), 300);
}

#[test]
fn steps_follow_the_action_4d() {
    assert_steps_follow_the_action(LatticeComplex::<4, f64>::open([2, 2, 2, 3]), 200);
}

/// On a single cube every edge has the deficit 3π/2, so the action is `3π/2 · Σ L` and the
/// distribution `exp(−β·S)` makes each length exponential with rate `β·3π/2`. With the rate set to
/// one, the mean is 1 and the mean square is 2.
#[test]
fn the_chain_samples_the_boltzmann_distribution() {
    let lattice = LatticeComplex::<3, f64>::open([2, 2, 2]);
    let num_edges = lattice.num_cells(1);
    let mut geom = build_per_edge_3d(num_edges, 1.0);
    let mut rng = Xoshiro256::from_seed(4);
    let beta = 2.0 / (3.0 * std::f64::consts::PI);

    let (burn_in, steps) = (2_000, 120_000);
    let (mut sum, mut squares, mut samples) = (0.0, 0.0, 0.0);
    let mut per_edge = vec![0.0; num_edges];
    for step in 0..burn_in + steps {
        let _ = geom.metropolis_update(&lattice, &mut rng, 1.5, beta);
        if step >= burn_in && step % num_edges == 0 {
            for (total, l) in per_edge.iter_mut().zip(lengths_of(&geom)) {
                *total += l;
                sum += l;
                squares += l * l;
                samples += 1.0;
            }
        }
    }
    // 120 000 samples with a correlation time near 5 leave a standard error of about 0.7 % on
    // the mean and 3 % on the mean square; a single edge has √12 times the error on its mean.
    let mean = sum / samples;
    let mean_square = squares / samples;
    assert!((mean - 1.0).abs() < 0.03, "mean {mean}");
    assert!((mean_square - 2.0).abs() < 0.2, "mean square {mean_square}");
    let sweeps = samples / num_edges as f64;
    for (edge, total) in per_edge.iter().enumerate() {
        let mean = total / sweeps;
        assert!((mean - 1.0).abs() < 0.12, "edge {edge}: mean {mean}");
    }
}

/// An accepted step changes the metric, so the star served afterwards is that of the new lengths.
#[test]
fn an_accepted_step_refreshes_the_hodge_star() {
    let lattice = open_cube_3();
    let mut geom = build_per_edge_3d(lattice.num_cells(1), 1.0);
    let mut rng = Xoshiro256::from_seed(8);
    let warm = geom.hodge_star_matrix(&lattice, 1).unwrap().into_owned();
    while !matches!(
        geom.metropolis_update(&lattice, &mut rng, 0.1, 0.1),
        AcceptReject::Accepted { .. }
    ) {}
    let fresh = CubicalReggeGeometry::<3, f64>::from_edge_lengths(lengths_of(&geom));
    let star = geom.hodge_star_matrix(&lattice, 1).unwrap();
    assert_ne!(star.values(), warm.values());
    assert_eq!(
        star.values(),
        fresh.hodge_star_matrix(&lattice, 1).unwrap().values()
    );
}
