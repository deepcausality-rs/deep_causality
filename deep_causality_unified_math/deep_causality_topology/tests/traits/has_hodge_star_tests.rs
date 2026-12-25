/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Conformance tests for the `HasHodgeStar<R>` capability trait.
//!
//! The trait's bounds and its default method are exercised through a minimal implementor; the
//! contract every backend shares, a square diagonal operator indexed by the k-cells, is checked on
//! the simplicial and the cubical geometry. The values on the diagonal are pinned in the tests of
//! each geometry.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    CellComplex, ChainComplex, CubicalReggeGeometry, HasHodgeStar, LatticeComplex, PointCloud,
    ReggeGeometry, TopologyError,
};
use std::borrow::Cow;

use deep_causality_linear::CsrMatrix;

/// Minimal unit-struct implementor used purely to exercise the trait's shape.
/// Pairs with `CellComplex<DummyCell>` (the simplest `ChainComplex` in the
/// crate that takes no metric of its own).
struct DummyMetric;

impl HasHodgeStar<f64> for DummyMetric {
    type Complex = CellComplex<DummyCell>;

    fn hodge_star_matrix<'a>(
        &'a self,
        _complex: &'a Self::Complex,
        _k: usize,
    ) -> Result<Cow<'a, CsrMatrix<f64>>, TopologyError> {
        Ok(Cow::Owned(CsrMatrix::new()))
    }
}

/// A trivial `Cell` impl required by `CellComplex<DummyCell>`. We don't
/// exercise its semantics here; we only need the type to compile.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DummyCell;

impl deep_causality_topology::Cell for DummyCell {
    fn dim(&self) -> usize {
        0
    }
    fn boundary(&self) -> Vec<(Self, i8)> {
        Vec::new()
    }
}

#[test]
fn has_hodge_star_is_publicly_re_exported_from_crate_root() {
    // Compile-pass: if the trait is not re-exported from the crate root, the
    // `use deep_causality_topology::HasHodgeStar;` at the top of this file
    // fails. Reaching this test body means the re-export is intact.
    fn _accepts_impl<R, M>(_m: &M)
    where
        R: deep_causality_algebra::RealField,
        M: HasHodgeStar<R>,
    {
    }
    let m = DummyMetric;
    _accepts_impl::<f64, _>(&m);
}

#[test]
fn associated_complex_type_compiles_through_generic_bound() {
    // Exercises the `Self::Complex: ChainComplex` bound at the call site.
    fn _accepts_paired<R, M>(_m: &M)
    where
        R: deep_causality_algebra::RealField,
        M: HasHodgeStar<R>,
        M::Complex: ChainComplex,
    {
    }
    let m = DummyMetric;
    _accepts_paired::<f64, _>(&m);
}

/// `⋆_k` is `n_k × n_k`, symmetric and positive on the diagonal, and stores nothing off the
/// diagonal at a grade outside `coupled`.
fn assert_square_symmetric_mass<M>(metric: &M, complex: &M::Complex, coupled: &[usize])
where
    M: HasHodgeStar<f64>,
{
    for k in 0..=complex.max_dim() {
        let star = metric
            .hodge_star_matrix(complex, k)
            .expect("a non-degenerate geometry");
        let n = complex.num_cells(k);
        assert_eq!(star.shape(), (n, n), "grade {k}");
        for row in 0..n {
            for col in 0..n {
                let entry = star.get_value_at(row, col);
                if row == col {
                    assert!(entry > 0.0, "grade {k}, cell {row}: {entry}");
                } else if coupled.contains(&k) {
                    assert_eq!(
                        entry,
                        star.get_value_at(col, row),
                        "grade {k}, ({row}, {col})"
                    );
                } else {
                    assert_eq!(entry, 0.0, "grade {k}, ({row}, {col})");
                }
            }
        }
    }
}

#[test]
fn both_backends_vend_a_square_symmetric_mass_per_grade() {
    // Two triangles sharing an edge: 4 vertices, 5 edges, 2 faces, so n_k differs from n_{2-k} and
    // a degree-changing operator would not be square.
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.9, 0.8, 0.1, 0.9], vec![4, 2])
        .expect("four points in the plane");
    let weights = CausalTensor::new(vec![1.0; 4], vec![4]).expect("one weight per point");
    let simplicial = PointCloud::new(points, weights, 0)
        .and_then(|cloud| cloud.triangulate_delaunay())
        .expect("a convex quadrilateral triangulates");
    let counts: Vec<usize> = (0..=2).map(|k| simplicial.num_cells(k)).collect();
    assert_eq!(counts, [4, 5, 2]);
    // The operators come from the complex's coordinates.
    let regge = ReggeGeometry::new(CausalTensor::new(vec![1.0; 5], vec![5]).expect("per edge"));
    assert_square_symmetric_mass(&regge, &simplicial, &[1]);

    // Unequal extents and unequal spacings, one axis open.
    let lattice = LatticeComplex::<3, f64>::new([3, 4, 5], [true, false, true]);
    let cubical = CubicalReggeGeometry::<3, f64>::per_axis([0.5, 2.0, 3.0]);
    assert_square_symmetric_mass(&cubical, &lattice, &[]);
}

#[test]
fn uniform_axis_spacings_defaults_to_none() {
    // `DummyMetric` does not override `uniform_axis_spacings`, so the default
    // trait-method body (returns `None`) is exercised here.
    let metric = DummyMetric;
    let spacings: Option<Vec<f64>> = metric.uniform_axis_spacings();
    assert!(spacings.is_none());
}
