/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `HodgeDecomposition::topological_invariants` (Block B1a).
//!
//! Covers the property tests that survive the B1 topology/physics split:
//! - **Hodge orthogonality.** `exact_l2² + co_exact_l2² + harmonic_l2² = ‖α + β + h‖²` in the
//!   inner product of the metric.
//! - **Betti number consistency.** Reports the manifold's Betti numbers verbatim
//!   in the `[β_0, β_1, β_2, β_3]` slots, zero-padded beyond `max_dim`.
//! - **Sign-flip invariance.** Flipping the sign of the input scalar 0-form
//!   produces a decomposition whose L2 norms are unchanged (and whose Betti
//!   numbers depend only on the complex, not the field).
//!
//! ## Why no translation-invariance test
//!
//! The note's B1 design lists "Translation invariance" as a property test on
//! `LatticeComplex<3>` with unit-edge geometry. A faithful test requires
//! periodic boundaries (a torus); on an open lattice, translation truncates
//! field values at the boundary and is therefore not invariant. But the
//! matrix-free CG in `Manifold::hodge_decompose` does not project out the
//! harmonic kernel of `Δ_k` for `k > 0`, so on a torus where `β_k > 0` the
//! β-step CG is singular and does not converge (design.md Risk 1). Landing
//! a translation-invariance test on a torus requires upgrading the CG to
//! handle harmonic-kernel projection at all grades, which is out of scope
//! for B1a.
//!
//! Sign-flip invariance is the closest geometric invariant we can test
//! cleanly today: it does not need periodicity, exercises the same algebraic
//! property of the L2 norm, and runs in finite time.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, HasHodgeStar, HodgeDecomposition, LatticeComplex, Manifold,
    TopologicalInvariants,
};

fn unit_manifold_2d_open(side_cells: usize) -> Manifold<LatticeComplex<2, f64>, f64> {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_open(side_cells);
    manifold_with_scalar_field(lattice)
}

fn unit_manifold_3d_open(side_cells: usize) -> Manifold<LatticeComplex<3, f64>, f64> {
    let lattice: LatticeComplex<3, f64> = LatticeComplex::cubic_open(side_cells);
    manifold_with_scalar_field(lattice)
}

fn manifold_with_scalar_field<const D: usize>(
    lattice: LatticeComplex<D, f64>,
) -> Manifold<LatticeComplex<D, f64>, f64> {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let n0 = lattice.num_cells(0);
    let mut data_vec = vec![0.0_f64; total];
    for (i, slot) in data_vec.iter_mut().enumerate().take(n0) {
        *slot = ((i as f64) * 0.317).sin();
    }
    let data = CausalTensor::new(data_vec, vec![total]).unwrap();
    let metric: CubicalReggeGeometry<D, f64> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn extract<const D: usize>(
    manifold: &Manifold<LatticeComplex<D, f64>, f64>,
) -> TopologicalInvariants<f64> {
    let omega = manifold.exterior_derivative(0);
    let decomposition = manifold
        .hodge_decompose(&omega, 1)
        .expect("decompose ω = df");
    decomposition
        .topological_invariants(manifold)
        .expect("extract invariants")
}

/// `xᵀ M₁ x` with the diagonal Hodge ⋆ of the cubical metric.
fn norm_sq<const D: usize>(m: &Manifold<LatticeComplex<D, f64>, f64>, v: &[f64]) -> f64 {
    let metric = m.metric().expect("metric attached");
    let star = metric.hodge_star_matrix(m.complex(), 1).expect("cubical");
    v.iter()
        .enumerate()
        .map(|(i, x)| x * x * star.get_value_at(i, i))
        .sum()
}

// ---------------------------------------------------------------------------
// Hodge orthogonality identity
// ---------------------------------------------------------------------------

/// Decomposes a 1-form with an exact and a co-exact part and compares `‖α‖² + ‖β‖² + ‖h‖²` with
/// `‖ω‖²`. The cells are anisotropic and the lattice is open, so the masses of the edges differ.
fn assert_orthogonality<const D: usize>(lattice: LatticeComplex<D, f64>, lengths: [f64; D]) {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let n1 = lattice.num_cells(1);
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let m = Manifold::from_cubical_with_metric(
        lattice,
        data,
        CubicalReggeGeometry::per_axis(lengths),
        0,
    );
    let omega: Vec<f64> = (0..n1).map(|i| ((i * i) as f64 * 0.317).sin()).collect();
    let decomposition = m
        .hodge_decompose(&CausalTensor::new(omega.clone(), vec![n1]).unwrap(), 1)
        .unwrap();
    let inv = decomposition.topological_invariants(&m).unwrap();

    assert!(inv.exact_l2_norm() > 0.1 && inv.co_exact_l2_norm() > 0.1);
    let sum_sq = inv.exact_l2_norm().powi(2)
        + inv.co_exact_l2_norm().powi(2)
        + inv.harmonic_l2_norm().powi(2);
    let whole = norm_sq(&m, &omega);
    let rel = (sum_sq - whole).abs() / whole;
    assert!(rel < 1e-6, "rel = {rel}, sum_sq = {sum_sq}, ‖ω‖² = {whole}");
}

#[test]
fn orthogonality_identity_holds_on_2d_open_lattice() {
    assert_orthogonality(LatticeComplex::<2, f64>::square_open(3), [2.0, 0.5]);
}

#[test]
fn orthogonality_identity_holds_on_3d_open_lattice() {
    assert_orthogonality(LatticeComplex::<3, f64>::cubic_open(2), [2.0, 0.5, 1.25]);
}

/// On a torus of `n` cells with side lengths `(a, b)` the 1-form of the constant field `(v, w)`
/// has the edge values `(a v, b w)` and the norm `√(n a b (v² + w²))`, the integral over the area.
#[test]
fn a_constant_field_has_the_norm_of_its_integral_over_the_area() {
    let (a, b) = (2.0, 0.5);
    let lattice = LatticeComplex::<2, f64>::torus([3, 4]);
    let form = |v: f64, w: f64| {
        let values: Vec<f64> = lattice
            .iter_cells(1)
            .map(|e| {
                if e.orientation() == 0b01 {
                    a * v
                } else {
                    b * w
                }
            })
            .collect();
        let len = values.len();
        CausalTensor::new(values, vec![len]).unwrap()
    };
    let decomposition = HodgeDecomposition::new(form(3.0, 4.0), form(0.0, 0.0), form(1.0, 0.0), 1);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let m = Manifold::from_cubical_with_metric(
        lattice.clone(),
        CausalTensor::new(vec![0.0; total], vec![total]).unwrap(),
        CubicalReggeGeometry::per_axis([a, b]),
        0,
    );
    let inv = decomposition.topological_invariants(&m).unwrap();
    let area: f64 = 12.0 * a * b;
    assert!((inv.exact_l2_norm() - area.sqrt() * 5.0).abs() < 1e-13);
    assert_eq!(inv.co_exact_l2_norm(), 0.0);
    assert!((inv.harmonic_l2_norm() - area.sqrt()).abs() < 1e-14);
}

/// Without a metric there is no norm, and a component must cover the cells of its grade.
#[test]
fn norms_that_are_not_defined_are_reported() {
    let lattice = || LatticeComplex::<2, f64>::square_torus(3);
    let data = || CausalTensor::new(vec![0.0; 36], vec![36]).unwrap();
    let component = |n: usize| CausalTensor::new(vec![1.0; n], vec![n]).unwrap();
    let edges = || HodgeDecomposition::new(component(18), component(18), component(18), 1);

    let bare = Manifold::from_cubical(lattice(), data(), 0);
    let err = edges().topological_invariants(&bare).unwrap_err();
    assert!(err.to_string().contains("need a metric"), "{err}");

    let m = Manifold::from_cubical_with_metric(lattice(), data(), CubicalReggeGeometry::unit(), 0);
    let short = HodgeDecomposition::new(component(18), component(17), component(18), 1);
    let err = short.topological_invariants(&m).unwrap_err();
    assert!(err.to_string().contains("17 coefficients"), "{err}");
}

/// On a unit torus every mass is 1, so the norms are `‖(3,4)‖ = 5`, `‖(5,−12)‖ = 13` and
/// `‖(8,15)‖ = 17`. Each scale is representable while its square is not.
#[test]
fn component_norms_are_representable_at_every_scale() {
    let m = manifold_with_scalar_field(LatticeComplex::<2, f64>::square_torus(3));
    let pair = |x: f64, y: f64| {
        let mut values = vec![0.0; 18];
        (values[2], values[11]) = (x, y);
        CausalTensor::new(values, vec![18]).unwrap()
    };
    for scale in [1.0, 2.0_f64.powi(700), 2.0_f64.powi(-700)] {
        let decomposition = HodgeDecomposition::new(
            pair(3.0 * scale, 4.0 * scale),
            pair(5.0 * scale, -12.0 * scale),
            pair(8.0 * scale, 15.0 * scale),
            1,
        );
        let inv = decomposition.topological_invariants(&m).unwrap();
        for (got, want) in [
            (inv.exact_l2_norm(), 5.0),
            (inv.co_exact_l2_norm(), 13.0),
            (inv.harmonic_l2_norm(), 17.0),
        ] {
            assert!(
                (got / scale - want).abs() < 1e-14 * want,
                "scale {scale:e}: got {}, want {want}",
                got / scale
            );
        }
    }
}

/// A component with an infinite coefficient has an infinite norm, and one with a NaN has none.
#[test]
fn component_norms_of_non_finite_coefficients() {
    let m = manifold_with_scalar_field(LatticeComplex::<2, f64>::square_torus(3));
    let with = |x: f64, y: f64| {
        let mut values = vec![1.0; 18];
        (values[2], values[11]) = (x, y);
        CausalTensor::new(values, vec![18]).unwrap()
    };
    let inf = f64::INFINITY;
    let inv = HodgeDecomposition::new(with(inf, 1.0), with(-inf, inf), with(f64::NAN, inf), 1)
        .topological_invariants(&m)
        .unwrap();
    assert_eq!(inv.exact_l2_norm(), inf);
    assert_eq!(inv.co_exact_l2_norm(), inf);
    assert!(inv.harmonic_l2_norm().is_nan());
}

/// On nine cells of area `2¹⁰²³` the constant 0-form 1 has the norm `√(9 · 2¹⁰²³)`, while the sum
/// of the masses is not a finite number.
#[test]
fn component_norms_are_finite_when_the_sum_of_the_masses_is_not() {
    let lattice = LatticeComplex::<2, f64>::square_torus(3);
    let m = Manifold::from_cubical_with_metric(
        lattice,
        CausalTensor::new(vec![0.0; 36], vec![36]).unwrap(),
        CubicalReggeGeometry::per_axis([2.0_f64.powi(1000), 2.0_f64.powi(23)]),
        0,
    );
    let form = |v: f64| CausalTensor::new(vec![v; 9], vec![9]).unwrap();
    let inv = HodgeDecomposition::new(form(1.0), form(-2.0), form(0.0), 0)
        .topological_invariants(&m)
        .unwrap();
    // √(9 · 2¹⁰²³) = 3 · √2 · 2⁵¹¹
    let want = 3.0 * 2.0_f64.sqrt() * 2.0_f64.powi(511);
    assert!((inv.exact_l2_norm() / want - 1.0).abs() < 1e-14);
    assert!((inv.co_exact_l2_norm() / want - 2.0).abs() < 1e-14);
    assert_eq!(inv.harmonic_l2_norm(), 0.0);
}

// ---------------------------------------------------------------------------
// Betti number consistency
// ---------------------------------------------------------------------------

#[test]
fn betti_numbers_for_2d_open_lattice_are_contractible_topology() {
    // Open 2D lattice is contractible: β_0 = 1, β_1 = β_2 = β_3 = 0.
    let m = unit_manifold_2d_open(3);
    let inv = extract(&m);
    assert_eq!(inv.betti_numbers(), [1, 0, 0, 0]);
}

#[test]
fn betti_numbers_for_3d_open_lattice_are_contractible_topology() {
    let m = unit_manifold_3d_open(2);
    let inv = extract(&m);
    assert_eq!(inv.betti_numbers(), [1, 0, 0, 0]);
}

/// The tori have the binomial Betti numbers `(1, 2, 1)` and `(1, 3, 3, 1)`; slots above the
/// dimension of the complex hold zero.
#[test]
fn betti_numbers_of_the_tori_are_binomial() {
    fn betti<const D: usize>(lattice: LatticeComplex<D, f64>) -> [usize; 4] {
        let n0 = lattice.num_cells(0);
        let one = CausalTensor::new(vec![1.0; n0], vec![n0]).unwrap();
        HodgeDecomposition::new(one.clone(), one.clone(), one, 0)
            .topological_invariants(&manifold_with_scalar_field(lattice))
            .unwrap()
            .betti_numbers()
    }
    assert_eq!(
        betti(LatticeComplex::<2, f64>::square_torus(3)),
        [1, 2, 1, 0]
    );
    assert_eq!(
        betti(LatticeComplex::<3, f64>::cubic_torus(2)),
        [1, 3, 3, 1]
    );
}

// ---------------------------------------------------------------------------
// Sign-flip invariance (the in-scope replacement for translation invariance)
// ---------------------------------------------------------------------------

#[test]
fn flipping_input_field_sign_preserves_betti_and_l2_norms() {
    let lattice_a: LatticeComplex<2, f64> = LatticeComplex::square_open(3);
    let lattice_b: LatticeComplex<2, f64> = LatticeComplex::square_open(3);

    let total = (0..=2).map(|k| lattice_a.num_cells(k)).sum::<usize>();
    let n0 = lattice_a.num_cells(0);
    let mut data_a = vec![0.0_f64; total];
    let mut data_b = vec![0.0_f64; total];
    for i in 0..n0 {
        let v = ((i as f64) * 0.31).sin();
        data_a[i] = v;
        data_b[i] = -v;
    }
    let m_a = Manifold::from_cubical_with_metric(
        lattice_a,
        CausalTensor::new(data_a, vec![total]).unwrap(),
        CubicalReggeGeometry::<2, f64>::unit(),
        0,
    );
    let m_b = Manifold::from_cubical_with_metric(
        lattice_b,
        CausalTensor::new(data_b, vec![total]).unwrap(),
        CubicalReggeGeometry::<2, f64>::unit(),
        0,
    );

    let inv_a = extract(&m_a);
    let inv_b = extract(&m_b);

    assert_eq!(inv_a.betti_numbers(), inv_b.betti_numbers());

    let diff_exact = (inv_a.exact_l2_norm() - inv_b.exact_l2_norm()).abs();
    let diff_co = (inv_a.co_exact_l2_norm() - inv_b.co_exact_l2_norm()).abs();
    let diff_harm = (inv_a.harmonic_l2_norm() - inv_b.harmonic_l2_norm()).abs();
    assert!(
        diff_exact < 1e-6 && diff_co < 1e-6 && diff_harm < 1e-6,
        "sign-flip invariance violated: Δα={diff_exact}, Δβ={diff_co}, Δh={diff_harm}"
    );
}
