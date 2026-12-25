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
    /// is invariant under a relabelling of the mesh, its unit is the unit of the field times the
    /// square root of the unit of volume, and in it the components are orthogonal, so
    /// `‖α‖² + ‖β‖² + ‖h‖² = ‖α + β + h‖²` to the tolerance of the decomposition.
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

/// `√(xᵀ M x)` for a positive semidefinite `M`; infinite when an entry of `x` is.
///
/// The form is evaluated on `x / (largest · n)`, with `largest` the largest magnitude in `x` and
/// `n` a power of two no smaller than its length. Its sums are then bounded by the largest entry
/// of `M`, so neither the squares nor the sums overflow.
fn mass_norm<R: RealField>(mass: &CsrMatrix<R>, x: &[R]) -> Result<R, TopologyError> {
    if mass.shape() != (x.len(), x.len()) {
        return Err(TopologyError::DimensionMismatch(format!(
            "topological_invariants: a component has {} coefficients, the mass matrix is {:?}",
            x.len(),
            mass.shape()
        )));
    }
    if let Some(nan) = x.iter().find(|v| v.is_nan()) {
        return Ok(*nan);
    }
    let largest = x.iter().fold(R::zero(), |acc, v| {
        let v = v.abs();
        if v > acc { v } else { acc }
    });
    if largest.is_zero() || largest.is_infinite() {
        return Ok(largest);
    }

    let two = R::one() + R::one();
    let n = (0..x.len().next_power_of_two().ilog2()).fold(R::one(), |n, _| n * two);
    let scaled: Vec<R> = x.iter().map(|&v| v / largest / n).collect();
    let squared = mass
        .vec_mult(&scaled)?
        .into_iter()
        .zip(scaled)
        .fold(R::zero(), |acc, (row, v)| acc + v * row);
    Ok(largest * (n * squared.sqrt()))
}
