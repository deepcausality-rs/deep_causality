/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::traits::cellular_complex::CellularComplex;
use crate::traits::has_hodge_star::HasHodgeStar;
use crate::types::manifold::Manifold;
use crate::types::manifold::differential::stencil::build::{
    is_diagonal, star_diag, zero_mass_tolerance,
};
use crate::types::manifold::differential::utils_differential;
use deep_causality_algebra::RealField;
use deep_causality_linear::{CsrMatrix, cg_solve_preconditioned};
use deep_causality_num::FromPrimitive;
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::CausalTensor;

impl<K, R> Manifold<K, R>
where
    K: CellularComplex,
    K::Metric: HasHodgeStar<R, Complex = K>,
    R: RealField + MaybeParallel + FromPrimitive + Default + PartialEq,
{
    /// Computes the codifferential `δ` (delta) of a k-form.
    ///
    /// The codifferential is the adjoint of `d` with respect to the inner
    /// product defined by the Mass Matrices (Hodge Stars).
    ///
    /// Formula: `δ_k = M_{k-1}^{-1} · B_k · M_k`
    ///
    /// * `M_k`: Mass matrix for k-forms, vended by the metric. It is diagonal on a lattice, and
    ///   on a simplicial complex at the vertices and at the top grade.
    /// * `B_k`: Boundary operator mapping k → k-1.
    /// * `M_{k-1}^{-1}`: Inverse mass matrix for (k-1)-forms. A cell whose mass is at most
    ///   `1e-12` of the largest mass of its grade counts as massless, and its value is zero.
    ///   Where the matrix couples cells, the inverse is applied by a conjugate-gradient solve to
    ///   the resolution of `R`, so `δ` is not local there.
    ///
    /// # Arguments
    /// * `k` - The degree of the form (must be > 0).
    ///
    /// # Returns
    /// A `CausalTensor` representing the (k-1)-form.
    ///
    /// # Panics
    /// Panics if the manifold has no metric attached. Callers must construct
    /// the manifold via `Manifold::with_metric(...)` (or the cubical
    /// equivalent) before calling Hodge-dependent differential operators.
    pub fn codifferential(&self, k: usize) -> CausalTensor<R> {
        self.codifferential_of(&self.get_k_form_data(k), k)
    }

    /// [`Self::codifferential`] evaluated on a caller-supplied k-form
    /// instead of the manifold's stored data — the allocation-free path
    /// for hot loops (no temporary manifold, no data-slab copy).
    ///
    /// # Panics
    /// As [`Self::codifferential`].
    pub fn codifferential_of(&self, field: &[R], k: usize) -> CausalTensor<R> {
        if k == 0 {
            return CausalTensor::new(vec![], vec![0]).unwrap();
        }

        let metric = self.metric.as_ref().expect(
            "Manifold::codifferential requires a metric; construct with `with_metric(...)`",
        );
        // Hodge ⋆ availability is validated at `Manifold::with_metric` construction,
        // so the lazy build has already succeeded for any non-degenerate input by
        // the time we reach the differential operators. The `.expect` is therefore
        // an unreachable path in the API surface — only fires if the manifold was
        // constructed by means that bypass the constructor's validation.
        let mass_k_cow = metric
            .hodge_star_matrix(&self.complex, k)
            .expect("Hodge ⋆ availability is validated at Manifold::with_metric");
        let mass_k_minus_1_cow = metric
            .hodge_star_matrix(&self.complex, k - 1)
            .expect("Hodge ⋆ availability is validated at Manifold::with_metric");
        let mass_k: &CsrMatrix<R> = mass_k_cow.as_ref();
        let mass_k_minus_1: &CsrMatrix<R> = mass_k_minus_1_cow.as_ref();

        let boundary_k_cow = self.complex.boundary_matrix(k);
        let boundary_k: &CsrMatrix<i8> = &boundary_k_cow;

        let weighted_form = utils_differential::apply_metric_operator(mass_k, field);
        let integrated_form = utils_differential::apply_operator(boundary_k, &weighted_form);

        let prev_dim_size = self.complex.num_cells(k - 1);
        let result_data = solve_mass(mass_k_minus_1, &integrated_form, prev_dim_size);
        CausalTensor::new(result_data, vec![prev_dim_size]).unwrap()
    }
}

/// Solves `M x = b` for the `n` cells of a grade, where a missing entry of `b` reads as zero.
///
/// A cell whose diagonal mass is at most [`zero_mass_tolerance`] is massless: it takes the value
/// zero and is left out of the system. A diagonal `M` is divided by, so a non-finite entry of `b`
/// stays at its cell. A coupled one is symmetric positive definite, with a condition number that
/// Jacobi scaling bounds by the shape of the cells and not by their number, so it is solved by
/// preconditioned conjugate gradient to the resolution of `R`; there a non-finite `b`, or a matrix
/// that is not positive definite, gives NaN at every cell with mass.
fn solve_mass<R>(mass: &CsrMatrix<R>, b: &[R], n: usize) -> Vec<R>
where
    R: RealField + MaybeParallel + FromPrimitive,
{
    let diagonal = star_diag(mass, n);
    let zero_tol = zero_mass_tolerance(&diagonal);
    let massive: Vec<bool> = diagonal.iter().map(|m| m.abs() > zero_tol).collect();
    let rhs: Vec<R> = (0..n)
        .map(|i| match b.get(i) {
            Some(v) if massive[i] => *v,
            _ => R::zero(),
        })
        .collect();

    if is_diagonal(mass) {
        return (0..n)
            .map(|i| {
                if massive[i] {
                    rhs[i] / diagonal[i]
                } else {
                    R::zero()
                }
            })
            .collect();
    }

    // The identity on the massless cells keeps the operator definite; they start and stay at zero.
    let apply = |x: &[R]| -> Vec<R> {
        let masked: Vec<R> = x
            .iter()
            .zip(&massive)
            .map(|(v, &m)| if m { *v } else { R::zero() })
            .collect();
        let mut out = utils_differential::apply_metric_operator(mass, &masked);
        for (i, o) in out.iter_mut().enumerate() {
            if !massive[i] {
                *o = x[i];
            }
        }
        out
    };
    let solution = if rhs.iter().all(|v| v.is_finite()) {
        cg_solve_preconditioned(apply, &diagonal, &rhs, R::epsilon(), 10 * n + 100).ok()
    } else {
        None
    };
    solution.unwrap_or_else(|| {
        massive
            .iter()
            .map(|&m| if m { R::nan() } else { R::zero() })
            .collect()
    })
}
