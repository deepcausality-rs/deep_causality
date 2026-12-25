/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::errors::topology_error::TopologyError;
use crate::traits::cellular_complex::CellularComplex;
use crate::traits::has_hodge_star::HasHodgeStar;
use crate::types::hodge_decomposition::HodgeDecomposition;
use crate::types::manifold::Manifold;
use crate::types::topological_invariants::TopologicalInvariants;
use deep_causality_algebra::RealField;
use deep_causality_linear::CsrMatrix;

impl<R: RealField> HodgeDecomposition<R> {
    /// Extracts the pure-topology invariants of this decomposition on the given
    /// manifold.
    ///
    /// The four Betti numbers `[β_0, β_1, β_2, β_3]` are read from
    /// `K::betti_number(k)` for `k = 0..=3`. Grades beyond
    /// `manifold.complex().max_dim()` are zero-padded.
    ///
    /// The three component norms `(‖α‖, ‖β‖, ‖h‖)` are those of the inner product that
    /// `Manifold::hodge_decompose` works in, `‖x‖² = xᵀ Mₖ x` with the Hodge ⋆ matrix `Mₖ` of the
    /// manifold's metric at the grade of the decomposition. This is the discrete `∫ |x|² dV`: it
    /// is invariant under a relabelling of the mesh, it has the units of the field, and in it the
    /// components are orthogonal, so `‖α‖² + ‖β‖² + ‖h‖² = ‖α + β + h‖²` to the tolerance of the
    /// decomposition.
    ///
    /// # Errors
    ///
    /// * [`TopologyError::InvalidInput`] when the manifold has no metric.
    /// * [`TopologyError::DimensionMismatch`] when a component does not hold one coefficient per
    ///   cell of the grade.
    /// * The error of [`HasHodgeStar::hodge_star_matrix`] when the Hodge ⋆ is unavailable.
    pub fn topological_invariants<K>(
        &self,
        manifold: &Manifold<K, R>,
    ) -> Result<TopologicalInvariants<R>, TopologyError>
    where
        K: CellularComplex,
        K::Metric: HasHodgeStar<R, Complex = K>,
    {
        let complex = manifold.complex();
        let mut betti = [0usize; 4];
        for (k, slot) in betti.iter_mut().enumerate() {
            *slot = complex.betti_number(k);
        }

        let metric = manifold.metric().ok_or_else(|| {
            TopologyError::InvalidInput(
                "topological_invariants: the component norms need a metric".to_string(),
            )
        })?;
        let mass = metric.hodge_star_matrix(complex, self.grade())?;
        Ok(TopologicalInvariants::new(
            betti,
            mass_norm(&mass, self.exact().as_slice())?,
            mass_norm(&mass, self.co_exact().as_slice())?,
            mass_norm(&mass, self.harmonic().as_slice())?,
        ))
    }
}

/// `√(xᵀ M x)`, evaluated on `x` divided by its largest entry so that no square leaves the range
/// of `R`.
fn mass_norm<R: RealField>(mass: &CsrMatrix<R>, x: &[R]) -> Result<R, TopologyError> {
    if mass.shape() != (x.len(), x.len()) {
        return Err(TopologyError::DimensionMismatch(format!(
            "topological_invariants: a component has {} coefficients, the mass matrix is {:?}",
            x.len(),
            mass.shape()
        )));
    }
    if x.iter().all(|v| v.is_zero()) {
        return Ok(R::zero());
    }
    let largest = x.iter().fold(R::zero(), |acc, v| {
        let v = v.abs();
        if v > acc { v } else { acc }
    });

    let rows = mass.row_indices();
    let squared = (0..x.len()).fold(R::zero(), |acc, i| {
        let row = (rows[i]..rows[i + 1]).fold(R::zero(), |sum, e| {
            sum + mass.values()[e] * (x[mass.col_indices()[e]] / largest)
        });
        acc + (x[i] / largest) * row
    });
    Ok(largest * squared.sqrt())
}
