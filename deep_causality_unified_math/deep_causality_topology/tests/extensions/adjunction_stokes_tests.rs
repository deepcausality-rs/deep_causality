/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::Adjunction;
use deep_causality_linear::CsrMatrix;
use deep_causality_topology::{
    BaseTopology, Chain, DifferentialForm, Simplex, SimplicialComplex, SimplicialComplexBuilder,
    StokesAdjunction, StokesContext,
};
use std::sync::Arc;

fn simple_complex() -> SimplicialComplex<f64> {
    // Triangle: 3 vertices, 3 edges, 1 face
    let mut builder = SimplicialComplexBuilder::new(2);
    builder
        .add_simplex(Simplex::new(vec![0, 1, 2]))
        .expect("Failed to add simplex");
    builder.build::<f64>().expect("Failed to build complex")
}

#[test]
fn test_stokes_context_new() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);
    assert_eq!(ctx.dim(), 2); // Triangle is 2D
    // Vertices: 0, 1, 2
    assert_eq!(ctx.num_simplices(0), 3);
    // Edges: (0,1), (0,2), (1,2)
    assert_eq!(ctx.num_simplices(1), 3);
    // Faces: (0,1,2)
    assert_eq!(ctx.num_simplices(2), 1);
}

#[test]
fn test_stokes_context_from_arc() {
    let complex = simple_complex();
    let arc_complex = Arc::new(complex);
    let ctx = StokesContext::from_arc(arc_complex);
    assert_eq!(ctx.dim(), 2);
}

#[test]
fn test_stokes_context_complex_arc() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);
    let arc = ctx.complex_arc();
    assert_eq!(arc.dimension(), 2);
}

#[test]
fn test_num_simplices_out_of_bounds() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // k=3 is beyond the 2D complex, should return 0
    assert_eq!(ctx.num_simplices(3), 0);
    assert_eq!(ctx.num_simplices(10), 0);
    assert_eq!(ctx.num_simplices(100), 0);
}

#[test]
fn test_exterior_derivative_0_form() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // Create a 0-form (scalar field on vertices)
    // Coeffs: [v0, v1, v2] -> [1.0, 2.0, 3.0]
    let form = DifferentialForm::from_coefficients(0, 2, vec![1.0, 2.0, 3.0]);

    // df should be a 1-form on edges
    // Edges order typically sorted: (0,1), (0,2), (1,2)
    // df((a,b)) = f(b) - f(a)
    // (0,1): 2-1 = 1
    // (0,2): 3-1 = 2
    // (1,2): 3-2 = 1
    // Orientation might affect signs based on complex builder
    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);

    assert_eq!(dform.degree(), 1);
    // The comment above already derives the answer; assert it instead of "some entry is
    // non-zero", which any wrong-but-non-zero result satisfies.
    assert_eq!(dform.coefficients().as_slice(), &[1.0f64, 2.0, 1.0]);
}

#[test]
fn test_exterior_derivative_top_form() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // 2-form on 2D complex
    let form = DifferentialForm::from_coefficients(2, 2, vec![5.0]);

    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);

    // d of top form is 0 (or empty (k+1)-form)
    assert_eq!(dform.degree(), 3);
    assert!(dform.coefficients().as_slice().iter().all(|&x| x == 0.0));
}

#[test]
fn test_exterior_derivative_beyond_coboundary() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // 3-form on 2D complex (beyond dim)
    let form = DifferentialForm::from_coefficients(3, 2, vec![1.0]);

    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);

    // Both the degree and the zero: a degree alone admits any coefficients.
    assert_eq!(dform.degree(), 4);
    assert!(
        dform.coefficients().as_slice().iter().all(|&x| x == 0.0),
        "a form beyond the coboundary range is zero"
    );
}

#[test]
fn test_boundary_of_an_empty_chain_is_empty() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    let weights: CsrMatrix<f64> = CsrMatrix::new();
    let chain = Chain::new(Arc::new(complex), 2, weights);

    let boundary = StokesAdjunction::boundary(&ctx, &chain);
    assert_eq!(boundary.grade(), 1);
    assert!(boundary.weights().values().is_empty());
}

#[test]
fn test_boundary_0_chain() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    // A 0-chain that actually carries weight, so the k == 0 early return is exercised rather
    // than an empty input trivially producing an empty output.
    let weights = CsrMatrix::from_triplets(1, 3, &[(0, 0, 5.0f64)]).unwrap();
    let chain = Chain::new(Arc::new(complex), 0, weights);

    let boundary = StokesAdjunction::boundary(&ctx, &chain);
    assert_eq!(boundary.grade(), 0);
    assert!(
        boundary.weights().values().is_empty(),
        "the boundary of a 0-chain is empty"
    );
}

#[test]
fn test_boundary_k_exceeds_operators() {
    // The triangle has the operators ∂₁ and ∂₂; grade 3 is the first without one.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());
    let complex = Arc::new(complex);

    for k in [3, 10] {
        let weights = CsrMatrix::from_triplets(1, 1, &[(0, 0, 5.0f64)]).unwrap();
        let chain = Chain::new(Arc::clone(&complex), k, weights);

        let boundary = StokesAdjunction::boundary(&ctx, &chain);
        assert_eq!(boundary.grade(), k - 1);
        assert!(boundary.weights().values().is_empty());
    }
}

#[test]
fn test_integrate_grade_mismatch() {
    // Both sides carry weight on the same indices, so only the grade check gives zero.
    let form = DifferentialForm::from_coefficients(0, 2, vec![1.0, 2.0, 3.0]);
    let weights = CsrMatrix::from_triplets(1, 3, &[(0, 0, 1.0), (0, 2, 1.0)]).unwrap();
    let chain = Chain::new(Arc::new(simple_complex()), 1, weights);

    assert_eq!(StokesAdjunction::integrate(&form, &chain), 0.0);
}

#[test]
fn test_integrate_matching_grade() {
    let form = DifferentialForm::from_coefficients(0, 2, vec![1.0, 2.0, 3.0]);
    let weights = CsrMatrix::from_triplets(1, 3, &[(0, 0, 10.0), (0, 2, -4.0)]).unwrap();
    let chain = Chain::new(Arc::new(simple_complex()), 0, weights);

    // 10·1 - 4·3
    assert_eq!(StokesAdjunction::integrate(&form, &chain), -2.0);

    // A chain entry past the last coefficient of the form contributes nothing.
    let short = DifferentialForm::from_coefficients(0, 2, vec![1.0, 2.0]);
    assert_eq!(StokesAdjunction::integrate(&short, &chain), 10.0);
}

// =============================================================================
// Adjunction Trait Tests
// =============================================================================

#[test]
fn test_adjunction_unit() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // Unit: A → R(L(A)) = Chain<DifferentialForm<A>>
    let chain = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::unit(&ctx, 42.0f64);

    // The grade alone never observes the value 42.0 reaching the chain.
    assert_eq!(chain.grade(), 0);
    let form = &chain.weights().values()[0];
    assert_eq!(form.degree(), 0);
    assert_eq!(form.coefficients().as_slice(), &[42.0f64]);
}

#[test]
fn test_adjunction_left_adjunct() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // left_adjunct: (L(A) → B) → (A → R(B))
    // Given f: DifferentialForm<A> → B, produce g: A → Chain<B, B>
    let chain = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::left_adjunct(
        &ctx,
        5.0f64,
        |form: DifferentialForm<f64>| {
            // Sum all coefficients
            form.coefficients().as_slice().iter().sum::<f64>()
        },
    );

    // `f` sums the coefficients of the form `unit` built, which is [5.0]. Asserting only the
    // grade means the closure's result is never observed at all.
    assert_eq!(chain.grade(), 0);
    assert_eq!(chain.weights().values(), &vec![5.0f64]);
}

#[test]
fn test_adjunction_right_adjunct() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // Create a form with some coefficients
    let form = DifferentialForm::from_coefficients(0, 2, vec![10.0]);

    // right_adjunct: (A → R(B)) → (L(A) → B)
    let result = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::right_adjunct(
        &ctx,
        form,
        |a: f64| {
            // Create a chain with the value
            let triplets = vec![(0, 0, a * 2.0)];
            let weights = CsrMatrix::from_triplets(1, 1, &triplets).unwrap();
            Chain::new(ctx.complex_arc(), 0, weights)
        },
    );

    let result = result.expect("form and chain both store a value");
    assert_eq!(result, 20.0); // 10.0 * 2.0
}

#[test]
fn test_adjunction_right_adjunct_empty_output_chain() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // Form with valid coefficient
    let form = DifferentialForm::from_coefficients(0, 2, vec![10.0]);

    // Function returns an empty chain: there is no B to return, and that is now reported rather
    // than panicked.
    let result = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::right_adjunct(
        &ctx,
        form,
        |_a: f64| {
            // Create a chain with empty weights
            let weights = CsrMatrix::<f64>::new();
            Chain::new(ctx.complex_arc(), 0, weights)
        },
    );

    let err = result.expect_err("an empty output chain has no B to return");
    assert!(
        err.to_string().contains("stores no weight"),
        "the error should name what was empty, got: {err}"
    );
}

#[test]
fn test_boundary_1_chain_non_trivial() {
    // boundary of a 1-chain with weights produces a 0-chain via the inner dot-product path.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    let num_edges = ctx.num_simplices(1);
    assert!(num_edges >= 1);

    // 1-chain with weight 1.0 on first edge
    let triplets: Vec<(usize, usize, f64)> = (0..num_edges).map(|i| (0, i, 1.0)).collect();
    let weights = deep_causality_linear::CsrMatrix::from_triplets(1, num_edges, &triplets).unwrap();
    let chain = Chain::new(Arc::new(complex), 1, weights);

    let bd = StokesAdjunction::boundary(&ctx, &chain);
    assert_eq!(bd.grade(), 0);
    // d(e01) = v1 - v0, d(e02) = v2 - v0, d(e12) = v2 - v1. With unit weights the sum is
    // -2*v0 + 0*v1 + 2*v2, so v1 cancels and only columns 0 and 2 carry weight.
    assert_eq!(bd.weights().col_indices(), &vec![0usize, 2]);
    assert_eq!(bd.weights().values(), &vec![-2.0f64, 2.0]);
}

#[test]
fn test_stokes_context_complex_getter() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);
    let c = ctx.complex();
    assert_eq!(c.dimension(), 2);
}

#[test]
fn test_adjunction_counit_empty_chain_in_form() {
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    // Create an empty chain
    let weights = CsrMatrix::<f64>::new();
    let chain = Chain::new(Arc::new(complex), 0, weights);

    // Embed this chain into a 0-form
    // DifferentialForm<Chain<f64, f64>>
    // We can use Adjunction::unit to wrap it, but unit() creates a chain of forms.
    // Counit input is DifferentialForm<Chain<B, B>>.
    // So we need to create a DifferentialForm where the coefficient is a Chain.

    // DifferentialForm::from_coefficients takes Vec<T>.
    // Here T is Chain<f64, f64>.
    let coeffs = vec![chain];
    let form_of_chains = DifferentialForm::from_coefficients(0, 2, coeffs);

    // The form's chain stores nothing, so there is no B to evaluate to. That is now reported
    // rather than panicked.
    let result =
        <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::counit(&ctx, form_of_chains);

    let err = result.expect_err("an empty chain inside the form has no B to evaluate to");
    assert!(
        err.to_string().contains("stores no weight"),
        "the error should name what was empty, got: {err}"
    );
}

#[test]
fn test_adjunction_counit_returns_first_chain_value() {
    // Success path of `counit`: the form's single coefficient is a NON-empty chain,
    // so `chain.weights().values().first()` is `Some(val)` and the value is returned.
    // Covers src/extensions/hkt_gauge/hkt_adjunction_stokes.rs line 164.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    // A 0-chain carrying the value 7.0 at vertex 0.
    let weights = CsrMatrix::from_triplets(1, 1, &[(0, 0, 7.0)]).unwrap();
    let chain = Chain::new(Arc::new(complex), 0, weights);

    // DifferentialForm<Chain<f64, f64>> with the chain as its single coefficient.
    let form_of_chains = DifferentialForm::from_coefficients(0, 2, vec![chain]);

    let result =
        <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::counit(&ctx, form_of_chains);
    let result = result.expect("form and chain both store a value");
    assert_eq!(result, 7.0);
}

#[test]
fn test_exterior_derivative_without_coboundary_operators_follows_the_boundary() {
    let full = simple_complex();
    let bare = SimplicialComplex::new(
        full.skeletons().clone(),
        full.boundary_operators().clone(),
        vec![],
        vec![],
    );
    let ctx = StokesContext::new(bare);

    // Differences along the edges (0,1), (0,2), (1,2).
    let form = DifferentialForm::from_coefficients(0, 2, vec![1.0, 3.0, 7.0]);
    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);
    assert_eq!(dform.degree(), 1);
    assert_eq!(dform.coefficients().as_slice(), &[2.0, 6.0, 4.0]);

    // The circulation around the face: f01 - f02 + f12.
    let form = DifferentialForm::from_coefficients(1, 2, vec![1.0, 10.0, 100.0]);
    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);
    assert_eq!(dform.degree(), 2);
    assert_eq!(dform.coefficients().as_slice(), &[91.0]);
}

#[test]
fn test_exterior_derivative_without_any_operator_is_zero() {
    // A complex of dimension 2 that stores neither boundary nor coboundary operators.
    let v = vec![Simplex::new(vec![0]), Simplex::new(vec![1])];
    let e = vec![Simplex::new(vec![0, 1])];
    let f = vec![Simplex::new(vec![0, 1, 2])];
    let complex: SimplicialComplex<f64> = SimplicialComplex::new(
        vec![
            deep_causality_topology::Skeleton::new(0, v),
            deep_causality_topology::Skeleton::new(1, e),
            deep_causality_topology::Skeleton::new(2, f),
        ],
        vec![],
        vec![],
        vec![],
    );
    let ctx = StokesContext::new(complex);
    assert_eq!(ctx.dim(), 2);

    let form = DifferentialForm::from_coefficients(0, 2, vec![1.0, 2.0]);
    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);

    // Returns a zero (k+1)-form because there is no operator to apply.
    assert_eq!(dform.degree(), 1);
    assert_eq!(dform.coefficients().as_slice(), &[0.0, 0.0]);
}

#[test]
fn test_exterior_derivative_accumulates_signed_sum() {
    // Drives the inner accumulation `sum += coeffs[col] * sign_t` over a real coboundary
    // row with both a +1 and a -1 entry.
    // Covers src/extensions/hkt_gauge/hkt_adjunction_stokes.rs line 288.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // df((a,b)) = f(b) - f(a). With f = [0, 10, 100] on the 3 vertices, every edge
    // derivative is non-zero, so the signed accumulation must execute.
    let form = DifferentialForm::from_coefficients(0, 2, vec![0.0, 10.0, 100.0]);
    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);

    // df(e01) = 10 - 0, df(e02) = 100 - 0, df(e12) = 100 - 10. "At least one is non-zero"
    // is satisfied by any wrong answer that is not identically zero.
    assert_eq!(dform.coefficients().as_slice(), &[10.0f64, 100.0, 90.0]);
}

#[test]
fn test_boundary_accumulates_signed_sum() {
    // Drives the inner accumulation `sum += *val * sign_t` of the boundary operator over
    // a 1-chain whose weighted edges map onto shared vertices.
    // Covers src/extensions/hkt_gauge/hkt_adjunction_stokes.rs line 357.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    let num_edges = ctx.num_simplices(1);
    assert!(num_edges >= 1);

    // Distinct non-zero weights on every edge so the per-vertex dot product is non-trivial.
    let triplets: Vec<(usize, usize, f64)> =
        (0..num_edges).map(|i| (0, i, (i as f64) + 1.0)).collect();
    let weights = CsrMatrix::from_triplets(1, num_edges, &triplets).unwrap();
    let chain = Chain::new(Arc::new(complex), 1, weights);

    let bd = StokesAdjunction::boundary(&ctx, &chain);
    assert_eq!(bd.grade(), 0);
    // Weights 1, 2, 3 on e01, e02, e12:
    //   1*(v1 - v0) + 2*(v2 - v0) + 3*(v2 - v1) = -3*v0 - 2*v1 + 5*v2
    // `any(|x| x != 0.0)` is satisfied by any non-zero output at all, including a wrong one.
    assert_eq!(bd.weights().col_indices(), &vec![0usize, 1, 2]);
    assert_eq!(bd.weights().values(), &vec![-3.0f64, -2.0, 5.0]);
}

#[test]
fn test_boundary_partial_chain_misses_some_columns() {
    // The boundary inner loop looks up each boundary column in the chain's weight
    // map. When the chain covers only a *subset* of the edges, the lookup misses
    // for the absent columns, exercising the `if let Some(val) = chain_map.get(&col)`
    // false arm (the loop continues without accumulating). Covers the not-found
    // branch at src/extensions/hkt_gauge/hkt_adjunction_stokes.rs line 357.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    let num_edges = ctx.num_simplices(1);
    assert!(num_edges >= 2, "triangle has 3 edges");

    // Populate only the first edge; the remaining boundary columns must miss.
    let triplets: Vec<(usize, usize, f64)> = vec![(0, 0, 2.0)];
    let weights = CsrMatrix::from_triplets(1, num_edges, &triplets).unwrap();
    let chain = Chain::new(Arc::new(complex), 1, weights);

    let bd = StokesAdjunction::boundary(&ctx, &chain);
    assert_eq!(bd.grade(), 0);
    // A single weighted edge contributes to its two endpoint vertices only:
    //   2*(v1 - v0) = -2*v0 + 2*v1, so exactly columns 0 and 1 are touched.
    // The columns are asserted, not just that the output is non-zero, which an output touching
    // all three columns would also satisfy.
    assert_eq!(bd.weights().col_indices(), &vec![0usize, 1]);
    assert_eq!(bd.weights().values(), &vec![-2.0f64, 2.0]);
}

#[test]
fn test_exterior_derivative_short_coefficients_skips_out_of_range_columns() {
    // `exterior_derivative` guards each coboundary column with `col < coeffs.len()`.
    // Supplying a 0-form with FEWER coefficients than there are vertices forces the
    // guard's false arm for the out-of-range columns, so those terms are skipped.
    // Covers the column-bound guard skip at
    // src/extensions/hkt_gauge/hkt_adjunction_stokes.rs line 288.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex);

    // The triangle has 3 vertices, but we deliberately supply only 1 coefficient.
    // Coboundary columns 1 and 2 therefore exceed `coeffs.len() == 1` and are skipped.
    let form = DifferentialForm::from_coefficients(0, 2, vec![7.0]);
    let dform = StokesAdjunction::exterior_derivative(&ctx, &form);

    // Result is still a well-formed 1-form on the 3 edges. Only vertex 0 is in range, so
    //   df(e01) = 0 - 7 = -7, df(e02) = 0 - 7 = -7, df(e12) = 0 - 0 = 0.
    assert_eq!(dform.degree(), 1);
    assert_eq!(dform.coefficients().as_slice(), &[-7.0f64, -7.0, 0.0]);
    // Every entry is finite (only the in-range column 0 ever contributes).
    assert!(
        dform
            .coefficients()
            .as_slice()
            .iter()
            .all(|x| x.is_finite())
    );
}

#[test]
fn test_boundary_of_a_chain_weighted_on_a_single_named_edge() {
    // A chain carrying a single weight on one edge. The name and this comment used to say the
    // weight sat at an index the operator never names, so every lookup missed and the boundary
    // came back empty. That was a description of the off-by-one in the operator lookup, not of
    // the mathematics: column 2 is edge e12, which the boundary operator does name.
    let complex = simple_complex();
    let ctx = StokesContext::new(complex.clone());

    let weights = CsrMatrix::from_triplets(1, 3, &[(0, 2, 5.0f64)]).unwrap();
    let chain = Chain::new(Arc::new(complex), 1, weights);

    let bd = StokesAdjunction::boundary(&ctx, &chain);
    assert_eq!(bd.grade(), 0);
    // Column 2 is edge e12, which the boundary operator does name: d(5*e12) = -5*v1 + 5*v2.
    // An empty result here would mean a lookup that misses when it should hit.
    assert_eq!(bd.weights().col_indices(), &vec![1usize, 2]);
    assert_eq!(bd.weights().values(), &vec![-5.0f64, 5.0]);
}

// =============================================================================
// Stokes' theorem
// =============================================================================

/// Two tetrahedra that share a face, with a triangle attached along an edge: 6 vertices, 11 edges,
/// 8 triangles and 2 tetrahedra.
fn tetrahedra_with_a_fin() -> SimplicialComplex<f64> {
    let mut builder = SimplicialComplexBuilder::new(3);
    for simplex in [vec![0, 1, 2, 3], vec![1, 2, 3, 4], vec![0, 1, 5]] {
        builder
            .add_simplex(Simplex::new(simplex))
            .expect("Failed to add simplex");
    }
    builder.build::<f64>().expect("Failed to build complex")
}

/// Integers of both signs, so that every sum below is exact.
fn integers(n: usize, seed: usize) -> Vec<f64> {
    (0..n)
        .map(|i| ((i * i * 5 + i * 3 + seed * 7) % 19) as f64 - 9.0)
        .collect()
}

fn chain_from(ctx: &StokesContext<f64>, k: usize, weights: &[f64]) -> Chain<f64, f64> {
    let triplets: Vec<_> = weights
        .iter()
        .enumerate()
        .map(|(i, &w)| (0, i, w))
        .collect();
    let weights = CsrMatrix::from_triplets(1, weights.len(), &triplets).expect("a row vector");
    Chain::new(ctx.complex_arc(), k, weights)
}

/// `⟨dω, C⟩ = ⟨ω, ∂C⟩` for every pair of grades.
#[test]
fn test_stokes_theorem() {
    let ctx = StokesContext::new(tetrahedra_with_a_fin());
    let counts: Vec<usize> = (0..=3).map(|k| ctx.num_simplices(k)).collect();
    assert_eq!(counts, [6, 11, 8, 2]);

    for k in 0..3 {
        for seed in 0..4 {
            let omega = DifferentialForm::from_coefficients(k, 3, integers(counts[k], seed));
            let c = chain_from(&ctx, k + 1, &integers(counts[k + 1], seed + 5));

            let d_omega = StokesAdjunction::exterior_derivative(&ctx, &omega);
            let dc = StokesAdjunction::boundary(&ctx, &c);
            assert_eq!(d_omega.degree(), k + 1);
            assert_eq!(d_omega.dim(), 3);
            assert_eq!(d_omega.coefficients().len(), counts[k + 1]);
            assert_eq!(dc.grade(), k);
            assert_eq!(dc.weights().shape(), (1, counts[k]));

            let over_the_chain = StokesAdjunction::integrate(&d_omega, &c);
            let over_its_boundary = StokesAdjunction::integrate(&omega, &dc);
            assert_eq!(over_the_chain, over_its_boundary, "k = {k}, seed {seed}");
            assert_ne!(over_the_chain, 0.0, "k = {k}, seed {seed} pins nothing");
        }
    }
}

/// `d ∘ d = 0` and `∂ ∘ ∂ = 0`.
#[test]
fn test_derivative_and_boundary_square_to_zero() {
    let ctx = StokesContext::new(tetrahedra_with_a_fin());

    for k in 0..2 {
        let omega = DifferentialForm::from_coefficients(k, 3, integers(ctx.num_simplices(k), 1));
        let d = StokesAdjunction::exterior_derivative(&ctx, &omega);
        let dd = StokesAdjunction::exterior_derivative(&ctx, &d);
        assert!(d.coefficients().as_slice().iter().any(|&x| x != 0.0));
        assert_eq!(dd.degree(), k + 2);
        assert!(dd.coefficients().as_slice().iter().all(|&x| x == 0.0));

        let c = chain_from(&ctx, k + 2, &integers(ctx.num_simplices(k + 2), 2));
        let b = StokesAdjunction::boundary(&ctx, &c);
        let bb = StokesAdjunction::boundary(&ctx, &b);
        assert!(!b.weights().values().is_empty());
        assert_eq!(bb.grade(), k);
        assert!(bb.weights().values().is_empty());
    }
}

// =============================================================================
// Adjunction laws
// =============================================================================

type A = (i32, &'static str);

fn unit_of(ctx: &StokesContext<f64>, a: A) -> Chain<f64, DifferentialForm<A>> {
    <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::unit(ctx, a)
}

fn single(ctx: &StokesContext<f64>, a: A) -> DifferentialForm<A> {
    DifferentialForm::from_coefficients(0, ctx.dim(), vec![a])
}

/// `right_adjunct(left_adjunct(f)) = f` and `left_adjunct(right_adjunct(g)) = g`.
#[test]
fn test_the_two_adjuncts_are_inverse() {
    let ctx = StokesContext::new(simple_complex());
    let a: A = (7, "seven");

    // `f` reads the whole form, so a wrong degree or dimension shows as well.
    let f = |form: DifferentialForm<A>| {
        let (n, name) = form.coefficients().as_slice()[0];
        format!("{n} {name} {} {}", form.degree(), form.dim())
    };
    let round_trip: String =
        <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::right_adjunct(
            &ctx,
            single(&ctx, a),
            |x| {
                <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::left_adjunct(&ctx, x, f)
            },
        )
        .expect("the chain stores the value of f");
    assert_eq!(round_trip, "7 seven 0 2");
    assert_eq!(round_trip, f(single(&ctx, a)));

    let g = |(n, name): A| {
        let weights = CsrMatrix::from_triplets(1, 1, &[(0, 0, f64::from(n) + name.len() as f64)])
            .expect("a 1x1 matrix");
        Chain::new(ctx.complex_arc(), 0, weights)
    };
    let round_trip =
        <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::left_adjunct(&ctx, a, |form| {
            <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::right_adjunct(&ctx, form, g)
                .expect("the form stores a coefficient")
        });
    assert_eq!(round_trip, g(a));
    assert_eq!(round_trip.weights().values(), &vec![12.0]);
}

/// The unit is the left adjunct of the identity, the counit the right adjunct of the identity.
#[test]
fn test_unit_and_counit_are_the_adjuncts_of_the_identity() {
    let ctx = StokesContext::new(simple_complex());
    let a: A = (7, "seven");

    let unit = unit_of(&ctx, a);
    assert_eq!(
        unit,
        <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::left_adjunct(&ctx, a, |form| {
            form
        })
    );
    assert!(Arc::ptr_eq(unit.complex(), &ctx.complex_arc()));
    assert_eq!(unit.weights().values(), &vec![single(&ctx, a)]);

    // The triangle identity ε ∘ L(η) = id at the single coefficient of the form.
    let l_eta = DifferentialForm::from_coefficients(0, ctx.dim(), vec![unit]);
    let back = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::counit(&ctx, l_eta)
        .expect("the chain stores a form");
    assert_eq!(back, single(&ctx, a));
}

/// A form or a chain of another shape than the unit's has no image under the bijection, so the
/// extracting operations report it instead of dropping what does not fit.
#[test]
fn test_the_extracting_operations_reject_every_other_shape() {
    let ctx = StokesContext::new(simple_complex());
    let chain = |grade: usize, cols: usize, weights: &[(usize, usize, f64)]| {
        let weights = CsrMatrix::from_triplets(1, cols, weights).expect("indices in range");
        Chain::new(ctx.complex_arc(), grade, weights)
    };
    let point = || chain(0, 1, &[(0, 0, 7.0)]);
    let extract = |form: DifferentialForm<Chain<f64, f64>>| {
        let adjunct = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::right_adjunct(
            &ctx,
            form.clone(),
            |c| c,
        );
        let counit = <StokesAdjunction as Adjunction<_, _, StokesContext<f64>>>::counit(&ctx, form);
        assert_eq!(
            counit.clone().ok(),
            adjunct.ok(),
            "the counit is the right adjunct of the identity"
        );
        counit
    };
    assert_eq!(
        extract(DifferentialForm::from_coefficients(0, 2, vec![point()])),
        Ok(7.0)
    );

    for form in [
        DifferentialForm::from_coefficients(0, 2, vec![]),
        DifferentialForm::from_coefficients(0, 2, vec![point(), point()]),
        DifferentialForm::from_coefficients(1, 2, vec![point()]),
        DifferentialForm::from_coefficients(0, 3, vec![point()]),
        DifferentialForm::from_coefficients(0, 2, vec![chain(1, 1, &[(0, 0, 7.0)])]),
        DifferentialForm::from_coefficients(0, 2, vec![chain(0, 3, &[(0, 0, 7.0)])]),
        DifferentialForm::from_coefficients(0, 2, vec![chain(0, 3, &[(0, 0, 7.0), (0, 2, 1.0)])]),
    ] {
        assert!(extract(form.clone()).is_err(), "{form:?}");
    }
}

/// An incidence entry stored as zero relates no cells, as an absent one does.
#[test]
fn test_a_stored_zero_incidence_contributes_nothing() {
    let edge = simple_complex();
    // Every entry of ∂₁ and δ₀ that belongs to vertex 0 becomes a stored zero.
    let without_vertex_0 = |m: &CsrMatrix<i8>, vertex_is_row: bool| {
        let rows = m.row_indices().clone();
        let cols = m.col_indices().clone();
        let mut entry = 0;
        let zeroed = m.clone().map_values(|v| {
            let row = rows.iter().rposition(|&start| start <= entry).unwrap_or(0);
            let vertex = if vertex_is_row { row } else { cols[entry] };
            entry += 1;
            if vertex == 0 { 0 } else { v }
        });
        assert_eq!(zeroed.values().len(), m.values().len());
        assert!(zeroed.values().contains(&0));
        zeroed
    };
    let complex: SimplicialComplex<f64> = SimplicialComplex::new(
        edge.skeletons().clone(),
        vec![without_vertex_0(&edge.boundary_operators()[0], true)],
        vec![without_vertex_0(&edge.coboundary_operators()[0], false)],
        vec![],
    );
    let ctx = StokesContext::new(complex);

    // The edges are (0,1), (0,2) and (1,2).
    let form = DifferentialForm::from_coefficients(0, 2, vec![7.0, 10.0, 100.0]);
    let derivative = StokesAdjunction::exterior_derivative(&ctx, &form);
    assert_eq!(derivative.coefficients().as_slice(), &[10.0, 100.0, 90.0]);

    let boundary = StokesAdjunction::boundary(&ctx, &chain_from(&ctx, 1, &[1.0, 2.0, 4.0]));
    let coefficients: Vec<f64> = (0..3)
        .map(|v| boundary.weights().get_value_at(0, v))
        .collect();
    assert_eq!(coefficients, [0.0, -3.0, 6.0]);
}
