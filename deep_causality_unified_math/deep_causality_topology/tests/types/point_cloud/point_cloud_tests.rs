/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{PointCloud, TopologyError, TopologyErrorEnum};

/// Helper to create a simple point cloud
fn create_point_cloud() -> PointCloud<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    PointCloud::new(points, metadata, 0).unwrap()
}

#[test]
fn test_point_cloud_new_success() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![10.0, 20.0], vec![2]).unwrap();
    let pc = PointCloud::new(points, metadata, 0);
    assert!(pc.is_ok());
    let p = pc.unwrap();
    assert_eq!(p.len(), 2);
    assert!(!p.is_empty());
}

#[test]
fn test_point_cloud_new_empty_points() {
    let points = CausalTensor::new(vec![], vec![0, 0]).unwrap();
    let metadata = CausalTensor::new(vec![], vec![0]).unwrap();
    let result = PointCloud::<f64, f64>::new(points, metadata, 0);
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::InvalidInput(msg))) => {
            assert!(msg.contains("PointCloud `points` cannot be empty"));
        }
        _ => panic!("Expected InvalidInput error"),
    }
}

#[test]
fn test_point_cloud_new_metadata_mismatch() {
    let points = CausalTensor::new(vec![0.0, 0.0], vec![1, 2]).unwrap();
    let metadata = CausalTensor::new(vec![10.0, 20.0], vec![2]).unwrap(); // 2 metadata items for 1 point
    let result = PointCloud::new(points, metadata, 0);
    assert!(result.is_err());
    match result {
        Err(TopologyError(TopologyErrorEnum::InvalidInput(msg))) => {
            assert!(msg.contains("Number of points and metadata items must match"));
        }
        _ => panic!("Expected InvalidInput error"),
    }
}

#[test]
fn test_point_cloud_new_counts_every_metadata_item() {
    // Two points need two items. A 2 x 3 tensor has two rows and six items.
    let cloud = |shape: &[usize]| {
        let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
        let size = shape.iter().product();
        let metadata = CausalTensor::new(vec![1.0; size], shape.to_vec()).unwrap();
        PointCloud::new(points, metadata, 0)
    };
    for shape in [&[2, 3][..], &[1, 2, 4], &[]] {
        match cloud(shape) {
            Err(TopologyError(TopologyErrorEnum::InvalidInput(msg))) => {
                assert!(msg.contains("metadata items must match"), "{msg}");
            }
            other => panic!("metadata of shape {shape:?} gave {other:?}"),
        }
    }
    assert!(cloud(&[2]).is_ok());
    assert!(cloud(&[2, 1]).is_ok());
}

#[test]
fn test_point_cloud_new_accepts_a_cursor_on_a_point_only() {
    // Two points with two coordinates each: the last valid cursor is 1, not 3.
    let cloud = |cursor: usize| {
        let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
        let metadata = CausalTensor::new(vec![10.0, 20.0], vec![2]).unwrap();
        PointCloud::new(points, metadata, cursor)
    };
    assert_eq!(cloud(0).expect("the first point").cursor(), 0);
    assert_eq!(cloud(1).expect("the last point").cursor(), 1);
    for cursor in [2, 3, 4, usize::MAX] {
        match cloud(cursor) {
            Err(TopologyError(TopologyErrorEnum::IndexOutOfBounds(msg))) => {
                assert!(msg.contains("cursor out of bounds"), "{msg}");
            }
            other => panic!("cursor {cursor} gave {other:?}"),
        }
    }
}

#[test]
fn test_point_cloud_getters() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![10.0, 20.0], vec![2]).unwrap();
    let pc = PointCloud::new(points.clone(), metadata.clone(), 0).unwrap();

    assert_eq!(pc.points(), &points);
    assert_eq!(pc.metadata(), &metadata);
    assert_eq!(pc.cursor(), 0);
}

#[test]
fn test_point_cloud_clone_shallow() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let metadata = CausalTensor::new(vec![10.0, 20.0], vec![2]).unwrap();
    let pc = PointCloud::new(points, metadata, 1).unwrap();
    let shallow_clone = pc.clone_shallow();

    assert_eq!(shallow_clone.points(), pc.points());
    assert_eq!(shallow_clone.metadata(), pc.metadata());
    assert_eq!(shallow_clone.cursor(), 0); // Cursor should be reset
    assert_ne!(pc.cursor(), shallow_clone.cursor());
}

// =============================================================================
// len and is_empty coverage
// =============================================================================

#[test]
fn test_point_cloud_len() {
    let pc = create_point_cloud();
    assert_eq!(pc.len(), 3, "Should have 3 points");
}

#[test]
fn test_point_cloud_is_empty_false() {
    let pc = create_point_cloud();
    assert!(!pc.is_empty(), "Non-empty point cloud should return false");
}

#[test]
fn test_point_cloud_cursor() {
    let pc = create_point_cloud();
    assert_eq!(pc.cursor(), 0);
}
