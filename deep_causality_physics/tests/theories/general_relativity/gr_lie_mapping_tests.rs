/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for gr_lie_mapping.rs - Lie ↔ Geometric tensor conversions

use deep_causality_physics::theories::general_relativity::lie_index_to_pair;
use deep_causality_physics::{
    PhysicsErrorEnum, contract_riemann_to_lie, expand_lie_to_riemann, pair_to_lie_index,
};
use deep_causality_tensor::{CausalTensor, Tensor};
use std::f64::consts::PI;

// ============================================================================
// Index Mapping Functions
// ============================================================================

#[test]
fn test_pair_to_lie_index() {
    assert_eq!(pair_to_lie_index(0, 1), Some(0));
    assert_eq!(pair_to_lie_index(0, 2), Some(1));
    assert_eq!(pair_to_lie_index(0, 3), Some(2));
    assert_eq!(pair_to_lie_index(1, 2), Some(3));
    assert_eq!(pair_to_lie_index(1, 3), Some(4));
    assert_eq!(pair_to_lie_index(2, 3), Some(5));

    // Invalid cases
    assert_eq!(pair_to_lie_index(1, 1), None); // diagonal
    assert_eq!(pair_to_lie_index(2, 1), None); // wrong order
    assert_eq!(pair_to_lie_index(4, 5), None); // out of range
}

#[test]
fn test_lie_index_to_pair() {
    assert_eq!(lie_index_to_pair(0), Some((0, 1)));
    assert_eq!(lie_index_to_pair(1), Some((0, 2)));
    assert_eq!(lie_index_to_pair(2), Some((0, 3)));
    assert_eq!(lie_index_to_pair(3), Some((1, 2)));
    assert_eq!(lie_index_to_pair(4), Some((1, 3)));
    assert_eq!(lie_index_to_pair(5), Some((2, 3)));
    assert_eq!(lie_index_to_pair(6), None);
}

// ============================================================================
// Roundtrip Conversion
// ============================================================================

#[test]
fn test_roundtrip_lie_geometric() {
    // Create a sample Lie-algebra tensor [4, 4, 6]
    let mut lie_data: Vec<f64> = vec![0.0; 4 * 4 * 6];
    // Set some non-zero values
    lie_data[6] = 1.0; // R^0_1 at (μ,ν)=(0,1)
    lie_data[2 * 4 * 6 + 3 * 6 + 5] = 2.5; // R^2_3 at (μ,ν)=(2,3)

    let lie_tensor = CausalTensor::from_vec(lie_data.clone(), &[4, 4, 6]);

    // Expand to geometric
    let riemann = expand_lie_to_riemann(&lie_tensor).unwrap();
    assert_eq!(riemann.shape(), &[4, 4, 4, 4]);

    // Contract back to Lie
    let lie_back = contract_riemann_to_lie(&riemann).unwrap();
    assert_eq!(lie_back.shape(), &[4, 4, 6]);

    // Verify roundtrip
    let original = lie_tensor.as_slice();
    let recovered = lie_back.as_slice();
    for i in 0..original.len() {
        assert!(
            (original[i] - recovered[i]).abs() < 1e-12,
            "Mismatch at index {}: {} vs {}",
            i,
            original[i],
            recovered[i]
        );
    }
}

#[test]
fn test_antisymmetry_preserved() {
    // Create Lie tensor with known value
    let mut lie_data = vec![0.0; 4 * 4 * 6];
    lie_data[0] = PI; // R^0_0 at (μ,ν)=(0,1) → lie_idx=0

    let lie_tensor = CausalTensor::from_vec(lie_data, &[4, 4, 6]);
    let riemann = expand_lie_to_riemann(&lie_tensor).unwrap();
    let r_data = riemann.as_slice();

    // R^0_0_01 should be PI
    let r_0_0_01 = r_data[1]; // [0,0,0,1]
    assert!((r_0_0_01 - PI).abs() < 1e-12);

    // R^0_0_10 should be -PI (antisymmetry)
    let r_0_0_10 = r_data[4]; // [0,0,1,0]
    assert!((r_0_0_10 + PI).abs() < 1e-12);

    // Diagonal should be zero
    let r_0_0_00 = r_data[0]; // [0,0,0,0]
    assert!(r_0_0_00.abs() < 1e-12);
}

// ============================================================================
// Multi-point Tensors
// ============================================================================

#[test]
fn test_multipoint_expand_lie_to_riemann() {
    // Create a 3-point Lie tensor [3, 4, 4, 6]
    let num_points = 3;
    let elem_per_point = 4 * 4 * 6;
    let mut lie_data = vec![0.0; num_points * elem_per_point];

    // Set different values for each point at the same Lie index
    for p in 0..num_points {
        // R^0_0 at (μ,ν)=(0,1) → lie_idx=0
        lie_data[p * elem_per_point] = (p + 1) as f64;
    }

    let lie_tensor = CausalTensor::from_vec(lie_data, &[num_points, 4, 4, 6]);

    // Expand to geometric Riemann
    let riemann = expand_lie_to_riemann(&lie_tensor).unwrap();

    // Should be [3, 4, 4, 4, 4]
    assert_eq!(riemann.shape(), &[num_points, 4, 4, 4, 4]);

    // Verify each point has its correct value
    let r_data = riemann.as_slice();
    let elem_per_riemann = 256;
    for p in 0..num_points {
        // R^0_0_01 should be (p+1)
        let r_0_0_01 = r_data[p * elem_per_riemann + 1];
        assert!(
            (r_0_0_01 - (p + 1) as f64).abs() < 1e-12,
            "Point {} R^0_0_01 should be {}, got {}",
            p,
            p + 1,
            r_0_0_01
        );

        // R^0_0_10 should be -(p+1) (antisymmetry)
        let r_0_0_10 = r_data[p * elem_per_riemann + 4];
        assert!(
            (r_0_0_10 + (p + 1) as f64).abs() < 1e-12,
            "Point {} R^0_0_10 should be -{}, got {}",
            p,
            p + 1,
            r_0_0_10
        );
    }
}

// ============================================================================
// Error Cases
// ============================================================================

#[test]
fn test_expand_lie_to_riemann_rejects_other_shapes() {
    for shape in [
        &[4, 6][..],
        &[4, 6, 4],
        &[3, 4, 6],
        &[2, 6, 4, 4],
        &[1, 1, 4, 4, 6],
    ] {
        let result = expand_lie_to_riemann(&CausalTensor::<f64>::zeros(shape));
        assert!(
            matches!(
                result.as_ref().unwrap_err().0,
                PhysicsErrorEnum::DimensionMismatch(_)
            ),
            "{shape:?}"
        );
    }
}

#[test]
fn test_contract_riemann_to_lie_rejects_wrong_shape() {
    // A [3, 3, 3, 3] tensor has the right rank but wrong dimensions; the
    // `shape != [4,4,4,4]` guard must reject it (gr_lie_mapping error branch).
    let wrong = CausalTensor::from_vec(vec![0.0; 81], &[3, 3, 3, 3]);
    let result = contract_riemann_to_lie(&wrong);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

/// Every component has its own value, so an index read from the wrong place shows.
#[test]
fn test_expand_and_contract_place_every_component() {
    let lie = CausalTensor::from_vec((1..=192).map(f64::from).collect(), &[2, 4, 4, 6]);
    let riemann = expand_lie_to_riemann(&lie).unwrap();
    for i in 0..192 {
        let (point, rho, sigma, index) = (i / 96, i / 24 % 4, i / 6 % 4, i % 6);
        let (mu, nu) = lie_index_to_pair(index).unwrap();
        let value = (i + 1) as f64;
        assert_eq!(riemann.get(&[point, rho, sigma, mu, nu]), Some(&value));
        assert_eq!(riemann.get(&[point, rho, sigma, nu, mu]), Some(&-value));
    }

    let first = CausalTensor::from_vec((1..=96).map(f64::from).collect(), &[4, 4, 6]);
    let riemann = expand_lie_to_riemann(&first).unwrap();
    assert_eq!(contract_riemann_to_lie(&riemann).unwrap(), first);
}

/// A permuted tensor holds its elements in another storage order.
#[test]
fn test_mapping_reads_permuted_tensors_by_index() {
    let lie = CausalTensor::from_vec((1..=96).map(f64::from).collect(), &[4, 4, 6]);
    let swapped = lie.permute_axes(&[1, 0, 2]).unwrap();
    let riemann = expand_lie_to_riemann(&swapped).unwrap();
    assert_eq!(riemann.get(&[1, 2, 0, 1]), lie.get(&[2, 1, 0]));

    let riemann = expand_lie_to_riemann(&lie).unwrap();
    let swapped = riemann.permute_axes(&[1, 0, 2, 3]).unwrap();
    let contracted = contract_riemann_to_lie(&swapped).unwrap();
    assert_eq!(contracted.get(&[1, 2, 0]), lie.get(&[2, 1, 0]));
}

/// A batch of one point keeps its batch axis; a single point has none.
#[test]
fn test_expand_keeps_the_axis_of_a_batch_of_one_point() {
    let data: Vec<f64> = (1..=96).map(f64::from).collect();
    let batch = expand_lie_to_riemann(&CausalTensor::from_vec(data.clone(), &[1, 4, 4, 6]));
    let single = expand_lie_to_riemann(&CausalTensor::from_vec(data, &[4, 4, 6]));
    let (batch, single) = (batch.unwrap(), single.unwrap());
    assert_eq!(batch.shape(), &[1, 4, 4, 4, 4]);
    assert_eq!(single.shape(), &[4, 4, 4, 4]);
    assert_eq!(batch.as_slice(), single.as_slice());
}
