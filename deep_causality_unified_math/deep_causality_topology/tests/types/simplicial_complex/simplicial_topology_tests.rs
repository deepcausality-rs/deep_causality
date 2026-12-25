/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_topology::utils_tests::create_triangle_complex;
use deep_causality_topology::{
    Simplex, SimplicialComplexBuilder, SimplicialTopology, TopologyErrorEnum,
};

#[test]
fn test_simplicial_complex_new() {
    let complex = create_triangle_complex();
    assert_eq!(complex.skeletons().len(), 3); // 0, 1, 2-skeletons
    assert_eq!(complex.boundary_operators().len(), 2); // B1, B2
    assert!(complex.coboundary_operators().is_empty()); // Not implemented in helper
}

#[test]
fn test_simplicial_topology_max_dimension() {
    let complex = create_triangle_complex();
    assert_eq!(complex.max_simplex_dimension(), 2);
}

#[test]
fn test_simplicial_topology_num_simplices_at_grade() {
    let complex = create_triangle_complex();

    assert_eq!(complex.num_simplices_at_grade(0).unwrap(), 3);
    assert_eq!(complex.num_simplices_at_grade(1).unwrap(), 3);
    assert_eq!(complex.num_simplices_at_grade(2).unwrap(), 1);

    match complex.num_simplices_at_grade(3).unwrap_err().0 {
        TopologyErrorEnum::DimensionMismatch(msg) => assert!(msg.contains("grade 3"), "{msg}"),
        e => panic!("expected DimensionMismatch, got {e:?}"),
    }
}

#[test]
fn test_simplicial_topology_get_simplex() {
    let complex = create_triangle_complex();

    assert_eq!(complex.get_simplex(0, 2).unwrap().vertices(), &[2]);
    assert_eq!(complex.get_simplex(1, 1).unwrap().vertices(), &[0, 2]);
    assert_eq!(complex.get_simplex(2, 0).unwrap().vertices(), &[0, 1, 2]);

    // Three vertices, so index 3 is the first one out of range.
    match complex.get_simplex(0, 3).unwrap_err().0 {
        TopologyErrorEnum::IndexOutOfBounds(msg) => {
            assert!(msg.contains("index 3 out of bounds for grade 0"), "{msg}");
        }
        e => panic!("expected IndexOutOfBounds, got {e:?}"),
    }
    match complex.get_simplex(99, 0).unwrap_err().0 {
        TopologyErrorEnum::DimensionMismatch(msg) => assert!(msg.contains("grade 99"), "{msg}"),
        e => panic!("expected DimensionMismatch, got {e:?}"),
    }
}

#[test]
fn test_simplicial_topology_contains_simplex() {
    let complex = create_triangle_complex();

    // Check known existing simplex
    let existing = complex.get_simplex(0, 0).unwrap();
    assert!(complex.contains_simplex(existing));

    // Check non-existing simplex (vertex 99)
    let non_existing = Simplex::new(vec![99]);
    assert!(!complex.contains_simplex(&non_existing));

    // Check non-existing grade (e.g. 4 vertices -> 3-simplex)
    // Triangle complex max is 2-simplex
    let invalid_dim = Simplex::new(vec![0, 1, 2, 3]);
    assert!(!complex.contains_simplex(&invalid_dim));

    // Empty simplex
    let empty = Simplex::new(vec![]);
    assert!(!complex.contains_simplex(&empty));
}

// =============================================================================
// Complex operations
// =============================================================================

#[test]
fn test_max_simplex_dimension() {
    let mut builder = SimplicialComplexBuilder::new(2);
    builder.add_simplex(Simplex::new(vec![0, 1, 2])).unwrap();
    let complex = builder.build::<f64>().unwrap();

    assert_eq!(complex.max_simplex_dimension(), 2);
}

#[test]
fn test_num_simplices_by_grade() {
    let mut builder = SimplicialComplexBuilder::new(1);
    builder.add_simplex(Simplex::new(vec![0])).unwrap();
    builder.add_simplex(Simplex::new(vec![1])).unwrap();
    builder.add_simplex(Simplex::new(vec![0, 1])).unwrap();
    let complex = builder.build::<f64>().unwrap();

    assert_eq!(complex.num_simplices_at_grade(0).unwrap(), 2);
    assert_eq!(complex.num_simplices_at_grade(1).unwrap(), 1);
}
