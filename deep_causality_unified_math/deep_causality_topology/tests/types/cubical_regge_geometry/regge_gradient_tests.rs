/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `CubicalReggeGeometry::regge_gradient` — Phase R6.1 + R6.2 + R6.3.
//!
//! Covers:
//! - Closed-form expectations per dimension (D=2 zero, D=3 deficit, D=4 product rule).
//! - Central finite-difference verification on `PerEdge` geometries.
//! - Equilibrium / stationary-point check for the unit-edge configuration on
//!   periodic (flat) lattices.
//! - Lorentzian gradient is `i ·` Euclidean gradient per Wick-rotation convention.
//! - Locality smoke check.

use deep_causality_topology::utils_tests::{
    open_cube_3, open_square_3, per_edge_uniform_per_axis, periodic_cube_3, unit_geometry,
};
use deep_causality_topology::{ChainComplex, CubicalReggeGeometry, LatticeComplex};

const TOL: f64 = 1e-12;
const FD_TOL: f64 = 1e-5;

// -- D = 2: gradient is zero everywhere -------------------------------------------

#[test]
fn d2_gradient_is_zero_on_open_lattice() {
    let lattice = open_square_3();
    let geom = unit_geometry::<2>();
    let g = geom.regge_gradient(&lattice);
    assert_eq!(g.len(), lattice.num_cells(1));
    for v in &g {
        assert!(
            v.abs() < TOL,
            "D=2 gradient must be zero (vertices have empty product vol), got {v}"
        );
    }
}

#[test]
fn d2_gradient_is_zero_on_periodic_lattice_with_per_edge_metric() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_torus(3);
    let geom = per_edge_uniform_per_axis::<2>(&lattice, [2.0, 3.0]);
    let g = geom.regge_gradient(&lattice);
    for v in &g {
        assert!(v.abs() < TOL);
    }
}

// -- D = 3: gradient entries equal hinge (edge) deficit angles --------------------

#[test]
fn d3_gradient_equals_per_edge_deficit_on_open_cube() {
    let lattice = open_cube_3();
    let geom = unit_geometry::<3>();
    let g = geom.regge_gradient(&lattice);
    assert_eq!(g.len(), lattice.num_cells(1));
    // For D=3, hinges ARE edges (1-cells), vol=L_h, ∂vol/∂L_h = 1, so
    // gradient[h] = deficit_angle(h).
    for (hinge_id, &got) in g.iter().enumerate() {
        let expected = geom.deficit_angle(&lattice, hinge_id);
        assert!(
            (got - expected).abs() < TOL,
            "D=3 gradient[{hinge_id}] = {got} but expected deficit = {expected}"
        );
    }
}

#[test]
fn d3_gradient_is_zero_on_periodic_cube() {
    // Periodic lattice has every hinge interior (4 incident cubes), deficit 0.
    let lattice = periodic_cube_3();
    let geom = unit_geometry::<3>();
    for v in geom.regge_gradient(&lattice) {
        assert!(v.abs() < TOL);
    }
}

// -- Central finite-difference verification (R6.3.1) ------------------------------

fn build_per_edge_geom_3d_open(lengths: Vec<f64>) -> CubicalReggeGeometry<3, f64> {
    CubicalReggeGeometry::<3, f64>::from_edge_lengths(lengths)
}

#[test]
fn d3_gradient_matches_central_finite_difference_open_cube() {
    let lattice = open_cube_3();
    let num_edges = lattice.num_cells(1);
    // Use distinct, non-trivial lengths so the gradient is non-zero and the
    // finite-difference comparison is meaningful.
    let base: Vec<f64> = (0..num_edges).map(|i| 1.0 + 0.05 * (i as f64)).collect();
    let geom = build_per_edge_geom_3d_open(base.clone());
    let analytic = geom.regge_gradient(&lattice);

    let eps = 1e-6_f64;
    for edge in 0..num_edges {
        let mut lp = base.clone();
        let mut lm = base.clone();
        lp[edge] += eps;
        lm[edge] -= eps;
        let s_plus = build_per_edge_geom_3d_open(lp).regge_action(&lattice);
        let s_minus = build_per_edge_geom_3d_open(lm).regge_action(&lattice);
        let fd = (s_plus - s_minus) / (2.0 * eps);
        // Skip edges with deficit zero — both analytic and FD are zero, the
        // ratio test would be undefined.
        if analytic[edge].abs() < TOL && fd.abs() < TOL {
            continue;
        }
        let abs_err = (analytic[edge] - fd).abs();
        let rel_err = abs_err / fd.abs().max(TOL);
        assert!(
            rel_err < FD_TOL,
            "edge {edge}: analytic = {}, FD = {fd}, rel_err = {rel_err}",
            analytic[edge]
        );
    }
}

// -- Equilibrium / stationary point (R6.3.2) --------------------------------------

#[test]
fn unit_edge_is_stationary_on_periodic_3d() {
    // Periodic 3D: every hinge is interior, deficit 0, gradient is identically 0.
    // The unit-edge configuration is trivially a stationary point — this confirms
    // the gradient correctly reports zero on a flat configuration.
    let lattice = periodic_cube_3();
    let geom = unit_geometry::<3>();
    for v in geom.regge_gradient(&lattice) {
        assert!(v.abs() < TOL);
    }
}

#[test]
fn unit_edge_open_3d_is_not_stationary_at_boundary() {
    // A 3×3×3 open cube has 54 edges. Along each axis the 2 layers of edges sit on
    // a 3×3 cross-section: 4 corners with one incident cube (3π/2), 4 sides with
    // two (π) and one interior edge (0).
    let lattice = open_cube_3();
    let g = unit_geometry::<3>().regge_gradient(&lattice);
    let half_pi = std::f64::consts::FRAC_PI_2;
    let count = |want: f64| g.iter().filter(|v| (**v - want).abs() < TOL).count();
    assert_eq!(count(3.0 * half_pi), 24);
    assert_eq!(count(2.0 * half_pi), 24);
    assert_eq!(count(0.0), 6);
}

// -- Lorentzian gradient is i · Euclidean gradient ---------------------------------

#[test]
fn lorentzian_gradient_is_pure_imaginary_with_im_equal_to_euclidean() {
    let lattice = open_cube_3();
    let euc = unit_geometry::<3>();
    let lor = unit_geometry::<3>()
        .with_timelike_axes([true, false, false])
        .unwrap();
    let g_e = euc.regge_gradient(&lattice);
    let g_l = lor.regge_gradient(&lattice);
    assert_eq!(g_e.len(), g_l.len());
    for (i, (e, l)) in g_e.iter().zip(g_l.iter()).enumerate() {
        assert!(
            l.re.abs() < TOL,
            "edge {i}: Lorentzian re must be zero, got {}",
            l.re
        );
        assert!(
            (l.im - e).abs() < TOL,
            "edge {i}: Lorentzian im {} must equal Euclidean {e}",
            l.im
        );
    }
}

// -- Single-edge gradient equivalence (R6.6.1 optimisation) -----------------------

#[test]
fn single_edge_gradient_agrees_with_full_gradient_open_cube_3d() {
    // R6.6.1 optimisation: `regge_gradient_at_edge(e)` must produce exactly
    // the same value as `regge_gradient()[e]` for every edge `e`, on every
    // geometry tier. This is the load-bearing correctness check that the
    // O(D · 2^D) hot path doesn't drift from the O(num_hinges · 2^D) reference.
    let lattice = open_cube_3();
    let num_edges = lattice.num_cells(1);
    let lens: Vec<f64> = (0..num_edges).map(|i| 1.0 + 0.05 * (i as f64)).collect();
    let geom = build_per_edge_geom_3d_open(lens);
    let full = geom.regge_gradient(&lattice);
    for (e, &expected) in full.iter().enumerate() {
        let single = geom.regge_gradient_at_edge(&lattice, e);
        assert!(
            (single - expected).abs() < TOL,
            "edge {e}: regge_gradient_at_edge = {single}, regge_gradient[e] = {expected}"
        );
    }
}

#[test]
fn single_edge_gradient_agrees_with_full_gradient_open_square_2d() {
    // 2D: both must be identically zero everywhere.
    let lattice = open_square_3();
    let num_edges = lattice.num_cells(1);
    let geom = unit_geometry::<2>();
    let full = geom.regge_gradient(&lattice);
    for (e, &expected) in full.iter().enumerate() {
        let single = geom.regge_gradient_at_edge(&lattice, e);
        assert!((single - expected).abs() < TOL);
        assert_eq!(single, 0.0);
    }
    assert_eq!(num_edges, full.len());
}

#[test]
fn single_edge_gradient_handles_out_of_range_id_gracefully() {
    let lattice = open_cube_3();
    let num_edges = lattice.num_cells(1);
    let geom = unit_geometry::<3>();
    let g = geom.regge_gradient_at_edge(&lattice, num_edges + 100);
    assert_eq!(g, 0.0);
}

#[test]
fn single_edge_gradient_agrees_with_full_gradient_periodic_cube_per_axis() {
    // Periodic 3D with anisotropic per-axis lengths: both must be zero
    // (every hinge is interior, deficit = 0).
    let lattice = periodic_cube_3();
    let num_edges = lattice.num_cells(1);
    let geom = per_edge_uniform_per_axis::<3>(&lattice, [2.0, 3.0, 5.0]);
    let full = geom.regge_gradient(&lattice);
    for (e, &expected) in full.iter().enumerate() {
        let single = geom.regge_gradient_at_edge(&lattice, e);
        assert!((single - expected).abs() < TOL);
    }
    assert_eq!(num_edges, full.len());
}

#[test]
fn lorentzian_single_edge_gradient_matches_full() {
    let lattice = open_cube_3();
    let num_edges = lattice.num_cells(1);
    let lor = unit_geometry::<3>()
        .with_timelike_axes([true, false, false])
        .unwrap();
    let full = lor.regge_gradient(&lattice);
    for (e, expected) in full.iter().enumerate() {
        let single = lor.regge_gradient_at_edge(&lattice, e);
        assert!((single.re - expected.re).abs() < TOL);
        assert!((single.im - expected.im).abs() < TOL);
    }
    assert_eq!(num_edges, full.len());
}

// -- Locality smoke check ---------------------------------------------------------

#[test]
fn d3_gradient_entry_changes_only_when_local_edge_changes() {
    // Perturbing edge 0 must change gradient[0] (since edge 0 is itself a
    // hinge in 3D). Other entries that share no hinge with edge 0 must stay
    // the same. (This is a softer check than a full locality assertion but
    // sufficient to catch non-local cross-coupling regressions.)
    let lattice = open_cube_3();
    let num_edges = lattice.num_cells(1);
    let lens_a = vec![1.0_f64; num_edges];
    let mut lens_b = lens_a.clone();
    lens_b[0] = 2.0;

    let g_a = build_per_edge_geom_3d_open(lens_a).regge_gradient(&lattice);
    let g_b = build_per_edge_geom_3d_open(lens_b).regge_gradient(&lattice);

    // For D=3, hinges ARE edges. gradient[h] = deficit(h) — deficit depends
    // only on incidence (topology), not on edge lengths. So perturbing one
    // edge length must NOT change any gradient entry. This is a sharper
    // locality statement than the soft check above: in 3D the gradient is
    // entirely topology-driven.
    for i in 0..num_edges {
        assert!(
            (g_a[i] - g_b[i]).abs() < TOL,
            "edge {i}: D=3 gradient must not depend on per-edge length perturbation, \
             got Δ = {}",
            g_a[i] - g_b[i]
        );
    }
}

// -- Zero-length edges --------------------------------------------------------------

#[test]
fn zero_length_edges_keep_the_deficit_as_their_gradient_3d() {
    // S = Σ L_h · deficit(h) is linear in every length, so its derivative is the
    // deficit whatever the length is, zero included.
    let lattice = open_cube_3();
    let geom: CubicalReggeGeometry<3, f64> = CubicalReggeGeometry::uniform(0.0);

    let g = geom.regge_gradient(&lattice);

    assert_eq!(g.len(), lattice.num_cells(1));
    for (i, &v) in g.iter().enumerate() {
        assert_eq!(v, geom.deficit_angle(&lattice, i), "entry {i}");
        assert_eq!(v, geom.regge_gradient_at_edge(&lattice, i), "edge {i}");
    }
}

#[test]
fn a_zero_length_edge_has_the_gradient_of_the_action_4d() {
    let lattice = LatticeComplex::<4, f64>::open([2, 2, 2, 2]);
    let num_edges = lattice.num_cells(1);
    let mut lengths: Vec<f64> = (0..num_edges).map(|i| 1.0 + 0.1 * i as f64).collect();
    lengths[0] = 0.0;
    let action = |l: &[f64]| {
        CubicalReggeGeometry::<4, f64>::from_edge_lengths(l.to_vec()).regge_action(&lattice)
    };
    let at_zero = action(&lengths);
    let geom = CubicalReggeGeometry::<4, f64>::from_edge_lengths(lengths.clone());
    lengths[0] = 1.0;
    // The action is affine in one length, so a unit step gives the exact slope.
    let slope = action(&lengths) - at_zero;
    assert!(slope > 1.0, "the edge carries boundary hinges, got {slope}");
    assert!((geom.regge_gradient(&lattice)[0] - slope).abs() < 1e-10);
    assert!((geom.regge_gradient_at_edge(&lattice, 0) - slope).abs() < 1e-10);
}

// -- D ≥ 4: the gradient is the slope of the action -------------------------------

/// Compares both gradient paths with the slope of the action at every edge. The action is affine
/// in each single length, so the difference over a unit step is the derivative up to rounding.
fn assert_gradient_is_the_slope_of_the_action<const D: usize>(lattice: LatticeComplex<D, f64>) {
    let num_edges = lattice.num_cells(1);
    let lengths: Vec<f64> = (0..num_edges)
        .map(|i| 1.0 + 0.37 * ((i * 7) % 11) as f64)
        .collect();
    let geom = CubicalReggeGeometry::<D, f64>::from_edge_lengths(lengths.clone());
    let base = geom.regge_action(&lattice);
    let full = geom.regge_gradient(&lattice);
    assert_eq!(full.len(), num_edges);
    assert!(full.iter().any(|g| g.abs() > 1.0), "the lattice is curved");
    for edge in 0..num_edges {
        let mut moved = lengths.clone();
        moved[edge] += 1.0;
        let slope =
            CubicalReggeGeometry::<D, f64>::from_edge_lengths(moved).regge_action(&lattice) - base;
        assert!(
            (full[edge] - slope).abs() < 1e-9,
            "edge {edge}: gradient {}, slope {slope}",
            full[edge]
        );
        let single = geom.regge_gradient_at_edge(&lattice, edge);
        assert!(
            (single - slope).abs() < 1e-9,
            "edge {edge}: single-edge gradient {single}, slope {slope}"
        );
    }
}

#[test]
fn d4_gradient_is_the_slope_of_the_action_on_an_open_lattice() {
    assert_gradient_is_the_slope_of_the_action(LatticeComplex::<4, f64>::open([2, 3, 2, 3]));
}

#[test]
fn d4_gradient_is_the_slope_of_the_action_on_a_partly_periodic_lattice() {
    assert_gradient_is_the_slope_of_the_action(LatticeComplex::<4, f64>::new(
        [3, 2, 2, 3],
        [true, false, false, false],
    ));
}

#[test]
fn d5_gradient_is_the_slope_of_the_action() {
    assert_gradient_is_the_slope_of_the_action(LatticeComplex::<5, f64>::open([2; 5]));
}

// -- 4D periodic wraparound in the single-edge hinge enumeration ------------------

#[test]
fn single_edge_gradient_agrees_with_full_gradient_periodic_4d() {
    // On a 4D torus each hinge is a square, so enumerating the hinges that
    // contain one edge has to step backwards along a second axis, wrapping
    // from position 0 to the far end. Every hinge on a torus has four incident
    // top cubes and therefore zero deficit, so the whole gradient vanishes and
    // the single-edge path must agree with the full vector.
    let lattice: LatticeComplex<4, f64> = LatticeComplex::hypercubic_torus(2);
    let geom = unit_geometry::<4>();

    let full = geom.regge_gradient(&lattice);
    assert_eq!(full.len(), lattice.num_cells(1));

    for (edge_id, &expected) in full.iter().enumerate() {
        let got = geom.regge_gradient_at_edge(&lattice, edge_id);
        assert!(
            (got - expected).abs() < TOL,
            "edge {edge_id}: single-edge {got} vs full {expected}"
        );
        assert_eq!(
            expected, 0.0,
            "a periodic lattice is flat at edge {edge_id}"
        );
    }
}
