/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `CellularComplex::uniform_lattice_layout` on a complex that is no lattice, and on one that is.

use deep_causality_topology::{
    CellularComplex, LatticeComplex, Simplex, SimplicialComplex, SimplicialComplexBuilder,
};

#[test]
fn a_simplicial_complex_reports_no_lattice_layout() {
    let mut builder = SimplicialComplexBuilder::new(2);
    builder
        .add_simplex(Simplex::new(vec![0, 1, 2]))
        .expect("a triangle");
    let complex: SimplicialComplex<f64> = builder.build().expect("a complex");
    assert_eq!(complex.uniform_lattice_layout(), None);
}

#[test]
fn a_lattice_reports_its_extent_and_periodicity_per_axis() {
    let lattice = LatticeComplex::<2, f64>::new([3, 5], [true, false]);
    assert_eq!(
        lattice.uniform_lattice_layout(),
        Some((vec![3, 5], vec![true, false]))
    );
}
